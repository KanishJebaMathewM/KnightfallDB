use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use knightfall_filesystem::{Filesystem, Limits};
use knightfall_storage::Durability;

fn run(work: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_knightfall"))
        .current_dir(work)
        .env("KNIGHTFALL_DURABILITY", "process-crash")
        .args(args)
        .output()
        .unwrap()
}

fn ok(work: &Path, args: &[&str]) -> String {
    let output = run(work, args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn fresh_processes_recover_and_keep_outputs_on_conflict() {
    let temp = tempfile::tempdir().unwrap();
    let canonical = temp.path().canonicalize().unwrap();
    let dir = canonical.as_path();
    let id = "01010101010101010101010101010101";
    ok(dir, &["store", "init", "data"]);
    ok(dir, &["archive", "keygen", "secret"]);
    ok(dir, &["archive", "keygen", "wrong"]);
    fs::write(dir.join("source"), b"first version").unwrap();
    let args = [
        "store",
        "put",
        "data",
        "team/report",
        "source",
        "--compression",
        "zstd",
        "--encrypt",
        "--key-file",
        "secret",
        "--idempotency",
        id,
    ];
    assert!(ok(dir, &args).contains("Committed version 1"));
    assert!(ok(dir, &args).contains("Already committed version 1"));
    fs::write(dir.join("source"), b"new data").unwrap();
    assert!(
        ok(
            dir,
            &[
                "store",
                "put",
                "data",
                "team/report",
                "source",
                "--expected",
                "1"
            ]
        )
        .contains("Committed version 2")
    );
    assert!(!run(dir, &args).status.success());
    assert!(
        !run(
            dir,
            &[
                "store",
                "get",
                "data",
                "team/report",
                "wrong.bin",
                "--version",
                "1",
                "--key-file",
                "wrong"
            ]
        )
        .status
        .success()
    );
    assert!(!dir.join("wrong.bin").exists());
    ok(
        dir,
        &[
            "store",
            "get",
            "data",
            "team/report",
            "old",
            "--version",
            "1",
            "--key-file",
            "secret",
        ],
    );
    ok(dir, &["store", "get", "data", "team/report", "current"]);
    assert_eq!(fs::read(dir.join("old")).unwrap(), b"first version");
    assert_eq!(fs::read(dir.join("current")).unwrap(), b"new data");
    assert!(
        !run(dir, &["store", "get", "data", "team/report", "old"])
            .status
            .success()
    );
    assert_eq!(fs::read(dir.join("old")).unwrap(), b"first version");
    assert_eq!(
        ok(dir, &["store", "versions", "data", "team/report"])
            .lines()
            .count(),
        2
    );
    assert!(
        !run(
            dir,
            &[
                "store",
                "get",
                "data",
                "team/report",
                "data/objects/collision"
            ]
        )
        .status
        .success()
    );

    let lock_parent = if cfg!(windows) { temp.path() } else { dir };
    let lock = Filesystem::open(
        &lock_parent.join("data"),
        Durability::ProcessCrash,
        Limits::default(),
    )
    .unwrap();
    let blocked = run(dir, &["store", "list", "data"]);
    assert!(!blocked.status.success());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("locked by another process"));
    drop(lock);
    assert_eq!(ok(dir, &["store", "list", "data"]).trim(), "team/report\t2");
}
