use crate::cli::Selection;
use crate::model::{Check, CheckStatus, Platform, Report, Section};
use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::process::Command;

mod linux;
mod windows;

const MAX_DISKS: usize = 32;
const MAX_INTERFACES: usize = 64;
const MAX_PROCESSES: usize = 50;

/// A section plus non-fatal collection errors.
///
/// A missing optional utility should not discard data collected from other
/// sources. The errors are attached to the report by `finish_section`.
pub struct Collected {
    pub section: Section,
    pub errors: Vec<String>,
}

impl Collected {
    pub fn new(name: &str) -> Self {
        Self {
            section: Section::new(name),
            errors: Vec::new(),
        }
    }

    pub fn error(name: &str, message: impl Into<String>) -> Self {
        Self {
            section: Section::new(name),
            errors: vec![message.into()],
        }
    }

    pub fn push_error(&mut self, message: impl Into<String>) {
        self.errors.push(message.into());
    }
}

#[derive(Debug, Default, Eq, PartialEq)]
pub struct DiskEntry {
    pub name: String,
    pub filesystem: String,
    /// `fixed`, `pseudo` or `network`; checks only assess fixed disks.
    pub kind: String,
    pub size_bytes: u64,
    pub available_bytes: u64,
    pub mount: String,
}

#[derive(Debug, Default, Eq, PartialEq)]
pub struct NetworkEntry {
    pub name: String,
    pub address: String,
    pub family: String,
    pub mac: String,
}

#[derive(Debug, Default, Eq, PartialEq)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
}

/// Collect only the sections requested by the caller.
pub fn collect(selection: &Selection) -> Report {
    let platform = Platform::current();
    let mut report = Report::new(platform);
    if platform == Platform::Unsupported {
        report.add_collection_error(
            "system",
            "this build supports Windows and Linux only".to_string(),
        );
        return report;
    }

    if selection.system {
        finish_section(&mut report, "system", collect_system(platform));
    }
    if selection.hardware {
        finish_section(&mut report, "hardware", collect_hardware(platform));
    }
    if selection.storage {
        finish_section(&mut report, "storage", collect_storage(platform));
    }
    if selection.network {
        finish_section(&mut report, "network", collect_network(platform));
    }
    if selection.processes {
        finish_section(&mut report, "processes", collect_processes(platform));
    }
    if selection.environment {
        finish_section(&mut report, "environment", collect_environment());
    }

    evaluate_checks(&mut report);
    report
}

fn collect_system(platform: Platform) -> Collected {
    match platform {
        Platform::Linux => linux::system(),
        Platform::Windows => windows::system(),
        Platform::Unsupported => Collected::error("system", "unsupported platform"),
    }
}

fn collect_hardware(platform: Platform) -> Collected {
    match platform {
        Platform::Linux => linux::hardware(),
        Platform::Windows => windows::hardware(),
        Platform::Unsupported => Collected::error("hardware", "unsupported platform"),
    }
}

fn collect_storage(platform: Platform) -> Collected {
    match platform {
        Platform::Linux => linux::storage(),
        Platform::Windows => windows::storage(),
        Platform::Unsupported => Collected::error("storage", "unsupported platform"),
    }
}

fn collect_network(platform: Platform) -> Collected {
    match platform {
        Platform::Linux => linux::network(),
        Platform::Windows => windows::network(),
        Platform::Unsupported => Collected::error("network", "unsupported platform"),
    }
}

fn collect_processes(platform: Platform) -> Collected {
    match platform {
        Platform::Linux => linux::processes(),
        Platform::Windows => windows::processes(),
        Platform::Unsupported => Collected::error("processes", "unsupported platform"),
    }
}

fn finish_section(report: &mut Report, name: &str, collected: Collected) {
    for error in collected.errors {
        report.add_collection_error(name, error);
    }
    report.sections.push(collected.section);
}

fn collect_environment() -> Collected {
    // Deliberately allow-list variables. In particular, do not dump the whole
    // environment: it commonly contains credentials and access tokens.
    const VARIABLES: [&str; 18] = [
        "HOME",
        "USER",
        "LOGNAME",
        "USERNAME",
        "USERPROFILE",
        "PATH",
        "LANG",
        "LC_ALL",
        "SHELL",
        "TMPDIR",
        "TEMP",
        "TMP",
        "OS",
        "COMPUTERNAME",
        "CARGO_HOME",
        "RUSTUP_HOME",
        "DXDIAG_FORMAT",
        "DXDIAG_CHECKS",
    ];
    let mut collected = Collected::new("environment");
    for name in VARIABLES {
        if let Some(value) = env::var_os(name) {
            if !value.is_empty() {
                collected.section.push(
                    name.to_ascii_lowercase(),
                    clean_text(&value.to_string_lossy()),
                );
            }
        }
    }
    collected
}

