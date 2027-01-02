use std::{
    env,
    error::Error,
    ffi::OsStr,
    fs::{self, File},
    io,
    path::Path,
};

use knightfall_catalog::{ArchiveProfile, Catalog, Limits, Put, VersionInfo};
use knightfall_filesystem::{Filesystem, Limits as FilesystemLimits};
use knightfall_format::{parts::publish_output, profile::Compression};
use knightfall_storage::{Durability, Id, NoFaults};

use crate::archive;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

const USAGE: &str = "Usage: knightfall store init ROOT
       knightfall store put ROOT NAME INPUT [--expected N] [--idempotency ID] [--revision 1|2]
                           [--chunk-size N] [--compression off|zstd|auto] [--compression-level N]
                           [--encrypt --key-file KEY]
       knightfall store get ROOT NAME OUTPUT [--version N] [--key-file KEY]
       knightfall store export ROOT NAME ARCHIVE [--version N]
       knightfall store list ROOT [--after NAME] [--limit N]
       knightfall store versions ROOT NAME [--after N] [--limit N]
       knightfall store inspect ROOT NAME [--version N] [--key-file KEY]
       knightfall store verify ROOT NAME [--version N] [--key-file KEY]
       knightfall store reconcile ROOT [--limit N]
       knightfall store operation ROOT ID
       knightfall store cancel ROOT ID";

