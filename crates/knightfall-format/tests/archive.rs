use std::{fs, io::Write, path::PathBuf};

use knightfall_format::{
    ArchiveLimits, decode_all, decode_chunk, decode_file, decode_range, encode_file, inspect_file,
    verify_file,
};

fn limits() -> ArchiveLimits {
    ArchiveLimits {
        max_payload_bytes: 16 * 1024 * 1024,
        max_archive_bytes: 128 * 1024 * 1024,
        max_manifest_bytes: 16 * 1024 * 1024,
        max_chunk_bytes: 1024 * 1024,
    }
}

fn temp_paths(label: &str) -> (PathBuf, PathBuf) {
    let nonce = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let base = std::env::temp_dir().join(format!("knightfall-{label}-{nonce}-{nanos}"));
    let input = base.with_extension("input");
    let archive = base.with_extension("kfdb");
    (input, archive)
}

#[test]
fn round_trips_chunk_boundaries_and_recovers_ranges() {
    let chunk_size = 64 * 1024;
    for (index, len) in [
        0usize,
        1,
        chunk_size - 1,
        chunk_size,
        chunk_size + 1,
        2 * chunk_size - 1,
        2 * chunk_size,
        2 * chunk_size + 137,
    ]
    .into_iter()
    .enumerate()
    {
        let (input, archive) = temp_paths(&format!("roundtrip-{index}"));
        let (output, recovered) = (archive.with_extension("out"), archive.with_extension("got"));
        let payload: Vec<u8> = (0..len).map(|offset| (offset * 37 + index) as u8).collect();
        fs::write(&input, &payload).unwrap();
        encode_file(&input, &archive, chunk_size as u32, &limits()).unwrap();
        let metadata = inspect_file(&archive, &limits()).unwrap();
        assert_eq!(metadata.header.payload_len, len as u64);
        assert_eq!(metadata.entries.len(), metadata.header.chunk_count as usize);
        if len > 0 {
            assert_eq!(
                decode_chunk(&archive, 0, &limits()).unwrap().len(),
                metadata.entries[0].original_len as usize
            );
        }
        verify_file(&archive, &limits()).unwrap();
        assert_eq!(decode_all(&archive, &limits()).unwrap(), payload);
        decode_file(&archive, &recovered, &limits()).unwrap();
        assert_eq!(fs::read(&recovered).unwrap(), payload);
        if len >= 3 {
            let range = decode_range(&archive, 1, (len - 2) as u64, &limits()).unwrap();
            assert_eq!(range, payload[1..len - 1]);
        }
        let _ = fs::remove_file(&input);
        let _ = fs::remove_file(&archive);
        let _ = fs::remove_file(&output);
        let _ = fs::remove_file(&recovered);
    }
}

#[test]
fn rejects_corruption_and_does_not_clobber_output() {
    let (input, archive) = temp_paths("corruption");
    let recovered = archive.with_extension("got");
    fs::write(&input, b"Hello KnightfallDB!").unwrap();
    encode_file(&input, &archive, 64 * 1024, &limits()).unwrap();

    let mut bytes = fs::read(&archive).unwrap();
    bytes[40] ^= 1;
    let corrupted = archive.with_extension("corrupted");
    fs::write(&corrupted, &bytes).unwrap();
    assert!(verify_file(&corrupted, &limits()).is_err());

    fs::write(&recovered, b"preserve-me").unwrap();
    assert!(decode_file(&archive, &recovered, &limits()).is_err());
    assert_eq!(fs::read(&recovered).unwrap(), b"preserve-me");

    let _ = fs::remove_file(&input);
    let _ = fs::remove_file(&archive);
    let _ = fs::remove_file(&corrupted);
    let _ = fs::remove_file(&recovered);
}

#[test]
fn rejects_trailing_bytes() {
    let (input, archive) = temp_paths("trailing");
    fs::write(&input, b"trailing").unwrap();
    encode_file(&input, &archive, 64 * 1024, &limits()).unwrap();
    let mut file = fs::OpenOptions::new().append(true).open(&archive).unwrap();
    file.write_all(b"x").unwrap();
    drop(file);
    assert!(inspect_file(&archive, &limits()).is_err());
    let _ = fs::remove_file(&input);
    let _ = fs::remove_file(&archive);
}
