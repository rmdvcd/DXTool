use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutputFormat {
    Text,
    Json,
}

impl OutputFormat {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "text" | "txt" => Ok(Self::Text),
            "json" => Ok(Self::Json),
            _ => Err(format!(
                "invalid format '{value}'; expected 'text' or 'json'"
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Json => "json",
        }
    }
}

/// Sections that can be collected independently.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Selection {
    pub system: bool,
    pub hardware: bool,
    pub storage: bool,
    pub network: bool,
    pub processes: bool,
    pub environment: bool,
}

impl Selection {
    pub const NAMES: [&'static str; 6] = [
        "system",
        "hardware",
        "storage",
        "network",
        "processes",
        "environment",
    ];

    pub fn all() -> Self {
        Self {
            system: true,
            hardware: true,
            storage: true,
            network: true,
            processes: true,
            environment: true,
        }
    }

    pub fn none() -> Self {
        Self {
            system: false,
            hardware: false,
            storage: false,
            network: false,
            processes: false,
            environment: false,
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        let mut selection = Self::none();
        let mut all = false;
        let mut found = false;
        for item in value.split(',') {
            let item = item.trim().to_ascii_lowercase();
            if item.is_empty() {
                return Err("checks list contains an empty item".to_string());
            }
            found = true;
            match item.as_str() {
                "all" => all = true,
                "system" => selection.system = true,
                "hardware" => selection.hardware = true,
                "storage" | "disk" => selection.storage = true,
                "network" => selection.network = true,
                "processes" | "process" => selection.processes = true,
                "environment" | "env" => selection.environment = true,
                _ => {
                    return Err(format!(
                        "unknown section '{item}'; expected one of: {}",
                        Self::NAMES.join(", ")
                    ))
                }
            }
        }
        if !found {
            return Err("checks list cannot be empty".to_string());
        }
        if all {
            Ok(Self::all())
        } else {
            Ok(selection)
        }
    }

    pub fn selected(&self, name: &str) -> bool {
        match name {
            "system" => self.system,
            "hardware" => self.hardware,
            "storage" => self.storage,
            "network" => self.network,
            "processes" => self.processes,
            "environment" => self.environment,
            _ => false,
        }
    }

    pub fn names(&self) -> Vec<&'static str> {
        Self::NAMES
            .iter()
            .copied()
            .filter(|name| self.selected(name))
            .collect()
    }
}

impl Default for Selection {
    fn default() -> Self {
        Self::all()
    }
}

#[derive(Clone, Debug)]
pub struct Options {
    pub format: OutputFormat,
    pub selection: Selection,
    pub output: Option<PathBuf>,
    pub strict: bool,
    pub verbose: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            format: OutputFormat::Text,
            selection: Selection::all(),
            output: None,
            strict: false,
            verbose: false,
        }
    }
}

impl Options {
    fn from_env() -> Result<Self, String> {
        let mut options = Self::default();
        if let Some(value) = env::var_os("DXDIAG_FORMAT") {
            options.format = OutputFormat::parse(&value.to_string_lossy())?;
        }
        if let Some(value) = env::var_os("DXDIAG_CHECKS") {
            options.selection = Selection::parse(&value.to_string_lossy())?;
        }
        if let Some(value) = env::var_os("DXDIAG_OUTPUT") {
            let value = value.to_string_lossy();
            if value.is_empty() {
                return Err("DXDIAG_OUTPUT cannot be empty".to_string());
            }
            options.output = Some(PathBuf::from(value.as_ref()));
        }
        if let Some(value) = env::var_os("DXDIAG_STRICT") {
            options.strict = parse_bool(&value.to_string_lossy(), "DXDIAG_STRICT")?;
        }
        if let Some(value) = env::var_os("DXDIAG_VERBOSE") {
            options.verbose = parse_bool(&value.to_string_lossy(), "DXDIAG_VERBOSE")?;
        }
        Ok(options)
    }

