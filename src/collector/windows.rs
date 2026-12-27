use super::{
    clean_text, command_output, network_section, processes_section, storage_section, Collected,
    DiskEntry, NetworkEntry, ProcessEntry,
};
use std::collections::BTreeMap;

const RECORD_SEPARATOR: char = '\u{1f}';

const PRELUDE: &str = r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$ErrorActionPreference = 'Stop'
function Write-Record {
    param([string]$Kind, [string[]]$Values)
    $cells = @($Kind) + $Values
    [Console]::Out.WriteLine(($cells -join [char]31))
}
"#;

const SYSTEM_SCRIPT: &str = r#"
$os = Get-CimInstance Win32_OperatingSystem
$boot = $null
if ($os -and $os.LastBootUpTime) {
    $boot = [Management.ManagementDateTimeConverter]::ToDateTime($os.LastBootUpTime)
}
$uptime = 0
if ($boot) {
    $uptime = [Math]::Max(0, ([DateTime]::Now - $boot).TotalSeconds)
}
Write-Record 'SYSTEM' @(
    'platform', 'windows',
    'os', [string]$os.Caption,
    'os_name', [string]$os.Caption,
    'version', [string]$os.Version,
    'kernel', [string]$os.Version,
    'architecture', [string]$env:PROCESSOR_ARCHITECTURE,
    'hostname', [string]$env:COMPUTERNAME,
    'user', [string]$env:USERNAME,
    'uptime_seconds', [string][Math]::Round($uptime),
    'cpu_count', [string]$env:NUMBER_OF_PROCESSORS
)
"#;

const HARDWARE_SCRIPT: &str = r#"
$os = Get-CimInstance Win32_OperatingSystem
$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
$total = [uint64]$os.TotalVisibleMemorySize * 1024
$available = [uint64]$os.FreePhysicalMemory * 1024
Write-Record 'HARDWARE' @(
    'cpu_model', [string]$cpu.Name,
    'memory_total_bytes', [string]$total,
    'memory_available_bytes', [string]$available,
    'memory_free_bytes', [string]$available
)
"#;

const STORAGE_SCRIPT: &str = r#"
$disks = Get-CimInstance Win32_LogicalDisk | Where-Object { $_.DriveType -eq 3 }
foreach ($disk in $disks) {
    $size = [uint64]$disk.Size
    $free = [uint64]$disk.FreeSpace
    Write-Record 'DISK' @(
        [string]$disk.DeviceID,
        [string]$disk.FileSystem,
        [string]$size,
        [string]$free,
        [string]$disk.DeviceID
    )
}
"#;

const NETWORK_SCRIPT: &str = r#"
$adapters = Get-CimInstance Win32_NetworkAdapterConfiguration | Where-Object { $_.IPEnabled }
foreach ($adapter in $adapters) {
    $addresses = @($adapter.IPAddress | Where-Object { $_ })
    foreach ($address in $addresses) {
        $family = if ([string]$address -match ':') { 'ipv6' } else { 'ipv4' }
        Write-Record 'NETWORK' @(
            [string]$adapter.Description,
            [string]$address,
            $family,
            [string]$adapter.MACAddress
        )
    }
}
"#;

const PROCESSES_SCRIPT: &str = r#"
$processes = @(Get-Process -ErrorAction SilentlyContinue)
Write-Record 'PROCESS_COUNT' @([string]$processes.Count)
$processes | Sort-Object Id | Select-Object -First 50 | ForEach-Object {
    Write-Record 'PROCESS' @([string]$_.Id, [string]$_.ProcessName)
}
"#;

pub fn system() -> Collected {
    let mut collected = Collected::new("system");
    collected.section.push("platform", "windows");
    match powershell(&format!("{PRELUDE}\n{SYSTEM_SCRIPT}")) {
        Ok(output) => {
            let values = parse_key_values(&output, "SYSTEM");
            let no_os = values
                .get("os")
                .map(|value| value.is_empty())
                .unwrap_or(true);
            if no_os {
                collected.push_error("PowerShell returned no usable SYSTEM records");
            }
            for key in [
                "os",
                "os_name",
                "version",
                "kernel",
                "architecture",
                "hostname",
                "user",
            ] {
                collected.section.push(
                    key,
                    values.get(key).map(String::as_str).unwrap_or("unknown"),
                );
            }
            collected.section.push(
                "uptime_seconds",
                values.get("uptime_seconds").cloned().unwrap_or_else(|| "0".to_string()),
            );
            collected.section.push(
                "cpu_count",
                values.get("cpu_count").cloned().unwrap_or_else(|| "0".to_string()),
            );
        }
        Err(error) => collected.push_error(error),
    }
    collected
}

pub fn hardware() -> Collected {
    let mut collected = Collected::new("hardware");
    match powershell(&format!("{PRELUDE}\n{HARDWARE_SCRIPT}")) {
        Ok(output) => {
            let values = parse_key_values(&output, "HARDWARE");
            if values.is_empty() {
                collected.push_error("PowerShell returned no HARDWARE records");
            }
            collected.section.push(
                "cpu_model",
                values.get("cpu_model").map(String::as_str).unwrap_or("unknown"),
            );
            for key in [
                "memory_total_bytes",
                "memory_available_bytes",
                "memory_free_bytes",
            ] {
                collected.section.push(
                    key,
                    values.get(key).cloned().unwrap_or_else(|| "0".to_string()),
                );
            }
        }
        Err(error) => {
            collected.push_error(error);
            collected.section.push("cpu_model", "unknown");
            collected.section.push("memory_total_bytes", "0");
            collected.section.push("memory_available_bytes", "0");
            collected.section.push("memory_free_bytes", "0");
        }
    }
    collected
}

