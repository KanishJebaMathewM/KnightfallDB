use std::{
    fs::{self, File},
    io::Cursor,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

use knightfall_format::{
    ArchiveErrorKind as Kind, MIN_CHUNK_LEN,
    profile::{
        ArchiveKey, Compression, ProfileLimits, ProfileOptions, ProfileReader, decode_file,
        encode_file,
    },
};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "kf-profile-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixture_key() -> ArchiveKey {
    ArchiveKey::from_bytes([0; 32])
}

#[test]
fn profiles_recover_files_chunks_and_ranges() {
    let temp = Temp::new();
    let source = temp.0.join("source");
    let limits = ProfileLimits::default();
    let key = fixture_key();
    let mut data = vec![0; MIN_CHUNK_LEN as usize];
    data.extend(b"{\"sample\":true}\n1,CSV\n\xff\xfe");
    fs::write(&source, &data).unwrap();
    for (index, compression, secret) in [
        (0, Compression::Off, None),
        (1, Compression::Zstd { level: 3 }, None),
        (2, Compression::Off, Some(&key)),
        (3, Compression::Auto { level: 3 }, Some(&key)),
    ] {
        let archive = temp.0.join(format!("profile-{index}"));
        let decoded = temp.0.join(format!("decoded-{index}"));
        let options = ProfileOptions {
            chunk_size: MIN_CHUNK_LEN,
            compression,
        };
        encode_file(&source, &archive, options, secret, &limits).unwrap();
        let mut reader =
            ProfileReader::open(File::open(&archive).unwrap(), secret, &limits).unwrap();
        let metadata = reader.metadata();
        assert_eq!(metadata.chunk_count, 2);
        assert_eq!(metadata.authenticated, secret.is_some());
        assert_eq!(
            metadata.transformed_len,
            metadata.compressed_len + if secret.is_some() { 32 } else { 0 }
        );
        assert_eq!(metadata.compressed_chunks, [0, 2, 0, 1][index]);
        assert_eq!(
            reader.decode_chunk(1).unwrap(),
            data[MIN_CHUNK_LEN as usize..]
        );
        let start = MIN_CHUNK_LEN as usize - 3;
        assert_eq!(
            reader.decode_range(start as u64, 8).unwrap(),
            data[start..start + 8]
        );
        assert_eq!(
            reader.decode_range(data.len() as u64, 0).unwrap(),
            Vec::<u8>::new()
        );
        assert_eq!(
            reader.decode_range(u64::MAX, 2).unwrap_err().kind(),
            Kind::ArithmeticOverflow
        );
        reader.verify().unwrap();
        decode_file(&archive, &decoded, secret, &limits).unwrap();
        assert_eq!(fs::read(&decoded).unwrap(), data);
        assert_eq!(
            decode_file(&archive, &decoded, secret, &limits)
                .unwrap_err()
                .kind(),
            Kind::ExistingOutput
        );
    }
}

#[test]
fn encrypted_archives_fail_closed_and_never_publish_partial_output() {
    let temp = Temp::new();
    let source = temp.0.join("source");
    let archive = temp.0.join("archive");
    let distinct = temp.0.join("other");
    let bad = temp.0.join("modified");
    let output = temp.0.join("decoded");
    let key = fixture_key();
    let wrong = ArchiveKey::from_bytes([1; 32]);
    let limits = ProfileLimits::default();
    let opt = ProfileOptions {
        chunk_size: MIN_CHUNK_LEN,
        compression: Compression::Auto { level: 3 },
    };
    let mut source_bytes = vec![0; MIN_CHUNK_LEN as usize];
    source_bytes.push(1);
    fs::write(&source, source_bytes).unwrap();
    encode_file(&source, &archive, opt, Some(&key), &limits).unwrap();
    encode_file(&source, &distinct, opt, Some(&key), &limits).unwrap();
    let bytes = fs::read(&archive).unwrap();
    let other = fs::read(&distinct).unwrap();
    assert_ne!(&bytes[40..56], &other[40..56]);

    let mut preview = ProfileReader::open(Cursor::new(&bytes), None, &limits).unwrap();
    assert!(!preview.metadata().authenticated);
    assert_eq!(preview.verify().unwrap_err().kind(), Kind::KeyRequired);
    assert_eq!(
        decode_file(&archive, &output, Some(&wrong), &limits)
            .unwrap_err()
            .kind(),
        Kind::Authentication
    );
    assert!(!output.exists());

    let footer = bytes.len() - 56;
    let manifest = u64::from_le_bytes(bytes[footer + 8..footer + 16].try_into().unwrap()) as usize;
    let frame_end = u64::from_le_bytes(
        bytes[manifest + 72 + 8..manifest + 72 + 16]
            .try_into()
            .unwrap(),
    ) as usize;
    for offset in [40, 56, manifest + 20, manifest + 36, footer + 24] {
        let mut corrupted = bytes.clone();
        corrupted[offset] ^= 1;
        assert_eq!(
            ProfileReader::open(Cursor::new(corrupted), Some(&key), &limits)
                .err()
                .unwrap()
                .kind(),
            Kind::Authentication
        );
    }
    let mut reordered = bytes.clone();
    let (a, b) = reordered[manifest..footer].split_at_mut(72);
    a.swap_with_slice(b);
    assert!(ProfileReader::open(Cursor::new(reordered), Some(&key), &limits).is_err());

    let mut corrupted = bytes.clone();
    corrupted[frame_end + 6] ^= 1;
    fs::write(&bad, corrupted).unwrap();
    assert_eq!(
        decode_file(&bad, &output, Some(&key), &limits)
            .unwrap_err()
            .kind(),
        Kind::DigestMismatch
    );
    assert!(!output.exists());
    assert_eq!(fs::read_dir(&temp.0).unwrap().count(), 4);

    for end in [0, 71, manifest, bytes.len() - 1] {
        assert!(ProfileReader::open(Cursor::new(&bytes[..end]), Some(&key), &limits).is_err());
    }
    let mut appended = bytes.clone();
    appended.push(0);
    assert!(ProfileReader::open(Cursor::new(appended), Some(&key), &limits).is_err());
    let mut downgrade = bytes.clone();
    downgrade[33] = 0;
    assert!(ProfileReader::open(Cursor::new(downgrade), Some(&key), &limits).is_err());
}

