mod scope;

use std::{
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};

use clap::{Parser, Subcommand};
use cssassay_core::{Policy, Profile, Receipt, Source, VERSION, Verdict, catalog, check};

#[derive(Parser)]
#[command(version, about)]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Inspect CSS files or directories and emit a scoped verdict.
    #[command(visible_alias = "scan")]
    Check {
        #[arg(required = true, value_name = "PATH")]
        paths: Vec<PathBuf>,
        /// Use modern to enforce policy or audit to report migration advice.
        #[arg(long, default_value = "modern")]
        profile: Profile,
        /// Check a minimum browser version. Repeat to add browsers.
        #[arg(long, value_name = "BROWSER=VERSION")]
        target: Vec<String>,
        /// Emit the full versioned receipt as JSON.
        #[arg(long)]
        json: bool,
    },
    /// List the rule catalogue.
    Catalog {
        #[arg(long)]
        json: bool,
    },
    /// Show when a rule applies and how to respond.
    Explain { rule: String },
    /// Check whether the executable can load its bundled data.
    Doctor,
}

fn main() -> ExitCode {
    let arguments = Args::parse();
    let mut output = io::BufWriter::new(io::stdout().lock());
    match run(arguments.command, &mut output).and_then(|code| output.flush().map(|()| code)) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            diagnostic(format_args!("CssAssay could not write output: {error}"));
            ExitCode::from(Verdict::ToolFailure.exit_code())
        }
    }
}

fn diagnostic(message: std::fmt::Arguments<'_>) {
    // A broken diagnostic stream must not replace the primary exit code with a panic.
    let _ = writeln!(io::stderr().lock(), "{message}");
}

fn run(command: Command, output: &mut impl Write) -> io::Result<u8> {
    match command {
        Command::Check {
            paths,
            profile,
            target,
            json,
        } => {
            let targets = target.iter().map(String::as_str).collect::<Vec<_>>();
            let policy = match Policy::new(profile, &targets) {
                Ok(policy) => policy,
                Err(error) => {
                    diagnostic(format_args!("{error}"));
                    return Ok(64);
                }
            };
            let discovered = scope::read_paths(&paths);
            let sources = discovered
                .files
                .iter()
                .map(|(path, css)| Source { path, css })
                .collect();
            let receipt = check(sources, &policy, discovered.gaps);
            if json {
                write_json(output, &receipt)?;
            } else {
                write_receipt(output, &receipt)?;
            }
            Ok(receipt.verdict.exit_code())
        }
        Command::Catalog { json } => {
            if json {
                write_json(output, catalog())?;
            } else {
                for rule in catalog() {
                    writeln!(output, "{} [{}] {}", rule.id, rule.modern_level, rule.title)?;
                }
            }
            Ok(0)
        }
        Command::Explain { rule } => {
            if let Some(rule) = catalog().iter().find(|entry| entry.id == rule) {
                writeln!(output, "{} — {}\n{}", rule.id, rule.title, rule.explanation)?;
                Ok(0)
            } else {
                diagnostic(format_args!(
                    "Unknown rule {rule}. Run cssassay catalog to list rules."
                ));
                Ok(64)
            }
        }
        Command::Doctor => {
            let policy = Policy::new(Profile::Modern, &[]).map_err(io::Error::other)?;
            let sample = Source {
                path: "doctor.css",
                css: ".sample { display: grid; }",
            };
            let receipt = check(vec![sample], &policy, Vec::new());
            writeln!(
                output,
                "CssAssay {VERSION} on {} {}",
                std::env::consts::OS,
                std::env::consts::ARCH
            )?;
            writeln!(
                output,
                "Ruleset {} · {}",
                receipt.ruleset, receipt.compatibility_data
            )?;
            writeln!(output, "Readiness check: {:?}.", receipt.verdict)?;
            if let Some(error) = receipt.tool_error {
                writeln!(output, "{error}")?;
            }
            Ok(receipt.verdict.exit_code())
        }
    }
}

fn write_json<T: serde::Serialize + ?Sized>(output: &mut impl Write, value: &T) -> io::Result<()> {
    serde_json::to_writer_pretty(&mut *output, value)?;
    writeln!(output)
}

fn write_receipt(output: &mut impl Write, receipt: &Receipt<'_>) -> io::Result<()> {
    writeln!(
        output,
        "{:?} · {} source file(s) · {:?} profile",
        receipt.verdict,
        receipt.sources.len(),
        receipt.policy.profile
    )?;
    for finding in &receipt.findings {
        writeln!(
            output,
            "{}:{}:{} · {:?} · {} · {}",
            finding.path,
            finding.location.line,
            finding.location.column,
            finding.severity,
            finding.rule,
            finding.message
        )?;
    }
    for gap in &receipt.missing_evidence {
        let position = gap
            .location
            .map(|location| format!(":{}:{}", location.line, location.column))
            .unwrap_or_default();
        writeln!(
            output,
            "{}{position} · Missing evidence · {}",
            gap.path, gap.reason
        )?;
    }
    if let Some(error) = &receipt.tool_error {
        writeln!(output, "{error}")?;
    }
    Ok(())
}
