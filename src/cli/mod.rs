mod args;
mod compare;
mod scan;

use std::{ffi::OsString, process::ExitCode};

use args::{COMPARE_HELP, Command, HELP, SCAN_HELP};

pub(super) fn run(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    match args::parse(args) {
        Ok(Command::Help) => println!("{HELP}"),
        Ok(Command::ScanHelp) => println!("{SCAN_HELP}"),
        Ok(Command::CompareHelp) => println!("{COMPARE_HELP}"),
        Ok(Command::Version) => println!("lakevitals {}", env!("CARGO_PKG_VERSION")),
        Ok(Command::Scan(args)) => {
            return match scan::execute(&args) {
                Ok(status) => ExitCode::from(status as u8),
                Err(error) => {
                    eprintln!("Scan failed: {error}");
                    ExitCode::from(error.exit_code() as u8)
                }
            };
        }
        Ok(Command::Compare(args)) => {
            return match compare::execute(&args) {
                Ok(status) => ExitCode::from(status as u8),
                Err(error) => {
                    eprintln!("Comparison failed: {error}");
                    ExitCode::from(error.exit_code() as u8)
                }
            };
        }
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(scan::Status::InvalidInput as u8);
        }
    }
    ExitCode::SUCCESS
}
