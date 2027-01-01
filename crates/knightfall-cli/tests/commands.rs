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
        (
            "--help",
            "Usage: knightfall [status | --version | --help]".to_owned(),
        ),
    ] {
        let result = Command::new(cli).arg(arg).output().unwrap();
        assert!(result.status.success());
        assert_eq!(String::from_utf8(result.stdout).unwrap().trim(), expected);
    }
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