pub(crate) fn run(args: &[&OsStr]) -> Result {
    if args.is_empty() || args == ["--help"] {
        println!("{USAGE}");
        return Ok(());
    }
    let [command, root, rest @ ..] = args else {
        return Err(USAGE.into());
    };
    let command = value(command)?;
    let root = Path::new(root);
    let mode = durability()?;
    let filesystem_limits = FilesystemLimits::default();
    let limits = Limits::default();

    if command == "init" && rest.is_empty() {
        let provider = Filesystem::init(root, mode, filesystem_limits)?;
        let path = provider.catalog_path(true)?;
        let catalog = Catalog::init(&path, provider, limits)?;
        catalog.provider().sync_catalog_directory()?;
        println!("Initialized storage with {mode:?} durability.");
        return Ok(());
    }

    let provider = Filesystem::open(root, mode, filesystem_limits)?;
    let path = provider.catalog_path(false)?;
    let catalog = Catalog::open(&path, provider, limits)?;
    match (command, rest) {
        ("put", [name, input, flags @ ..]) => put(&catalog, value(name)?, Path::new(input), flags),
        ("get" | "export", [name, output, flags @ ..]) => {
            let (version, key_args) = read_options(flags)?;
            if command == "export" && !key_args.is_empty() {
                return Err(USAGE.into());
            }
            let key = archive::read_key(&key_args)?;
            let output = Path::new(output);
            check_output(root, output)?;
            let version = catalog.snapshot(value(name)?, version, key.as_ref())?;
            if command == "get" {
                let report = publish_output(output, |file| version.recover(file, key.as_ref()))?;
                println!("Recovered {} verified payload bytes.", report.payload_len);
            } else {
                let bytes = publish_output(output, |file| version.export(file))?;
                println!("Exported {bytes} archive bytes.");
            }
            Ok(())
        }
        ("list", flags) => {
            let (after, limit) = list_options(flags)?;
            for resource in catalog.list(after, limit)? {
                println!("{}\t{}", resource.name, resource.head);
            }
            Ok(())
        }
        ("versions", [name, flags @ ..]) => {
            let (after, limit) = list_options(flags)?;
            let after = after.map(str::parse).transpose()?.unwrap_or(0);
            for info in catalog.versions(value(name)?, after, limit)? {
                print_info(&info);
            }
            Ok(())
        }
        ("inspect" | "verify", [name, flags @ ..]) => {
            let (version, key_args) = read_options(flags)?;
            let key = archive::read_key(&key_args)?;
            let version = catalog.snapshot(value(name)?, version, key.as_ref())?;
            if command == "verify" {
                version.recover(&mut io::sink(), key.as_ref())?;
                println!("Verified archive and payload.");
            }
            print_info(&version.info());
            Ok(())
        }
        ("reconcile", flags) => {
            let (after, limit) = list_options(flags)?;
            if after.is_some() {
                return Err(USAGE.into());
            }
            for candidate in catalog.candidates(limit)? {
                let scope = if candidate.staged {
                    "staged"
                } else {
                    "unreferenced"
                };
                println!("{scope}\t{}", candidate.id);
            }
            Ok(())
        }
        ("operation", [id]) => {
            let info = catalog.operation(value(id)?.parse()?)?;
            println!(
                "{:?} {} generation {} expected head {}",
                info.state, info.name, info.generation, info.expected
            );
            Ok(())
        }
        ("cancel", [id]) => {
            catalog.cancel(value(id)?.parse()?)?;
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

fn put(catalog: &Catalog<Filesystem>, name: &str, input: &Path, mut flags: &[&OsStr]) -> Result {
    let mut expected = None;
    let mut id = None;
    let mut revision = None;
    let mut archive_flags = Vec::new();
    while let Some((flag, rest)) = flags.split_first() {
        if *flag == "--encrypt" {
            archive_flags.push(*flag);
            flags = rest;
            continue;
        }
        let [argument, remaining @ ..] = rest else {
            return Err(USAGE.into());
        };
        match value(flag)? {
            "--expected" if expected.is_none() => expected = Some(value(argument)?.parse()?),
            "--idempotency" if id.is_none() => id = Some(value(argument)?.parse()?),
            "--revision" if revision.is_none() => revision = Some(value(argument)?.parse()?),
            "--chunk-size" | "--compression" | "--compression-level" | "--key-file" => {
                archive_flags.extend([*flag, *argument]);
            }
            _ => return Err(USAGE.into()),
        }
        flags = remaining;
    }
    let (options, key) = archive::encode_settings(&archive_flags)?;
    let raw = key.is_none() && options.compression == Compression::Off;
    let profile = match revision {
        Some(1) if raw => ArchiveProfile::RawV1 {
            chunk_size: options.chunk_size,
        },
        None if raw => ArchiveProfile::RawV1 {
            chunk_size: options.chunk_size,
        },
        None | Some(2) => ArchiveProfile::V2(options),
        _ => return Err("revision 1 requires an uncompressed and unencrypted profile".into()),
    };
    let id = match id {
        Some(id) => id,
        None => {
            let id = Id::generate()?;
            eprintln!("Idempotency ID {id}");
            id
        }
    };
    let input = File::open(input)?;
    if !input.metadata()?.is_file() {
        return Err("input must be a regular file".into());
    }
    let published = catalog.put(
        Put {
            name,
            expected: expected.unwrap_or(0),
            id,
            profile,
        },
        input,
        |provider| Ok(provider.scratch()?),
        key.as_ref(),
        &NoFaults,
    )?;
    let verb = if published.repeated {
        "Already committed"
    } else {
        "Committed"
    };
    println!(
        "{verb} version {} with {} chunks and {} archive bytes. Idempotency ID {id}.",
        published.version, published.report.chunk_count, published.report.archive_len
    );
    Ok(())
}

fn print_info(info: &VersionInfo) {
    println!(
        "Version {}\trevision {}\t{} payload bytes\t{} archive bytes\t{} chunks\tencrypted {}",
        info.version,
        info.revision,
        info.report.payload_len,
        info.report.archive_len,
        info.report.chunk_count,
        info.encrypted
    );
}

fn value(arg: &OsStr) -> Result<&str> {
    arg.to_str()
        .ok_or_else(|| "expected a UTF-8 argument".into())
}

fn read_options<'a>(mut flags: &[&'a OsStr]) -> Result<(Option<u64>, Vec<&'a OsStr>)> {
    let mut version = None;
    let mut key = Vec::new();
    while let [flag, argument, rest @ ..] = flags {
        match value(flag)? {
            "--version" if version.is_none() => version = Some(value(argument)?.parse()?),
            "--key-file" if key.is_empty() => key.extend([*flag, *argument]),
            _ => return Err(USAGE.into()),
        }
        flags = rest;
    }
    if !flags.is_empty() {
        return Err(USAGE.into());
    }
    Ok((version, key))
}

fn list_options<'a>(mut flags: &[&'a OsStr]) -> Result<(Option<&'a str>, usize)> {
    let mut after = None;
    let mut limit = None;
    while let [flag, argument, rest @ ..] = flags {
        match value(flag)? {
            "--after" if after.is_none() => after = Some(value(argument)?),
            "--limit" if limit.is_none() => limit = Some(value(argument)?.parse()?),
            _ => return Err(USAGE.into()),
        }
        flags = rest;
    }
    if !flags.is_empty() {
        return Err(USAGE.into());
    }
    Ok((after, limit.unwrap_or(100)))
}

fn durability() -> Result<Durability> {
    match env::var("KNIGHTFALL_DURABILITY") {
        Ok(mode) if mode == "directory-synced" => Ok(Durability::DirectorySynced),
        Ok(mode) if mode == "process-crash" => Ok(Durability::ProcessCrash),
        Err(env::VarError::NotPresent) if cfg!(target_os = "linux") => {
            Ok(Durability::DirectorySynced)
        }
        Err(env::VarError::NotPresent) => Ok(Durability::ProcessCrash),
        _ => Err("KNIGHTFALL_DURABILITY must be directory-synced or process-crash".into()),
    }
}

fn check_output(root: &Path, output: &Path) -> Result {
    let root = fs::canonicalize(root)?;
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let parent = fs::canonicalize(parent)?;
    #[cfg(windows)]
    let inside = parent
        .ancestors()
        .any(|path| path.to_string_lossy().to_lowercase() == root.to_string_lossy().to_lowercase());
    #[cfg(not(windows))]
    let inside = parent.starts_with(root);
    if inside {
        return Err("output must be outside the storage root".into());
    }
    Ok(())
}