pub fn command_output(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("cannot execute {program}: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = clean_text(stderr.trim());
        if detail.is_empty() {
            return Err(format!("{program} exited with {}", output.status));
        }
        return Err(format!("{program} failed: {detail}"));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn read_text(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("cannot read {path}: {error}"))
}

pub fn clean_text(value: &str) -> String {
    value.replace(['\r', '\n', '\t'], " ").trim().to_string()
}

pub fn storage_section(entries: Vec<DiskEntry>) -> Section {
    let mut section = Section::new("storage");
    section.push("disk_count", entries.len().to_string());
    if entries.len() > MAX_DISKS {
        section.push("disk_truncated", "true");
    }
    for (index, entry) in entries.iter().take(MAX_DISKS).enumerate() {
        let prefix = format!("disk.{index}");
        section.push(format!("{prefix}.name"), clean_text(&entry.name));
        section.push(
            format!("{prefix}.filesystem"),
            clean_text(&entry.filesystem),
        );
        section.push(
            format!("{prefix}.kind"),
            if entry.kind.is_empty() {
                "fixed"
            } else {
                entry.kind.as_str()
            },
        );
        section.push(format!("{prefix}.size_bytes"), entry.size_bytes.to_string());
        section.push(
            format!("{prefix}.available_bytes"),
            entry.available_bytes.to_string(),
        );
        section.push(format!("{prefix}.mount"), clean_text(&entry.mount));
    }
    section
}

pub fn network_section(entries: Vec<NetworkEntry>) -> Section {
    let mut section = Section::new("network");
    let interfaces: BTreeSet<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    section.push("interface_count", interfaces.len().to_string());
    section.push("address_count", entries.len().to_string());
    if entries.len() > MAX_INTERFACES {
        section.push("addresses_truncated", "true");
    }
    for (index, entry) in entries.iter().take(MAX_INTERFACES).enumerate() {
        let prefix = format!("interface.{index}");
        section.push(format!("{prefix}.name"), clean_text(&entry.name));
        section.push(format!("{prefix}.address"), clean_text(&entry.address));
        section.push(format!("{prefix}.family"), clean_text(&entry.family));
        section.push(format!("{prefix}.mac"), clean_text(&entry.mac));
    }
    section
}

pub fn processes_section(total: usize, entries: Vec<ProcessEntry>) -> Section {
    let mut section = Section::new("processes");
    let shown = entries.len().min(MAX_PROCESSES);
    section.push("process_count", total.to_string());
    section.push("processes_shown", shown.to_string());
    if total > shown || entries.len() > shown {
        section.push("processes_truncated", "true");
    }
    for (index, entry) in entries.iter().take(MAX_PROCESSES).enumerate() {
        let prefix = format!("process.{index}");
        section.push(format!("{prefix}.pid"), entry.pid.to_string());
        section.push(format!("{prefix}.name"), clean_text(&entry.name));
    }
    section
}

fn evaluate_checks(report: &mut Report) {
    let mut checks = Vec::new();

    if let Some(section) = report.section("system") {
        let identified = section
            .get("os")
            .map(|value| !value.is_empty() && value != "unknown")
            .unwrap_or(false);
        checks.push(Check::new(
            "system.identified",
            "system",
            if identified {
                CheckStatus::Pass
            } else {
                CheckStatus::Warn
            },
            if identified {
                "operating system identified".to_string()
            } else {
                "operating system could not be identified".to_string()
            },
        ));
    }

    if let Some(section) = report.section("hardware") {
        if let Some(total) = section.get_u64("memory_total_bytes") {
            let available = section.get_u64("memory_available_bytes").unwrap_or(0);
            let (status, message) = if total == 0 {
                (CheckStatus::Skip, "memory size is unavailable".to_string())
            } else if available.saturating_mul(10) < total {
                (
                    CheckStatus::Warn,
                    format!(
                        "low available memory: {available} of {total} bytes ({}%)",
                        available.saturating_mul(100) / total
                    ),
                )
            } else {
                (
                    CheckStatus::Pass,
                    format!("memory available: {available} of {total} bytes"),
                )
            };
            checks.push(Check::new(
                "hardware.memory",
                "hardware",
                status,
                message,
            ));
        }
    }

    if let Some(section) = report.section("storage") {
        checks.push(storage_check(section));
    }

    if let Some(section) = report.section("network") {
        let addresses: Vec<&str> = section
            .fields
            .iter()
            .filter(|field| {
                field.key.starts_with("interface.") && field.key.ends_with(".address")
            })
            .map(|field| field.value.as_str())
            .collect();
        let non_loopback = addresses.iter().any(|address| {
            let address = address.trim();
            !address.is_empty()
                && address != "0.0.0.0"
                && address != "::"
                && address != "::1"
                && !address.starts_with("127.")
        });
        checks.push(Check::new(
            "network.local_interfaces",
            "network",
            if non_loopback {
                CheckStatus::Pass
            } else {
                CheckStatus::Warn
            },
            if non_loopback {
                "at least one non-loopback local address was found".to_string()
            } else if addresses.is_empty() {
                "no local IP addresses were reported".to_string()
            } else {
                "only loopback or unspecified local addresses were reported".to_string()
            },
        ));
    }

    if let Some(section) = report.section("processes") {
        let count = section.get_u64("process_count").unwrap_or(0);
        checks.push(Check::new(
            "processes.enumerated",
            "processes",
            if count > 0 {
                CheckStatus::Pass
            } else {
                CheckStatus::Warn
            },
            if count > 0 {
                format!("{count} processes enumerated")
            } else {
                "no processes were enumerated".to_string()
            },
        ));
    }

    if let Some(section) = report.section("environment") {
        checks.push(Check::new(
            "environment.allowlist",
            "environment",
            if section.fields.is_empty() {
                CheckStatus::Skip
            } else {
                CheckStatus::Pass
            },
            if section.fields.is_empty() {
                "no allow-listed environment variables were present".to_string()
            } else {
                format!("{} allow-listed environment variables collected", section.fields.len())
            },
        ));
    }

    report.checks.extend(checks);
}

fn storage_check(section: &Section) -> Check {
    let mut valid_disks = 0;
    let mut worst_status = CheckStatus::Pass;
    let mut worst_message = String::new();

    for field in &section.fields {
        if !field.key.starts_with("disk.") || !field.key.ends_with(".size_bytes") {
            continue;
        }
        let size = match field.value.parse::<u64>() {
            Ok(size) if size > 0 => size,
            _ => continue,
        };
        let prefix = field.key.trim_end_matches("size_bytes");
        let kind = section
            .get(&format!("{prefix}kind"))
            .unwrap_or("fixed");
        if kind != "fixed" {
            continue;
        }
        let available = match section.get_u64(&format!("{prefix}available_bytes")) {
            Some(available) => available,
            None => continue,
        };
        valid_disks += 1;
        let percent = available.saturating_mul(100) / size;
        let (status, message) = if percent < 1 {
            (
                CheckStatus::Fail,
                format!(
                    "critical space on {}: {available} of {size} bytes available ({percent}%)",
                    section.get(&format!("{prefix}mount")).unwrap_or("unknown")
                ),
            )
        } else if percent < 10 || available < 1_073_741_824 {
            (
                CheckStatus::Warn,
                format!(
                    "low space on {}: {available} of {size} bytes available ({percent}%)",
                    section.get(&format!("{prefix}mount")).unwrap_or("unknown")
                ),
            )
        } else {
            (
                CheckStatus::Pass,
                format!(
                    "space on {}: {available} of {size} bytes available ({percent}%)",
                    section.get(&format!("{prefix}mount")).unwrap_or("unknown")
                ),
            )
        };
        if status == CheckStatus::Fail
            || (status == CheckStatus::Warn && worst_status == CheckStatus::Pass)
            || (status == CheckStatus::Pass && worst_message.is_empty())
        {
            worst_status = status;
            worst_message = message;
        }
    }

    if valid_disks == 0 {
        Check::new(
            "storage.space",
            "storage",
            CheckStatus::Skip,
            "no fixed disks with size and free-space data were reported",
        )
    } else {
        Check::new("storage.space", "storage", worst_status, worst_message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_check_distinguishes_critical_and_low_space() {
        let mut section = Section::new("storage");
        section.push("disk.0.size_bytes", "10000000000");
        section.push("disk.0.available_bytes", "50000000");
        section.push("disk.0.mount", "/");
        let check = storage_check(&section);
        assert_eq!(check.status, CheckStatus::Fail);

        section.fields[1].value = "500000000".to_string();
        assert_eq!(storage_check(&section).status, CheckStatus::Warn);

        section.fields[1].value = "5000000000".to_string();
        assert_eq!(storage_check(&section).status, CheckStatus::Pass);
    }

    #[test]
    fn section_builders_limit_output_and_keep_counts() {
        let disks = (0..40)
            .map(|index| DiskEntry {
                name: format!("disk{index}"),
                size_bytes: 100,
                available_bytes: 50,
                ..DiskEntry::default()
            })
            .collect();
        let section = storage_section(disks);
        assert_eq!(section.get("disk_count"), Some("40"));
        assert_eq!(section.get("disk_truncated"), Some("true"));
        assert!(section.get("disk.31.name").is_some());
        assert!(section.get("disk.32.name").is_none());
    }

    #[test]
    fn process_builder_reports_the_bounded_sample() {
        let entries = (0..60)
            .map(|pid| ProcessEntry {
                pid,
                name: format!("process{pid}"),
            })
            .collect();
        let section = processes_section(60, entries);
        assert_eq!(section.get("process_count"), Some("60"));
        assert_eq!(section.get("processes_shown"), Some("50"));
        assert_eq!(section.get("processes_truncated"), Some("true"));
        assert!(section.get("process.49.pid").is_some());
        assert!(section.get("process.50.pid").is_none());
    }
}