    /// Apply the deliberately small, dependency-free configuration format.
    /// Supported keys are format, checks, output, strict and verbose.
    fn apply_config(&mut self, path: &Path) -> Result<(), String> {
        let content = fs::read_to_string(path).map_err(|error| {
            format!("cannot read config '{}': {error}", path.display())
        })?;
        let mut current_section = String::new();

        for (index, raw_line) in content.lines().enumerate() {
            let line_number = index + 1;
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                current_section = line[1..line.len() - 1].trim().to_ascii_lowercase();
                if !current_section.is_empty() && current_section != "diagnostic" {
                    return Err(format!(
                        "{}:{line_number}: unknown section '[{}]'; only [diagnostic] is supported",
                        path.display(),
                        current_section
                    ));
                }
                continue;
            }
            if !current_section.is_empty() && current_section != "diagnostic" {
                return Err(format!(
                    "{}:{line_number}: key is outside [diagnostic]",
                    path.display()
                ));
            }
            let (key, value) = line.split_once('=').ok_or_else(|| {
                format!(
                    "{}:{line_number}: expected key = value",
                    path.display()
                )
            })?;
            let key = key.trim().to_ascii_lowercase();
            let value = unquote(value.trim());
            let result = match key.as_str() {
                "format" => OutputFormat::parse(value).map(|format| self.format = format),
                "checks" => Selection::parse(value).map(|selection| self.selection = selection),
                "output" => {
                    if value.is_empty() {
                        Err("output cannot be empty".to_string())
                    } else {
                        self.output = Some(PathBuf::from(value));
                        Ok(())
                    }
                }
                "strict" => parse_bool(value, "strict").map(|strict| self.strict = strict),
                "verbose" => parse_bool(value, "verbose").map(|verbose| self.verbose = verbose),
                _ => Err(format!("unknown configuration key '{key}'")),
            };
            result.map_err(|error| format!("{}:{line_number}: {error}", path.display()))?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ServeOptions {
    pub host: String,
    pub port: u16,
}

impl Default for ServeOptions {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 8080,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExecuteOptions {
    pub module: String,
    pub operation: String,
    pub target: String,
    pub confirmed: bool,
    pub dry_run: bool,
    pub audit: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Action {
    Run(Options),
    Serve(ServeOptions),
    Execute(ExecuteOptions),
    Help,
    Version,
    ListSections,
}

pub const HELP: &str = r#"dxdiag - diagnóstico de sistema para Windows y Linux

Uso:
  dxdiag [OPCIONES]

Opciones:
  -f, --format <text|json>  Formato del informe (predeterminado: text)
  -c, --checks <lista>      Secciones: system,hardware,storage,network,processes,environment
                            o all (predeterminado: all)
  -o, --output <ruta>       Escribe el informe en un archivo; '-' usa stdout
      --config <ruta>       Archivo de configuración (formato key = value)
      --strict              Devuelve 1 si hay checks warn o fail
      --no-strict           Desactiva --strict
  -v, --verbose             Muestra el progreso del recolector en stderr
      --list-sections       Enumera las secciones disponibles
  -h, --help                Muestra esta ayuda
      --version             Muestra la versión

GUI:
  dxdiag gui [--host <dirección>] [--port <puerto>]
  Puerto predeterminado: 8080. Host predeterminado: 127.0.0.1.

Módulos:
  dxdiag module run <módulo> [--operation <operación>] [--target <ruta>]
                            [--confirm] [--dry-run] [--audit <ruta>]
  Ejecuta los adaptadores implementados; los demás devuelven error.

Configuración:
  El archivo puede usar claves sueltas o una sección [diagnostic]:
    format = json
    checks = system,hardware,storage
    output = diagnostics.json
    strict = true
    verbose = false

Precedencia: CLI > archivo --config > variables DXDIAG_* > valores predeterminados.
Variables de entorno: DXDIAG_FORMAT, DXDIAG_CHECKS, DXDIAG_OUTPUT,
                      DXDIAG_STRICT, DXDIAG_VERBOSE y DXDIAG_CONFIG.

Códigos de salida: 0 = informe generado; 1 = problema en modo strict;
                   2 = error de uso, configuración o escritura.
"#;

pub fn parse_args(args: &[String]) -> Result<Action, String> {
    if args.first().map(String::as_str) == Some("module") {
        return parse_execute_args(&args[1..]);
    }
    if matches!(
        args.first().map(String::as_str),
        Some("gui") | Some("serve")
    ) {
        return parse_serve_args(&args[1..]);
    }
    if args.iter().any(|argument| argument == "--help" || argument == "-h") {
        return Ok(Action::Help);
    }
    if args.iter().any(|argument| argument == "--version") {
        return Ok(Action::Version);
    }

    let mut options = Options::from_env()?;
    if let Some(config) = find_config(args)? {
        options.apply_config(&config)?;
    }

    let mut index = 0;
    while index < args.len() {
        let argument = args[index].as_str();
        match argument {
            "--config" => {
                let _ = required_value(args, index, argument)?;
                index += 2;
            }
            "--format" | "-f" => {
                let value = required_value(args, index, argument)?;
                options.format = OutputFormat::parse(value)?;
                index += 2;
            }
            "--checks" | "-c" => {
                let value = required_value(args, index, argument)?;
                options.selection = Selection::parse(value)?;
                index += 2;
            }
            "--output" | "-o" => {
                let value = required_value(args, index, argument)?;
                options.output = Some(PathBuf::from(value));
                index += 2;
            }
            "--strict" => {
                options.strict = true;
                index += 1;
            }
            "--no-strict" => {
                options.strict = false;
                index += 1;
            }
            "--verbose" | "-v" => {
                options.verbose = true;
                index += 1;
            }
            "--list-sections" | "--list-checks" => return Ok(Action::ListSections),
            _ if argument.starts_with("--config=") => {
                index += 1;
            }
            _ if argument.starts_with("--format=") => {
                options.format = OutputFormat::parse(&argument["--format=".len()..])?;
                index += 1;
            }
            _ if argument.starts_with("--checks=") => {
                options.selection = Selection::parse(&argument["--checks=".len()..])?;
                index += 1;
            }
            _ if argument.starts_with("--output=") => {
                let value = &argument["--output=".len()..];
                if value.is_empty() {
                    return Err("--output requires a path".to_string());
                }
                options.output = Some(PathBuf::from(value));
                index += 1;
            }
            _ if argument.starts_with('-') => {
                return Err(format!("unknown option '{argument}'"));
            }
            _ => return Err(format!("unexpected argument '{argument}'")),
        }
    }
    Ok(Action::Run(options))
}

fn parse_serve_args(args: &[String]) -> Result<Action, String> {
    let mut options = ServeOptions::default();
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].as_str();
        match argument {
            "--help" | "-h" => return Ok(Action::Help),
            "--version" => return Ok(Action::Version),
            "--host" => {
                let value = required_value(args, index, argument)?;
                options.host = validate_host(value)?;
                index += 2;
            }
            "--port" => {
                let value = required_value(args, index, argument)?;
                options.port = parse_port(value)?;
                index += 2;
            }
            _ if argument.starts_with("--host=") => {
                options.host = validate_host(&argument["--host=".len()..])?;
                index += 1;
            }
            _ if argument.starts_with("--port=") => {
                options.port = parse_port(&argument["--port=".len()..])?;
                index += 1;
            }
            _ => return Err(format!("unknown GUI option '{argument}'")),
        }
    }
    Ok(Action::Serve(options))
}

fn parse_execute_args(args: &[String]) -> Result<Action, String> {
    if args.first().map(String::as_str) != Some("run") {
        return Err("expected 'module run'".to_string());
    }
    let mut module = None;
    let mut operation = "scan".to_string();
    let mut target = ".".to_string();
    let mut confirmed = false;
    let mut dry_run = false;
    let mut audit = None;
    let mut index = 1;
    while index < args.len() {
        let argument = args[index].as_str();
        match argument {
            "--module" | "-m" => {
                let value = required_value(args, index, argument)?;
                module = Some(value.to_string());
                index += 2;
            }
            "--operation" | "-o" => {
                operation = required_value(args, index, argument)?.to_string();
                index += 2;
            }
            "--target" | "-t" => {
                target = required_value(args, index, argument)?.to_string();
                index += 2;
            }
            "--confirm" => {
                confirmed = true;
                index += 1;
            }
            "--dry-run" => {
                dry_run = true;
                index += 1;
            }
            "--audit" | "-a" => {
                let value = required_value(args, index, argument)?;
                audit = Some(value.to_string());
                index += 2;
            }
            _ if argument.starts_with("--module=") => {
                let value = &argument["--module=".len()..];
                if value.is_empty() {
                    return Err("--module requires a module id".to_string());
                }
                module = Some(value.to_string());
                index += 1;
            }
            _ if argument.starts_with("--operation=") => {
                let value = &argument["--operation=".len()..];
                if value.is_empty() {
                    return Err("--operation requires a value".to_string());
                }
                operation = value.to_string();
                index += 1;
            }
            _ if argument.starts_with("--target=") => {
                let value = &argument["--target=".len()..];
                if value.is_empty() {
                    return Err("--target requires a path".to_string());
                }
                target = value.to_string();
                index += 1;
            }
            _ if argument.starts_with("--audit=") => {
                let value = &argument["--audit=".len()..];
                if value.is_empty() {
                    return Err("--audit requires a path".to_string());
                }
                audit = Some(value.to_string());
                index += 1;
            }
            _ if !argument.starts_with('-') && module.is_none() => {
                module = Some(argument.to_string());
                index += 1;
            }
            _ => return Err(format!("unknown module run option '{argument}'")),
        }
    }
    let module = module.ok_or_else(|| "module run requires a module id".to_string())?;
    if module.trim().is_empty() {
        return Err("module id cannot be empty".to_string());
    }
    Ok(Action::Execute(ExecuteOptions {
        module,
        operation,
        target,
        confirmed,
        dry_run,
        audit,
    }))
}

fn validate_host(value: &str) -> Result<String, String> {
    let host = value.trim();
    if host.is_empty() || host.contains(' ') || host.contains('\t') {
        return Err("host cannot be empty or contain whitespace".to_string());
    }
    Ok(host.to_string())
}

fn parse_port(value: &str) -> Result<u16, String> {
    value
        .parse::<u16>()
        .map_err(|_| format!("invalid port '{value}'; expected a number from 0 to 65535"))
}

fn find_config(args: &[String]) -> Result<Option<PathBuf>, String> {
    let mut config = env::var_os("DXDIAG_CONFIG").map(PathBuf::from);
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].as_str();
        if argument == "--config" {
            let value = required_value(args, index, argument)?;
            config = Some(PathBuf::from(value));
            index += 2;
        } else if let Some(value) = argument.strip_prefix("--config=") {
            if value.is_empty() {
                return Err("--config requires a path".to_string());
            }
            config = Some(PathBuf::from(value));
            index += 1;
        } else {
            index += 1;
        }
    }
    Ok(config)
}

