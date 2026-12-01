//! Inspect a compatible local Delta table without reading its data files.

use std::env;
use std::path::Path;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use lakevitals::model::UnixMillis;
use lakevitals::sources::delta::LocalDeltaReader;

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [path] = args.as_slice() else {
        eprintln!("Usage: cargo run --example inspect_local -- <local-table-path>");
        return ExitCode::from(2);
    };
    let now = match SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
    {
        Some(milliseconds) => UnixMillis(milliseconds),
        None => {
            eprintln!("The system clock cannot provide a supported collection timestamp");
            return ExitCode::FAILURE;
        }
    };
    match LocalDeltaReader::new().read_snapshot(Path::new(path), now) {
        Ok(snapshot) => {
            println!("Table: {}", snapshot.identity.table.id.escape_debug());
            println!("Delta version: {}", snapshot.identity.revision);
            if let Some(schema) = snapshot.metadata.schema.complete_value() {
                println!("Schema fields: {}", schema.len());
            }
            if let Some(files) = snapshot.metadata.active_files.complete_value() {
                println!("Active files: {}", files.len());
            }
            println!("Metadata inventory only; no health checks were evaluated.");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
