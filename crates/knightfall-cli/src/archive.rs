use std::{error::Error, ffi::OsStr, fs::File, path::Path};

use knightfall_format::{
    ArchiveLimits, DEFAULT_CHUNK_LEN, decode_file, encode_file, inspect_file,
    profile::{self, ArchiveKey, Compression, ProfileLimits, ProfileOptions, ProfileReader},
    verify_file,
};

pub(crate) fn limits() -> ProfileLimits {
    ProfileLimits {
        archive: ArchiveLimits {
            max_payload_bytes: 256 * 1024 * 1024,
            max_archive_bytes: 1024 * 1024 * 1024,
            ..ArchiveLimits::default()
        },
        ..ProfileLimits::default()
    }
}

type Result = std::result::Result<(), Box<dyn Error>>;

pub(crate) fn run(args: &[&OsStr]) -> Result {
    match args {
        [cmd, output] if *cmd == "keygen" => {
            ArchiveKey::generate_file(Path::new(output))?;
            println!("Created a key file. Back it up privately. Losing it prevents recovery.");
            Ok(())
        }
        [cmd, input, output, flags @ ..] if *cmd == "encode" => {
            encode(Path::new(input), Path::new(output), flags)
        }
        [cmd, input, output, flags @ ..] if *cmd == "decode" => {
            let key = read_key(flags)?;
            let input = Path::new(input);
            let output = Path::new(output);
            let limits = limits();
            let report = if profile::revision(input)? == 1 {
                require_unkeyed(key.as_ref())?;
                decode_file(input, output, &limits.archive)?
            } else {
                profile::decode_file(input, output, key.as_ref(), &limits)?
            };
            println!(
                "Recovered {} bytes from {} verified chunks.",
                report.payload_len, report.chunk_count
            );
            Ok(())
        }
        [cmd, input, flags @ ..] if *cmd == "inspect" || *cmd == "verify" => {
            inspect(Path::new(input), flags, *cmd == "verify")
        }
        _ => Err("use archive encode, decode, inspect, verify or keygen".into()),
    }
}

fn require_unkeyed(key: Option<&ArchiveKey>) -> Result {
    if key.is_some() {
        return Err("a supplied key requires an encrypted revision-2 archive".into());
    }
    Ok(())
}

pub(crate) fn read_key(
    flags: &[&OsStr],
) -> std::result::Result<Option<ArchiveKey>, Box<dyn Error>> {
    match flags {
        [] => Ok(None),
        [flag, path] if *flag == "--key-file" => Ok(Some(ArchiveKey::read_file(Path::new(path))?)),
        _ => Err("expected optional --key-file PATH".into()),
    }
}

pub(crate) fn encode_settings(
    mut flags: &[&OsStr],
) -> std::result::Result<(ProfileOptions, Option<ArchiveKey>), Box<dyn Error>> {
    let mut chunk_size = None;
    let mut compression = None;
    let mut level = None;
    let mut encrypt = false;
    let mut key_path = None;
    while !flags.is_empty() {
        flags = match flags {
            [flag, rest @ ..] if *flag == "--encrypt" && !encrypt => {
                encrypt = true;
                rest
            }
            [flag, value, rest @ ..] if *flag == "--key-file" && key_path.is_none() => {
                key_path = Some(Path::new(value));
                rest
            }
            [flag, value, rest @ ..] if *flag == "--chunk-size" && chunk_size.is_none() => {
                chunk_size = Some(value.to_str().ok_or("invalid chunk size")?.parse::<u32>()?);
                rest
            }
            [flag, value, rest @ ..] if *flag == "--compression" && compression.is_none() => {
                compression = Some(value.to_str().ok_or("invalid compression mode")?);
                rest
            }
            [flag, value, rest @ ..] if *flag == "--compression-level" && level.is_none() => {
                level = Some(
                    value
                        .to_str()
                        .ok_or("invalid compression level")?
                        .parse::<u8>()?,
                );
                rest
            }
            _ => return Err("unknown, repeated, or incomplete archive option".into()),
        };
    }
    if encrypt != key_path.is_some() {
        return Err("--encrypt and --key-file must be supplied together for encoding".into());
    }
    let settings = match compression {
        None | Some("off") if level.is_none() => Compression::Off,
        Some("zstd") => Compression::Zstd {
            level: level.unwrap_or(3),
        },
        Some("auto") => Compression::Auto {
            level: level.unwrap_or(3),
        },
        _ => {
            return Err(
                "expected --compression off, zstd or auto; levels apply only to zstd and auto"
                    .into(),
            );
        }
    };
    let key = key_path.map(ArchiveKey::read_file).transpose()?;
    let options = ProfileOptions {
        chunk_size: chunk_size.unwrap_or(DEFAULT_CHUNK_LEN),
        compression: settings,
    };
    Ok((options, key))
}