#[test]
fn empty_encrypted_archive_and_caps() {
    let temp = Temp::new();
    let input = temp.0.join("empty");
    let archive = temp.0.join("archive");
    let key_file = temp.0.join("key");
    fs::write(&input, []).unwrap();
    ArchiveKey::generate_file(&key_file).unwrap();
    assert_eq!(fs::metadata(&key_file).unwrap().len(), 32);
    assert_eq!(
        ArchiveKey::generate_file(&key_file).unwrap_err().kind(),
        Kind::ExistingOutput
    );
    let key = ArchiveKey::read_file(&key_file).unwrap();
    let limits = ProfileLimits::default();
    encode_file(
        &input,
        &archive,
        ProfileOptions::default(),
        Some(&key),
        &limits,
    )
    .unwrap();
    let bytes = fs::read(&archive).unwrap();
    assert_eq!(bytes.len(), 128);
    assert_eq!(
        ProfileReader::open(Cursor::new(&bytes), Some(&fixture_key()), &limits)
            .err()
            .unwrap()
            .kind(),
        Kind::Authentication
    );
    ProfileReader::open(Cursor::new(&bytes), Some(&key), &limits)
        .unwrap()
        .verify()
        .unwrap();
    let short = ProfileLimits {
        archive: knightfall_format::ArchiveLimits {
            max_archive_bytes: 127,
            ..limits.archive
        },
        ..limits
    };
    assert_eq!(
        ProfileReader::open(Cursor::new(&bytes), Some(&key), &short)
            .err()
            .unwrap()
            .kind(),
        Kind::FileTooLarge
    );

    fs::write(&input, [1]).unwrap();
    let cap = ProfileLimits {
        max_transformed_bytes: 16,
        ..limits
    };
    let capped = temp.0.join("capped");
    assert_eq!(
        encode_file(&input, &capped, ProfileOptions::default(), Some(&key), &cap)
            .unwrap_err()
            .kind(),
        Kind::TransformLimit
    );
    assert!(!capped.exists());
}

#[test]
fn clear_revision_two_has_deterministic_bytes() {
    let temp = Temp::new();
    let input = temp.0.join("input");
    let one = temp.0.join("a");
    let two = temp.0.join("b");
    fs::write(&input, b"sample").unwrap();
    let options = ProfileOptions {
        compression: Compression::Auto { level: 3 },
        ..ProfileOptions::default()
    };
    for path in [&one, &two] {
        encode_file(&input, path, options, None, &ProfileLimits::default()).unwrap();
    }
    assert_eq!(fs::read(one).unwrap(), fs::read(two).unwrap());
}

