mod analyzer;
mod cli;
mod collector;
mod jobs;
mod model;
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
