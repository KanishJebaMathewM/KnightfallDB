use std::process::Command;

#[test]
fn reports_status_and_version() {
    let cli = env!("CARGO_BIN_EXE_knightfall");
    for (arg, expected) in [
        ("status", knightfall_core::STATUS.to_owned()),
        (
            "--version",
            format!("knightfall {}", knightfall_core::VERSION),
        ),
    ] {
        let result = Command::new(cli).arg(arg).output().unwrap();
        assert!(result.status.success());
        assert_eq!(String::from_utf8(result.stdout).unwrap().trim(), expected);
    }
    let help = Command::new(cli).arg("--help").output().unwrap();
    assert!(help.status.success());
    let help = String::from_utf8(help.stdout).unwrap();
    assert!(help.starts_with("Usage: knightfall [status | --version | --help]"));
    assert!(help.contains("inspect-block FRAME --expected-bytes SIZE"));
}

#[test]
fn rejects_unknown_commands_and_extra_arguments() {
    for args in [&["encode"][..], &["status", "extra"][..]] {
        let output = Command::new(env!("CARGO_BIN_EXE_knightfall"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn binary_block_file_round_trip_and_no_clobber() {
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("knightfall-cli-{}-{unique}", std::process::id()));
    fs::create_dir(&root).unwrap();

    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(root.clone());
    let input = root.join("input file.bin");
    let frame = root.join("encoded.kfblock");
    let output = root.join("recovered.bin");
    let data = [0, 255, 254, 128, 1];
    fs::write(&input, data).unwrap();
    let cli = env!("CARGO_BIN_EXE_knightfall");
    let encode = || {
        Command::new(cli)
            .arg("encode-block")
            .arg(&input)
            .arg("--output")
            .arg(&frame)
            .output()
            .unwrap()
    };
    assert!(encode().status.success());
    let frame_bytes = fs::read(&frame).unwrap();
    assert_eq!(frame_bytes.len(), 26);
    assert!(!encode().status.success());
    assert_eq!(fs::read(&frame).unwrap(), frame_bytes);

    let inspect = Command::new(cli)
        .arg("inspect-block")
        .arg(&frame)
        .args(["--expected-bytes", "5"])
        .output()
        .unwrap();
    assert!(inspect.status.success());
    let inspection = String::from_utf8(inspect.stdout).unwrap();
    assert!(inspection.contains("Storage amplification: 5.200"));
    assert!(inspection.contains("Canonical coordinate notation"));
    let decode = |size: &str| {
        Command::new(cli)
            .arg("decode-block")
            .arg(&frame)
            .args(["--expected-bytes", size, "--output"])
            .arg(&output)
            .output()
            .unwrap()
    };
    assert!(!decode("0").status.success());
    assert!(!output.exists());
    assert!(decode("5").status.success());
    assert_eq!(fs::read(&output).unwrap(), data);
    assert!(!decode("5").status.success());
    assert_eq!(fs::read(&output).unwrap(), data);
}

#[test]
fn archive_round_trip_inspection_and_no_clobber() {
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("knightfall-archive-cli-{unique}",));

    fs::create_dir(&root).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(root.clone());

    let input = root.join("input.bin");
    let archive = root.join("payload.kfdb");
    let recovered = root.join("recovered.bin");
    let data = b"Hello KnightfallDB archive!";
    fs::write(&input, data).unwrap();
    let cli = env!("CARGO_BIN_EXE_knightfall");

    let encode = Command::new(cli)
        .args(["archive", "encode"])
        .arg(&input)
        .arg(&archive)
        .args(["--chunk-size", "65536"])
        .output()
        .unwrap();
    assert!(encode.status.success());
    assert!(archive.is_file());

    let inspect = Command::new(cli)
        .args(["archive", "inspect"])
        .arg(&archive)
        .output()
        .unwrap();
    assert!(inspect.status.success());
    let inspection = String::from_utf8(inspect.stdout).unwrap();
    assert!(inspection.contains("Container revision: 1"));
    assert!(inspection.contains("Codec ID: 1"));
    assert!(inspection.contains("Integrity verification status: not verified"));

    let verify = Command::new(cli)
        .args(["archive", "verify"])
        .arg(&archive)
        .output()
        .unwrap();
    assert!(verify.status.success());
    let verification = String::from_utf8(verify.stdout).unwrap();
    assert!(verification.contains("Verified archive"));

    let decode = Command::new(cli)
        .args(["archive", "decode"])
        .arg(&archive)
        .arg(&recovered)
        .output()
        .unwrap();
    assert!(decode.status.success());
    assert_eq!(fs::read(&recovered).unwrap(), data);

    let archive_bytes = fs::read(&archive).unwrap();
    assert!(
        !Command::new(cli)
            .args(["archive", "encode"])
            .arg(&input)
            .arg(&archive)
            .args(["--chunk-size", "65536"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(fs::read(&archive).unwrap(), archive_bytes);
}