pub fn storage() -> Collected {
    let mut collected = Collected::new("storage");
    match powershell(&format!("{PRELUDE}\n{STORAGE_SCRIPT}")) {
        Ok(output) => {
            let entries = parse_disks(&output);
            collected.section = storage_section(entries);
        }
        Err(error) => {
            collected.push_error(error);
            collected.section = storage_section(Vec::new());
        }
    }
    collected
}

pub fn network() -> Collected {
    let mut collected = Collected::new("network");
    match powershell(&format!("{PRELUDE}\n{NETWORK_SCRIPT}")) {
        Ok(output) => {
            let entries = parse_network(&output);
            collected.section = network_section(entries);
        }
        Err(error) => {
            collected.push_error(error);
            collected.section = network_section(Vec::new());
        }
    }
    collected
}

pub fn processes() -> Collected {
    let mut collected = Collected::new("processes");
    match powershell(&format!("{PRELUDE}\n{PROCESSES_SCRIPT}")) {
        Ok(output) => {
            let (total, entries) = parse_processes(&output);
            collected.section = processes_section(total, entries);
        }
        Err(error) => {
            collected.push_error(error);
            collected.section = processes_section(0, Vec::new());
        }
    }
    collected
}

fn powershell(script: &str) -> Result<String, String> {
    let primary = if cfg!(target_os = "windows") {
        "powershell.exe"
    } else {
        "powershell"
    };
    let fallback = if primary == "pwsh" { "powershell.exe" } else { "pwsh" };
    let args = ["-NoProfile", "-NonInteractive", "-Command", script];
    match command_output(primary, &args) {
        Ok(output) => Ok(output),
        Err(primary_error) => command_output(fallback, &args)
            .map_err(|fallback_error| format!("{primary_error}; {fallback_error}")),
    }
}

/// Parse the unit-separator record protocol emitted by the PowerShell scripts.
pub fn parse_records(content: &str) -> Vec<Vec<String>> {
    content
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.trim_start_matches('\u{feff}'))
        .map(|line| {
            line.split(RECORD_SEPARATOR)
                .map(clean_text)
                .collect::<Vec<_>>()
        })
        .filter(|cells| cells.len() > 1)
        .collect()
}

pub fn parse_key_values(content: &str, kind: &str) -> BTreeMap<String, String> {
    let mut values = BTreeMap::new();
    for cells in parse_records(content) {
        if cells.first().map(String::as_str) != Some(kind) {
            continue;
        }
        for pair in cells[1..].chunks(2) {
            if pair.len() == 2 {
                values.insert(pair[0].clone(), pair[1].clone());
            }
        }
    }
    values
}

pub fn parse_disks(content: &str) -> Vec<DiskEntry> {
    let mut entries = Vec::new();
    for cells in parse_records(content) {
        if cells.first().map(String::as_str) != Some("DISK") || cells.len() < 6 {
            continue;
        }
        entries.push(DiskEntry {
            name: cells[1].clone(),
            filesystem: cells[2].clone(),
            kind: "fixed".to_string(),
            size_bytes: cells[3].parse().unwrap_or(0),
            available_bytes: cells[4].parse().unwrap_or(0),
            mount: cells[5].clone(),
        });
    }
    entries
}

pub fn parse_network(content: &str) -> Vec<NetworkEntry> {
    let mut entries = Vec::new();
    for cells in parse_records(content) {
        if cells.first().map(String::as_str) != Some("NETWORK") || cells.len() < 5 {
            continue;
        }
        entries.push(NetworkEntry {
            name: cells[1].clone(),
            address: cells[2].clone(),
            family: cells[3].clone(),
            mac: cells[4].clone(),
        });
    }
    entries
}

pub fn parse_processes(content: &str) -> (usize, Vec<ProcessEntry>) {
    let mut total = 0;
    let mut entries = Vec::new();
    for cells in parse_records(content) {
        match cells.first().map(String::as_str) {
            Some("PROCESS_COUNT") if cells.len() >= 2 => {
                total = cells[1].parse().unwrap_or(0);
            }
            Some("PROCESS") if cells.len() >= 3 => {
                if let Ok(pid) = cells[1].parse() {
                    entries.push(ProcessEntry {
                        pid,
                        name: cells[2].clone(),
                    });
                }
            }
            _ => {}
        }
    }
    (total, entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(kind: &str, values: &[&str]) -> String {
        let mut cells = vec![kind.to_string()];
        cells.extend(values.iter().map(|value| value.to_string()));
        cells.join(&RECORD_SEPARATOR.to_string())
    }

    #[test]
    fn key_value_records_preserve_pipes_and_skip_noise() {
        let content = format!(
            "warning from PowerShell\n\u{feff}{}\n",
            record("SYSTEM", &["os", "Windows | Pro", "version", "10"])
        );
        let values = parse_key_values(&content, "SYSTEM");
        assert_eq!(values.get("os").map(String::as_str), Some("Windows | Pro"));
        assert_eq!(values.get("version").map(String::as_str), Some("10"));
    }

    #[test]
    fn disk_network_and_process_records_are_parsed() {
        let content = format!(
            "{}\n{}\n{}\n{}\n",
            record("DISK", &["C:", "NTFS", "1000", "250", "C:"]),
            record("NETWORK", &["Ethernet", "192.168.1.2", "ipv4", "00:11:22:33:44:55"]),
            record("PROCESS_COUNT", &["2"]),
            record("PROCESS", &["42", "explorer"])
        );
        let disks = parse_disks(&content);
        assert_eq!(disks.len(), 1);
        assert_eq!(disks[0].available_bytes, 250);
        assert_eq!(parse_network(&content)[0].family, "ipv4");
        let (total, processes) = parse_processes(&content);
        assert_eq!(total, 2);
        assert_eq!(processes[0].pid, 42);
    }
}