fn bytes(hex: &str) -> Vec<u8> {
    hex.as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn python_written_golden_archives() {
    let fixture = Temp::new();
    let key = fixture_key();
    let limits = ProfileLimits::default();
    for line in include_str!("../fixtures/golden-archives.txt").lines() {
        let fields: Vec<_> = line.split('|').collect();
        let input = if let Some((hex, repetitions)) = fields[1].split_once('*') {
            bytes(hex).repeat(repetitions.parse().unwrap())
        } else {
            bytes(fields[1])
        };
        let raw = bytes(fields[2]);
        if fields[0] == "v1" {
            let path = fixture.0.join("legacy");
            fs::write(&path, &raw).unwrap();
            assert_eq!(
                knightfall_format::decode_all(&path, &limits.archive).unwrap(),
                input
            );
            let source = fixture.0.join("legacy-input");
            let encoded = fixture.0.join("legacy-reencoded");
            fs::write(&source, &input).unwrap();
            knightfall_format::encode_file(&source, &encoded, MIN_CHUNK_LEN, &limits.archive)
                .unwrap();
            assert_eq!(fs::read(encoded).unwrap(), raw);
        } else {
            let secret =
                matches!(fields[0], "encrypted" | "encrypted-empty" | "combined").then_some(&key);
            let mut archive = ProfileReader::open(Cursor::new(&raw), secret, &limits).unwrap();
            assert_eq!(archive.decode_range(0, input.len() as u64).unwrap(), input);
        }
    }
}

#[test]
#[ignore = "requires the pinned Python archive reference dependencies"]
fn independent_archive_differential() {
    use std::process::Command;

    let temp = Temp::new();
    let source = temp.0.join("input");
    let key_path = temp.0.join("key");
    let key = fixture_key();
    fs::write(&key_path, [0; 32]).unwrap();
    fs::write(&source, b"KnightfallDB! \x00\xff").unwrap();
    let limits = ProfileLimits::default();
    let python = std::env::var_os("KNIGHTFALL_TEST_PYTHON").unwrap_or_else(|| "python".into());
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/reference_profiles.py");
    let generated = Command::new(&python)
        .arg(&script)
        .arg("golden")
        .output()
        .unwrap();
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    assert_eq!(
        String::from_utf8(generated.stdout)
            .unwrap()
            .replace("\r\n", "\n"),
        include_str!("../fixtures/golden-archives.txt")
    );
    for (index, mode, encrypted) in [
        (0, Compression::Off, false),
        (1, Compression::Zstd { level: 3 }, false),
        (2, Compression::Off, true),
        (3, Compression::Auto { level: 3 }, true),
        (4, Compression::Zstd { level: 3 }, true),
    ] {
        let path = temp.0.join(format!("rust-{index}"));
        if index == 0 {
            knightfall_format::encode_file(&source, &path, MIN_CHUNK_LEN, &limits.archive).unwrap();
        } else {
            encode_file(
                &source,
                &path,
                ProfileOptions {
                    chunk_size: MIN_CHUNK_LEN,
                    compression: mode,
                },
                encrypted.then_some(&key),
                &limits,
            )
            .unwrap();
        }
        let mut command = Command::new(&python);
        command.arg(&script).arg("verify").arg(&path).arg(&source);
        if encrypted {
            command.arg(&key_path);
        }
        let recovered = command.output().unwrap();
        assert!(
            recovered.status.success(),
            "{}",
            String::from_utf8_lossy(&recovered.stderr)
        );
    }
}

#[test]
fn portable_binary_inputs_recover_exactly() {
    let temp = Temp::new();
    let limits = ProfileLimits::default();
    let key = fixture_key();
    let source = temp.0.join("original");
    let fixtures = [
        (
            "png",
            "89504e470d0a1a0a0000000d49484452000000010000000108000000003a7e9b550000000a49444154789c63f80f0001010100b138f6140000000049454e44ae426082",
        ),
        (
            "pdf",
            "255044462d312e340a312030206f626a0a3c3c202f54797065202f436174616c6f67202f5061676573203220302052203e3e0a656e646f626a0a322030206f626a0a3c3c202f54797065202f5061676573202f436f756e742031202f4b696473205b33203020525d203e3e0a656e646f626a0a332030206f626a0a3c3c202f54797065202f50616765202f506172656e74203220302052202f4d65646961426f78205b3020302037322037325d203e3e0a656e646f626a0a787265660a3020340a303030303030303030302036353533352066200a30303030303030303039203030303030206e200a30303030303030303538203030303030206e200a30303030303030313135203030303030206e200a747261696c65720a3c3c202f53697a652034202f526f6f74203120302052203e3e0a7374617274787265660a3138340a2525454f460a",
        ),
        ("zip", "504b0506000000000000000000000000000000000000"),
    ];
    for (label, body) in fixtures {
        let payload = bytes(body);
        fs::write(&source, &payload).unwrap();
        let archive = temp.0.join(label);
        encode_file(
            &source,
            &archive,
            ProfileOptions {
                compression: Compression::Auto { level: 3 },
                ..ProfileOptions::default()
            },
            Some(&key),
            &limits,
        )
        .unwrap();
        let mut reader =
            ProfileReader::open(File::open(&archive).unwrap(), Some(&key), &limits).unwrap();
        assert_eq!(reader.decode_chunk(0).unwrap(), payload);
    }
}
