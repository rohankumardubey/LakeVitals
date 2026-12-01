use std::env;
use std::process::ExitCode;

const HELP: &str = "LakeVitals — a health check for your lakehouse

Usage: lakevitals [--help | --version]

Options:
  -h, --help       Show this help
  -V, --version    Show the package version

Status: local Delta metadata and small-file, update-recency and partition diagnostics
are available through the inspect_local, check_small_files, check_recency and
check_partitions examples. CLI scanning and reports are planned.
See docs/ROADMAP.txt for the development plan.";

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => println!("{HELP}"),
        [arg] if arg == "--help" || arg == "-h" => println!("{HELP}"),
        [arg] if arg == "--version" || arg == "-V" => {
            println!("lakevitals {}", env!("CARGO_PKG_VERSION"));
        }
        _ => {
            eprintln!("Unsupported command or arguments. Run lakevitals --help.");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
