//! Run with cargo run --release --locked -p knightfall-catalog --example storage_benchmark.
use std::{
    env, fs,
    io::{self, Cursor},
    path::Path,
    time::{Duration, Instant},
};

use knightfall_catalog::{ArchiveProfile, Catalog, Limits, Put};
use knightfall_filesystem::{Filesystem, Limits as FsLimits};
use knightfall_format::profile::{ArchiveKey, Compression, ProfileOptions};
use knightfall_storage::{Durability, Id, NoFaults};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let full = env::args().nth(1).as_deref() == Some("--full");
    let repeats = env::args()
        .nth(2)
        .map(|s| s.parse::<usize>())
        .transpose()?
        .unwrap_or(1);
    let temp = tempfile::tempdir()?;
    let parent = if cfg!(windows) {
        temp.path().to_path_buf()
    } else {
        temp.path().canonicalize()?
    };
    let mode = if cfg!(target_os = "linux") {
        Durability::DirectorySynced
    } else {
        Durability::ProcessCrash
    };
    let key = ArchiveKey::from_bytes([41; 32]);
    let mut sizes = vec![96, 1024, 64 * 1024, 256 * 1024];
    if full {
        sizes.extend([1024 * 1024, 10 * 1024 * 1024]);
    }
    eprintln!("mode={mode:?} full={full} repeats={repeats}");
    println!(
        "profile,entropy,bytes,version,put_ms,encode_ms,persist_ms,redb_ms,lookup_ms,recover_ms,new_frame_bytes,retained_frame_bytes,catalog_bytes"
    );
    for (name, profile, key) in profiles(&key) {
        for entropy in [false, true] {
            let root = parent.join(format!("{name}-{entropy}"));
            let fs = Filesystem::init(&root, mode, FsLimits::default())?;
            let path = fs.catalog_path(true)?;
            let catalog = Catalog::init(&path, fs, Limits::default())?;
            catalog.provider().sync_catalog_directory()?;
            for size in &sizes {
                let input = input(*size, entropy);
                let resource = format!("bench/{size}");
                let mut retained = bytes_in(&root.join("objects"))?;
                for version in 0..repeats {
                    let request = Put {
                        name: &resource,
                        expected: version as u64,
                        id: Id::generate()?,
                        profile,
                    };
                    let start = Instant::now();
                    let report = catalog.put(
                        request,
                        Cursor::new(&input),
                        |provider| Ok(provider.scratch()?),
                        key,
                        &NoFaults,
                    )?;
                    let elapsed = start.elapsed();
                    let start = Instant::now();
                    let snapshot = catalog.snapshot(&resource, None, key)?;
                    let lookup = start.elapsed();
                    let start = Instant::now();
                    let mut recovered = Vec::new();
                    snapshot.recover(&mut recovered, key)?;
                    let recovery = start.elapsed();
                    assert_eq!(recovered, input);
                    let current = bytes_in(&root.join("objects"))?;
                    println!(
                        "{name},{entropy},{size},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},{current},{}",
                        report.version,
                        ms(elapsed),
                        ms(report.encode),
                        ms(report.persist),
                        ms(report.transactions),
                        ms(lookup),
                        ms(recovery),
                        current - retained,
                        fs::metadata(&path)?.len()
                    );
                    retained = current;
                }
            }
        }
    }
    Ok(())
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn profiles(key: &ArchiveKey) -> [(&str, ArchiveProfile, Option<&ArchiveKey>); 4] {
    let chunk_size = 256 * 1024;
    let raw = ArchiveProfile::RawV1 { chunk_size };
    let v2 = |compression| {
        ArchiveProfile::V2(ProfileOptions {
            chunk_size,
            compression,
        })
    };
    [
        ("raw", raw, None),
        ("compressed", v2(Compression::Zstd { level: 3 }), None),
        ("encrypted", v2(Compression::Off), Some(key)),
        ("combined", v2(Compression::Zstd { level: 3 }), Some(key)),
    ]
}

fn input(size: usize, entropy: bool) -> Vec<u8> {
    let record = b"{\"category\":\"synthetic\",\"value\":17,\"active\":true}\n";
    if !entropy {
        return record.iter().copied().cycle().take(size).collect();
    }
    let mut seed = 0x83e4b1d5u32;
    (0..size)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as u8
        })
        .collect()
}

fn bytes_in(path: &Path) -> io::Result<u64> {
    fs::read_dir(path)?.try_fold(0, |total, entry| Ok(total + entry?.metadata()?.len()))
}
