use std::{
    error::Error,
    fs::{self, File},
    path::PathBuf,
    time::Instant,
};

use knightfall_format::{
    ArchiveLimits, decode_file, encode_file,
    profile::{self, ArchiveKey, Compression, ProfileLimits, ProfileOptions, ProfileReader},
    verify_file,
};

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sample(name: &str, size: usize) -> Vec<u8> {
    let pattern: &[u8] = match name {
        "zeros" => &[0],
        "text" => b"KnightfallDB stores data as legal chess moves.\n",
        "json" => b"{\"id\":1,\"enabled\":true,\"name\":\"KnightfallDB\"}\n",
        "csv" => b"1,KnightfallDB,true,12.50\n",
        "records" => b"record\x00local\x00active\xff0000000000\n",
        _ => {
            let mut seed = 0x4b46_3242u32;
            let bytes: Vec<_> = (0..size)
                .map(|_| {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    seed as u8
                })
                .collect();
            return if name == "compressed" {
                zstd::bulk::compress(&bytes, 3)
                    .unwrap()
                    .into_iter()
                    .take(size)
                    .collect()
            } else {
                bytes
            };
        }
    };
    pattern.iter().copied().cycle().take(size).collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let temp =
        Temp(std::env::temp_dir().join(format!("kfdb-profiles-{}-{unique}", std::process::id())));
    fs::create_dir(&temp.0)?;
    let input = temp.0.join("input");
    let key = ArchiveKey::from_bytes([0; 32]); // Synthetic benchmark key.
    let limits = ProfileLimits {
        archive: ArchiveLimits {
            max_payload_bytes: 10 * 1024 * 1024,
            max_archive_bytes: 100 * 1024 * 1024,
            ..ArchiveLimits::default()
        },
        ..ProfileLimits::default()
    };
    let mut matrix = vec![];
    for kind in [
        "zeros",
        "text",
        "json",
        "csv",
        "records",
        "entropy",
        "compressed",
    ] {
        matrix.push((kind, 1024));
    }
    matrix.extend([
        ("entropy", 64 * 1024),
        ("records", 256 * 1024),
        ("zeros", 1024 * 1024),
        ("entropy", 1024 * 1024),
        ("zeros", 10 * 1024 * 1024),
    ]);
    println!(
        "dataset,input_bytes,profile,compressed_bytes,encrypted_overhead,frame_bytes,archive_bytes,encode_ms,verify_ms,decode_ms"
    );
    for (kind, length) in matrix {
        let bytes = sample(kind, length);
        fs::write(&input, &bytes)?;
        for (name, compression, secret) in [
            ("raw", Compression::Off, None),
            ("zstd", Compression::Zstd { level: 3 }, None),
            ("encrypted", Compression::Off, Some(&key)),
            ("zstd+encrypted", Compression::Zstd { level: 3 }, Some(&key)),
        ] {
            let repeats = if length <= 256 * 1024 { 3 } else { 1 };
            let mut encoding = Vec::new();
            let mut decoding = Vec::new();
            let mut verification = Vec::new();
            let mut sizes = (0, 0, 0, 0);
            for i in 0..repeats {
                let path = temp.0.join(format!("{name}-{i}.kfdb"));
                let recovered = temp.0.join(format!("{name}-{i}.out"));
                let chunk_size = 256 * 1024;
                let start = Instant::now();
                let report = if name == "raw" {
                    encode_file(&input, &path, chunk_size, &limits.archive)?
                } else {
                    profile::encode_file(
                        &input,
                        &path,
                        ProfileOptions {
                            chunk_size,
                            compression,
                        },
                        secret,
                        &limits,
                    )?
                };
                encoding.push(start.elapsed());
                let (compressed, overhead, frame_bytes) = if name == "raw" {
                    (
                        report.payload_len,
                        0,
                        report.archive_len - 96 - 64 * u64::from(report.chunk_count),
                    )
                } else {
                    let info = ProfileReader::open(File::open(&path)?, secret, &limits)?.metadata();
                    (
                        info.compressed_len,
                        info.transformed_len - info.compressed_len,
                        info.archive_len - 128 - 72 * u64::from(info.chunk_count),
                    )
                };
                sizes = (compressed, overhead, frame_bytes, report.archive_len);
                let start = Instant::now();
                if name == "raw" {
                    verify_file(&path, &limits.archive)?;
                } else {
                    ProfileReader::open(File::open(&path)?, secret, &limits)?.verify()?;
                }
                verification.push(start.elapsed());
                let start = Instant::now();
                if name == "raw" {
                    decode_file(&path, &recovered, &limits.archive)?;
                } else {
                    profile::decode_file(&path, &recovered, secret, &limits)?;
                }
                decoding.push(start.elapsed());
                assert_eq!(fs::read(&recovered)?, bytes);
                fs::remove_file(path)?;
                fs::remove_file(recovered)?;
            }
            let [encode, verify, decode] = [encoding, verification, decoding].map(|mut samples| {
                samples.sort();
                samples[samples.len() / 2].as_secs_f64() * 1000.0
            });
            let (compressed, tags, frames, archive) = sizes;
            println!(
                "{kind},{length},{name},{compressed},{tags},{frames},{archive},{encode:.3},{verify:.3},{decode:.3}"
            );
        }
    }
    Ok(())
}
