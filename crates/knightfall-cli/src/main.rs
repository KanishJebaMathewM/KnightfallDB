use std::{env, process::ExitCode};

const USAGE: &str = "Usage: knightfall [status | --version | --help]";

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let command = args.next();
    if args.next().is_some() {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }

    match command.as_deref() {
        None => println!("{USAGE}"),
        Some(arg) if arg == "--help" => println!("{USAGE}"),
        Some(arg) if arg == "--version" => println!("knightfall {}", knightfall_core::VERSION),
        Some(arg) if arg == "status" => println!("{}", knightfall_core::STATUS),
        Some(_) => {
            eprintln!("Unknown command. {USAGE}");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
