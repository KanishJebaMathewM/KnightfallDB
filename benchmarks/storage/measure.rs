//! Run with cargo run --release --locked -p knightfall-catalog --example storage_bench.
use std::{
    env, fs,
    io::{self, Cursor},
    path::Path,
    sync::{Barrier, Mutex},
    thread,
    time::{Duration, Instant},
};

use knightfall_catalog::{ArchiveProfile, Catalog, Limits, Put};
use knightfall_filesystem::{Filesystem, Limits as FsLimits};
use knightfall_format::profile::{ArchiveKey, Compression, ProfileOptions};
use knightfall_storage::{Checkpoint, Durability, Faults, Id, NoFaults};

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
        "profile,entropy,bytes,version,put_ms,encode_ms,persist_ms,redb_ms,lookup_ms,recover_ms,new_frame_bytes,retained_frame_bytes,catalog_bytes,stage_write_ms,file_sync_ms,link_ms"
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
                    let trace = Trace::default();
                    let start = Instant::now();
                    let report = catalog.put(
                        request,
                        Cursor::new(&input),
                        |provider| Ok(provider.scratch()?),
                        key,
                        &trace,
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
                    let phases = trace.phases.into_inner().unwrap();
                    println!(
                        "{name},{entropy},{size},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},{current},{},{:.3},{:.3},{:.3}",
                        report.version,
                        ms(elapsed),
                        ms(report.encode),
                        ms(report.persist),
                        ms(report.transactions),
                        ms(lookup),
                        ms(recovery),
                        current - retained,
                        fs::metadata(&path)?.len(),
                        ms(phases.write),
                        ms(phases.sync),
                        ms(phases.link)
                    );
                    retained = current;
                }
            }
        }
    }
    contention(&parent.join("contention"), mode)?;
    Ok(())
}

#[derive(Default)]
struct Trace {
    phases: Mutex<Phases>,
}

#[derive(Default)]
struct Phases {
    checkpoint: Option<Instant>,
    write: Duration,
    sync: Duration,
    link: Duration,
}

impl Faults for Trace {
    fn check(&self, point: Checkpoint) -> knightfall_storage::Result<()> {
        if matches!(
            point,
            Checkpoint::Stage | Checkpoint::FileSync | Checkpoint::Link | Checkpoint::Verify
        ) {
            let mut phases = self.phases.lock().unwrap();
            let now = Instant::now();
            let previous = phases.checkpoint.replace(now).unwrap_or(now);
            let elapsed = now.duration_since(previous);
            match point {
                Checkpoint::FileSync => phases.write += elapsed,
                Checkpoint::Link => phases.sync += elapsed,
                Checkpoint::Verify => phases.link += elapsed,
                _ => {}
            }
        }
        Ok(())
    }
}

fn contention(root: &Path, mode: Durability) -> Result<(), Box<dyn std::error::Error>> {
    let fs = Filesystem::init(root, mode, FsLimits::default())?;
    let path = fs.catalog_path(true)?;
    let store = Catalog::init(&path, fs, Limits::default())?;
    store.provider().sync_catalog_directory()?;
    for workers in [1, 4] {
        let gate = Barrier::new(workers as usize);
        let start = Instant::now();
        let redb_time = thread::scope(|scope| {
            (0..workers)
                .map(|worker| {
                    let store = &store;
                    let gate = &gate;
                    scope.spawn(move || {
                        let name = format!("contention/{workers}-{worker}");
                        gate.wait();
                        let mut transactions = Duration::ZERO;
                        for expected in 0..8 {
                            let req = Put {
                                name: &name,
                                expected,
                                id: Id::generate()?,
                                profile: ArchiveProfile::RawV1 {
                                    chunk_size: 256 * 1024,
                                },
                            };
                            let result = store.put(
                                req,
                                Cursor::new(b"{\"demo\":42}"),
                                |provider| Ok(provider.scratch()?),
                                None,
                                &NoFaults,
                            )?;
                            transactions += result.transactions;
                        }
                        knightfall_catalog::Result::Ok(transactions)
                    })
                })
                .collect::<Vec<_>>()
                .into_iter()
                .try_fold(Duration::ZERO, |sum, handle| {
                    handle.join().unwrap().map(|time| sum + time)
                })
        })?;
        eprintln!(
            "contention: workers={workers} transactions={} wall_ms={:.3} redb_mean_per_put_ms={:.3}",
            workers * 16,
            ms(start.elapsed()),
            ms(redb_time) / f64::from(workers * 8)
        );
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
