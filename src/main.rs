mod analyzer;
mod cli;
mod collector;
mod executor;
mod jobs;
mod model;
mod powershell;
mod server;

use cli::{Action, Options, HELP};
use std::fs;
use std::path::Path;
use std::process;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let exit_code = match cli::parse_args(&args) {
        Ok(Action::Help) => {
            print!("{HELP}");
            0
        }
        Ok(Action::Version) => {
            println!("dxdiag {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Ok(Action::ListSections) => {
            print_sections();
            0
        }
        Ok(Action::Serve(options)) => match server::run(options) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("error: {error}");
                2
            }
        },
        Ok(Action::Execute(options)) => {
            let result = if options.confirmed || options.dry_run {
                executor::execute_module_with_options(
                    &options.module,
                    &options.operation,
                    &options.target,
                    options.confirmed,
                    options.dry_run,
                )
            } else {
                executor::execute_module(&options.module, &options.operation, &options.target)
            };
            let audit_error = options.audit.as_deref().and_then(|path| {
                executor::append_audit(
                    Path::new(path),
                    &options.module,
                    &options.operation,
                    &options.target,
                    &result,
                )
                .err()
            });
            match (result, audit_error) {
                (Ok(outcome), None) => {
                    println!("{}", outcome.to_json());
                    0
                }
                (Err(error), audit_error) => {
                    eprintln!("error: {error}");
                    if let Some(audit_error) = audit_error {
                        eprintln!("error: {audit_error}");
                    }
                    2
                }
                (Ok(_), Some(error)) => {
                    eprintln!("error: {error}");
                    2
                }
            }
        }
        Ok(Action::Run(options)) => run(options),
        Err(error) => {
            eprintln!("error: {error}\n\n{HELP}");
            2
        }
    };
    if exit_code != 0 {
        process::exit(exit_code);
    }
}

fn run(options: Options) -> i32 {
    if options.verbose {
        eprintln!(
            "dxdiag: recolectando {} en formato {}",
            options.selection.names().join(", "),
            options.format.as_str()
        );
    }
    let report = collector::collect(&options.selection);
    let rendered = match options.format {
        cli::OutputFormat::Text => report.to_text(),
        cli::OutputFormat::Json => report.to_json(),
    };

    let write_result = match options.output.as_deref() {
        Some(path) if path != Path::new("-") => fs::write(path, rendered),
        _ => {
            print!("{rendered}");
            Ok(())
        }
    };
    if let Err(error) = write_result {
        eprintln!(
            "error: cannot write report '{}': {error}",
            options
                .output
                .as_deref()
                .unwrap_or_else(|| Path::new("-"))
                .display()
        );
        return 2;
    }

    if options.verbose {
        eprintln!(
            "dxdiag: informe completado ({} secciones, {} checks)",
            report.sections.len(),
            report.checks.len()
        );
    }
    if options.strict && report.has_problems() {
        1
    } else {
        0
    }
}

fn print_sections() {
    println!("Secciones disponibles:");
    println!("  system       SO, kernel, hostname, usuario, uptime y CPUs");
    println!("  hardware     Modelo de CPU y memoria física");
    println!("  storage      Discos lógicos/montados y espacio disponible");
    println!("  network      Direcciones IP locales e información de interfaces");
    println!("  processes    Conteo de procesos y muestra limitada");
    println!("  environment  Variables de entorno permitidas y no secretas");
    println!("\nUtilice --checks <lista> o --checks all para seleccionar secciones.");
}
