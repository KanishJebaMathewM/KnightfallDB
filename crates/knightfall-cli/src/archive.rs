use std::{error::Error, ffi::OsStr, path::Path};

use knightfall_format::{
    ArchiveLimits, DEFAULT_CHUNK_LEN, decode_file, encode_file, inspect_file, verify_file,
};

fn limits() -> ArchiveLimits {
    ArchiveLimits {
        max_payload_bytes: 256 * 1024 * 1024,
        max_archive_bytes: 1024 * 1024 * 1024,
        max_manifest_bytes: 64 * 1024 * 1024,
        max_chunk_bytes: 1024 * 1024,
    }
}

pub(crate) fn encode(
    input: &OsStr,
    output: &OsStr,
    chunk_size: Option<u32>,
) -> Result<(), Box<dyn Error>> {
    let report = encode_file(
        Path::new(input),
        Path::new(output),
        chunk_size.unwrap_or(DEFAULT_CHUNK_LEN),
        &limits(),
    )?;
    println!(
        "Encoded {} payload bytes into {} archive bytes with {} chunks.",
        report.payload_len, report.archive_len, report.chunk_count
    );
    Ok(())
}

pub(crate) fn decode(input: &OsStr, output: &OsStr) -> Result<(), Box<dyn Error>> {
    let report = decode_file(Path::new(input), Path::new(output), &limits())?;
    println!(
        "Recovered {} bytes from {} verified chunks.",
        report.payload_len, report.chunk_count
    );
    Ok(())
}

pub(crate) fn inspect(input: &OsStr) -> Result<(), Box<dyn Error>> {
    let metadata = inspect_file(Path::new(input), &limits())?;
    let header = metadata.header;
    let encoded_block_size: u64 = metadata
        .entries
        .iter()
        .map(|entry| u64::from(entry.encoded_len))
        .sum();
    let overhead = metadata.archive_len.saturating_sub(header.payload_len);
    let amplification = if header.payload_len == 0 {
        None
    } else {
        Some(metadata.archive_len as f64 / header.payload_len as f64)
    };
    println!("Container revision: {}", header.container_revision);
    println!("Codec ID: {}", header.codec_id);
    println!("Codec revision: {}", header.codec_revision);
    println!("Original payload size: {}", header.payload_len);
    println!("Archive size: {}", metadata.archive_len);
    println!("Chunk count: {}", header.chunk_count);
    println!("Target chunk size: {}", header.target_chunk_len);
    println!("Encoded block size: {encoded_block_size}");
    println!("Archive overhead: {overhead}");
    match amplification {
        Some(value) => println!("Storage amplification: {value:.3}x"),
        None => println!("Storage amplification: undefined for an empty payload"),
    }
    println!("Integrity verification status: not verified by structural inspection");
    println!("Compression status: disabled");
    println!("Encryption status: disabled");
    Ok(())
}

pub(crate) fn verify(input: &OsStr) -> Result<(), Box<dyn Error>> {
    let report = verify_file(Path::new(input), &limits())?;
    println!(
        "Verified archive: {} bytes, {} chunks, {} payload bytes.",
        report.archive_len, report.chunk_count, report.payload_len
    );
    Ok(())
}