fn encode(input: &Path, output: &Path, flags: &[&OsStr]) -> Result {
    let (options, key) = encode_settings(flags)?;
    let limits = limits();
    let report = if key.is_none() && options.compression == Compression::Off {
        encode_file(input, output, options.chunk_size, &limits.archive)?
    } else {
        profile::encode_file(input, output, options, key.as_ref(), &limits)?
    };
    println!(
        "Encoded {} payload bytes into {} archive bytes with {} chunks.",
        report.payload_len, report.archive_len, report.chunk_count
    );
    Ok(())
}

fn inspect(path: &Path, flags: &[&OsStr], verify: bool) -> Result {
    let key = read_key(flags)?;
    let limits = limits();
    let revision = profile::revision(path)?;
    if revision == 1 {
        require_unkeyed(key.as_ref())?;
        if verify {
            let report = verify_file(path, &limits.archive)?;
            println!(
                "Verified archive: {} bytes, {} chunks, {} payload bytes.",
                report.archive_len, report.chunk_count, report.payload_len
            );
        } else {
            let info = inspect_file(path, &limits.archive)?;
            summary(
                1,
                info.header.payload_len,
                info.header.payload_len,
                info.archive_len,
                info.header.chunk_count,
            );
            let encoded_bytes: u64 = info
                .entries
                .iter()
                .map(|entry| u64::from(entry.encoded_len))
                .sum();
            println!("Target chunk size: {}", info.header.target_chunk_len);
            println!("Encoded block size: {encoded_bytes}");
            println!(
                "Archive overhead: {}",
                info.archive_len.saturating_sub(info.header.payload_len)
            );
            println!("Integrity verification status: not verified by structural inspection");
            println!(
                "Compression: off\nEncryption: off\nAuthentication: not applicable\nFull recovery: not verified"
            );
        }
    } else {
        let mut reader = ProfileReader::open(File::open(path)?, key.as_ref(), &limits)?;
        let info = reader.metadata();
        if verify {
            reader.verify()?;
        }
        summary(
            2,
            info.payload_len,
            info.transformed_len,
            info.archive_len,
            info.chunk_count,
        );
        let compression = match info.compression {
            Compression::Off => "off".to_owned(),
            Compression::Zstd { level } => format!("zstd level {level}"),
            Compression::Auto { level } => format!("auto zstd level {level}"),
        };
        println!(
            "Compression: {compression} ({} chunks applied)",
            info.compressed_chunks
        );
        println!("Compressed payload bytes: {}", info.compressed_len);
        if info.payload_len != 0 {
            println!(
                "Compression ratio (compressed/original): {:.3}x",
                info.compressed_len as f64 / info.payload_len as f64
            );
        }
        println!(
            "Encryption: {}",
            if info.encrypted {
                "XChaCha20-Poly1305"
            } else {
                "off"
            }
        );
        println!(
            "Authentication: {}",
            if info.authenticated {
                "verified manifest"
            } else if info.encrypted {
                "not verified (key required)"
            } else {
                "not applicable"
            }
        );
        println!(
            "Full recovery: {}",
            if verify { "verified" } else { "not verified" }
        );
    }
    Ok(())
}

fn summary(revision: u16, payload: u64, transformed: u64, archive: u64, chunks: u32) {
    println!("Container revision: {revision}\nCodec ID: 1\nCodec revision: 1");
    println!(
        "Original payload size: {payload}\nTransformed payload size: {transformed}\nArchive size: {archive}\nChunk count: {chunks}\nStructure: validated"
    );
    if payload != 0 {
        println!(
            "Storage amplification: {:.3}x",
            archive as f64 / payload as f64
        );
    }
}
