use std::{env, ffi::OsStr, process::ExitCode};

mod archive;
mod block;
mod store;

const USAGE: &str = "Usage: knightfall [status | --version | --help]
       knightfall encode-block INPUT --output FRAME
       knightfall decode-block FRAME --expected-bytes SIZE --output OUTPUT
       knightfall inspect-block FRAME --expected-bytes SIZE
       knightfall archive encode INPUT OUTPUT [--chunk-size SIZE] [--compression off|zstd|auto] [--compression-level LEVEL] [--encrypt --key-file KEY]
       knightfall archive decode INPUT_KFDB OUTPUT [--key-file KEY]
       knightfall archive inspect INPUT_KFDB [--key-file KEY]
       knightfall archive verify INPUT_KFDB [--key-file KEY]
       knightfall archive keygen KEY
       knightfall store --help";

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let args: Vec<_> = args.iter().map(|arg| arg.as_os_str()).collect();
    match args.as_slice() {
        [] => println!("{USAGE}"),
        [arg] if *arg == "--help" => println!("{USAGE}"),
        [arg] if *arg == "--version" => println!("knightfall {}", knightfall_core::VERSION),
        [arg] if *arg == "status" => println!("{}", knightfall_core::STATUS),
        [cmd, input, option, output] if *cmd == "encode-block" && *option == "--output" => {
            return report(block::encode(input, output));
        }
        [cmd, input, size_flag, size, out_flag, output]
            if *cmd == "decode-block"
                && *size_flag == "--expected-bytes"
                && *out_flag == "--output" =>
        {
            return report(block::decode(input, size, output));
        }
        [cmd, input, size_flag, size]
            if *cmd == "inspect-block" && *size_flag == "--expected-bytes" =>
        {
            return report(block::inspect(input, size));
        }
        [cmd, flags @ ..] if *cmd == "archive" => return report(archive::run(flags)),
        [cmd, flags @ ..] if *cmd == "store" => return report(store::run(flags)),
        _ => {
            let known = [
                "encode-block",
                "decode-block",
                "inspect-block",
                "archive",
                "store",
                "status",
                "--version",
                "--help",
            ];
            if args
                .first()
                .is_some_and(|cmd| !known.iter().any(|name| *cmd == OsStr::new(name)))
            {
                eprintln!("Unknown command. {USAGE}");
            } else {
                eprintln!("{USAGE}");
            }
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}

fn report(result: Result<(), Box<dyn std::error::Error>>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("knightfall: {error}");
            ExitCode::FAILURE
        }
    }
}
