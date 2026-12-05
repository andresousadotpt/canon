use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "canon",
    version,
    about = "Self-hosted catalog of tested, versioned snippets"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check a catalog checkout and print a JSON report.
    Validate {
        /// Root of the catalog checkout (the folder that contains `snippets/`).
        path: PathBuf,
    },
    /// Serve a catalog over HTTP.
    Serve {
        /// Operator config file (TOML).
        #[arg(long)]
        config: PathBuf,
    },
}

const EXIT_PROBLEMS_FOUND: u8 = 1;
const EXIT_CANNOT_RUN: u8 = 2;

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Validate { path } => validate(&path),
        Command::Serve { config } => serve(&config),
    }
}

fn serve(config: &Path) -> ExitCode {
    match canon::serve::run(config) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("canon serve: {e}");
            ExitCode::from(EXIT_CANNOT_RUN)
        }
    }
}

fn validate(path: &Path) -> ExitCode {
    let report = match canon::validate::run(path) {
        Ok(report) => report,
        Err(e) => {
            eprintln!("canon validate: {}: {e}", path.display());
            return ExitCode::from(EXIT_CANNOT_RUN);
        }
    };
    let printed = report
        .to_json()
        .map_err(io::Error::other)
        .and_then(|json| writeln!(io::stdout().lock(), "{json}"));
    if let Err(e) = printed {
        eprintln!("canon validate: cannot write the report: {e}");
        return ExitCode::from(EXIT_CANNOT_RUN);
    }
    if report.has_errors() {
        ExitCode::from(EXIT_PROBLEMS_FOUND)
    } else {
        ExitCode::SUCCESS
    }
}