fn required_value<'a>(args: &'a [String], index: usize, option: &str) -> Result<&'a str, String> {
    args.get(index + 1)
        .map(String::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("{option} requires a value"))
}

fn parse_bool(value: &str, name: &str) -> Result<bool, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(format!(
            "invalid boolean '{value}' for {name}; expected true or false"
        )),
    }
}

fn unquote(value: &str) -> &str {
    if value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\'')))
    {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn selection_accepts_aliases_and_rejects_unknown_names() {
        let selection = Selection::parse("system, disk,env").unwrap();
        assert!(selection.system);
        assert!(selection.storage);
        assert!(selection.environment);
        assert!(!selection.network);
        assert!(Selection::parse("unknown").is_err());
        assert!(Selection::parse("all,unknown").is_err());
        assert!(Selection::parse("").is_err());
    }

    #[test]
    fn cli_options_override_defaults() {
        let action = parse_args(&args(&[
            "--format=json",
            "--checks",
            "system,network",
            "--strict",
        ]))
        .unwrap();
        match action {
            Action::Run(options) => {
                assert_eq!(options.format, OutputFormat::Json);
                assert!(options.selection.system);
                assert!(options.selection.network);
                assert!(!options.selection.hardware);
                assert!(options.strict);
            }
            _ => panic!("expected run action"),
        }
    }

    #[test]
    fn config_file_is_applied_before_cli() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = env::temp_dir().join(format!("dxdiag-config-{unique}.conf"));
        fs::write(
            &path,
            "[diagnostic]\nformat = text\nchecks = hardware\nstrict = true\n",
        )
        .unwrap();
        let action = parse_args(&args(&[
            "--config",
            path.to_str().unwrap(),
            "--format",
            "json",
            "--checks",
            "system",
        ]))
        .unwrap();
        let _ = fs::remove_file(path);
        match action {
            Action::Run(options) => {
                assert_eq!(options.format, OutputFormat::Json);
                assert!(options.selection.system);
                assert!(!options.selection.hardware);
                assert!(options.strict);
            }
            _ => panic!("expected run action"),
        }
    }

    #[test]
    fn gui_command_parses_host_and_port() {
        let action = parse_args(&args(&[
            "gui",
            "--host",
            "0.0.0.0",
            "--port",
            "9090",
        ]))
        .unwrap();
        match action {
            Action::Serve(options) => {
                assert_eq!(options.host, "0.0.0.0");
                assert_eq!(options.port, 9090);
            }
            _ => panic!("expected serve action"),
        }
        assert!(parse_args(&args(&["gui", "--port", "70000"])).is_err());
        assert!(parse_args(&args(&["gui", "--host", ""])).is_err());
    }

    #[test]
    fn module_command_parses_execution_options() {
        let action = parse_args(&args(&[
            "module",
            "run",
            "storage_analysis",
            "--operation",
            "analyze",
            "--target",
            "/tmp",
            "--confirm",
            "--dry-run",
            "--audit",
            "/tmp/audit.jsonl",
        ]))
        .unwrap();
        match action {
            Action::Execute(options) => {
                assert_eq!(options.module, "storage_analysis");
                assert_eq!(options.operation, "analyze");
                assert_eq!(options.target, "/tmp");
                assert!(options.confirmed);
                assert!(options.dry_run);
                assert_eq!(options.audit.as_deref(), Some("/tmp/audit.jsonl"));
            }
            _ => panic!("expected execute action"),
        }
        assert!(parse_args(&args(&["module", "run"])).is_err());
        assert!(parse_args(&args(&["module", "run", "hardware", "--operation"])).is_err());
    }

    #[test]
    fn missing_option_value_is_an_error() {
        assert!(parse_args(&args(&["--format"])).is_err());
        assert!(parse_args(&args(&["--unknown"])).is_err());
    }
}
