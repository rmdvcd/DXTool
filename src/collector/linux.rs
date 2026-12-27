use super::{
    clean_text, command_output, read_text, network_section, processes_section, storage_section,
    Collected, DiskEntry, NetworkEntry, ProcessEntry,
};
use std::collections::BTreeMap;
use std::env;
use std::fs;

fn command_value(program: &str, args: &[&str]) -> Result<String, String> {
    command_output(program, args).map(|output| clean_text(&output))
}

pub fn system() -> Collected {
    let mut collected = Collected::new("system");
    let mut os_release = BTreeMap::new();
    match read_text("/etc/os-release") {
        Ok(content) => os_release = parse_os_release(&content),
        Err(error) => collected.push_error(error),
    }

    let os_name = os_release.get("NAME").cloned().unwrap_or_default();
    let pretty_name = os_release.get("PRETTY_NAME").cloned().unwrap_or_default();
    let version = os_release
        .get("VERSION_ID")
        .or_else(|| os_release.get("VERSION"))
        .cloned()
        .unwrap_or_default();
    let fallback_os = command_value("uname", &["-s"]).unwrap_or_else(|error| {
        collected.push_error(error);
        String::new()
    });
    let os = if !pretty_name.is_empty() {
        pretty_name
    } else if !os_name.is_empty() {
        os_name.clone()
    } else {
        fallback_os
    };

    let kernel = command_value("uname", &["-r"]).unwrap_or_else(|error| {
        collected.push_error(error);
        String::new()
    });
    let architecture = command_value("uname", &["-m"]).unwrap_or_else(|error| {
        collected.push_error(error);
        String::new()
    });
    let hostname = read_text("/proc/sys/kernel/hostname")
        .map(|value| clean_text(&value))
        .or_else(|_| env::var("HOSTNAME").map(|value| clean_text(&value)))
        .unwrap_or_else(|_| {
            collected.push_error("hostname is unavailable".to_string());
            String::new()
        });
    let user = env::var("USER")
        .or_else(|_| env::var("LOGNAME"))
        .unwrap_or_else(|_| {
            command_value("id", &["-un"]).unwrap_or_default()
        });
    let uptime = read_text("/proc/uptime")
        .ok()
        .and_then(|content| {
            content
                .split_whitespace()
                .next()?
                .parse::<f64>()
                .ok()
                .map(|seconds| seconds.round().max(0.0) as u64)
        })
        .unwrap_or_else(|| {
            collected.push_error("cannot read system uptime from /proc/uptime".to_string());
            0
        });
    let cpu_count = std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(0);

    collected.section.push("platform", "linux");
    collected.section.push("os", if os.is_empty() { "unknown" } else { &os });
    collected.section.push("os_name", if os_name.is_empty() { "unknown" } else { &os_name });
    collected.section.push("version", if version.is_empty() { "unknown" } else { &version });
    collected.section.push("kernel", if kernel.is_empty() { "unknown" } else { &kernel });
    collected.section.push(
        "architecture",
        if architecture.is_empty() { "unknown" } else { &architecture },
    );
    collected.section.push("hostname", &hostname);
    collected.section.push("user", clean_text(&user));
    collected.section.push("uptime_seconds", uptime.to_string());
    collected.section.push("cpu_count", cpu_count.to_string());
    collected
}

pub fn hardware() -> Collected {
    let mut collected = Collected::new("hardware");
    let (total, available, free) = match read_text("/proc/meminfo") {
        Ok(content) => {
            let values = parse_meminfo(&content);
            let total = values.get("MemTotal").copied().unwrap_or(0);
            let available = values
                .get("MemAvailable")
                .or_else(|| values.get("MemFree"))
                .copied()
                .unwrap_or(0);
            let free = values.get("MemFree").copied().unwrap_or(0);
            (total, available, free)
        }
        Err(error) => {
            collected.push_error(error);
            (0, 0, 0)
        }
    };
    let cpu_model = read_text("/proc/cpuinfo")
        .ok()
        .and_then(|content| parse_cpu_model(&content))
        .unwrap_or_else(|| {
            collected.push_error("CPU model is unavailable in /proc/cpuinfo".to_string());
            "unknown".to_string()
        });

    collected.section.push("cpu_model", cpu_model);
    collected.section.push("memory_total_bytes", total.to_string());
    collected.section.push("memory_available_bytes", available.to_string());
    collected.section.push("memory_free_bytes", free.to_string());
    collected
}

pub fn storage() -> Collected {
    let mut collected = Collected::new("storage");
    // GNU df can provide the filesystem type. BusyBox and other POSIX df
    // implementations use the second invocation instead.
    let entries = match command_output("df", &["-T", "-P", "-k"]) {
        Ok(output) => parse_df(&output, true),
        Err(type_error) => match command_output("df", &["-P", "-k"]) {
            Ok(output) => parse_df(&output, false),
            Err(posix_error) => {
                collected.push_error(format!("{type_error}; {posix_error}"));
                Vec::new()
            }
        },
    };
    collected.section = storage_section(entries);
    collected
}

pub fn network() -> Collected {
    let mut collected = Collected::new("network");
    let addresses = command_output("ip", &["-o", "addr", "show"]);
    let mut entries = match addresses {
        Ok(output) => parse_ip_addresses(&output),
        Err(ip_error) => {
            // hostname -I is a useful minimal fallback for IPv4/IPv6 addresses,
            // although it cannot provide interface names or MAC addresses.
            match command_output("hostname", &["-I"]) {
                Ok(output) => parse_hostname_addresses(&output),
                Err(hostname_error) => {
                    collected.push_error(format!("{ip_error}; {hostname_error}"));
                    Vec::new()
                }
            }
        }
    };
    // Add link-layer addresses when ip is available. Failure of this optional
    // query must not discard the IP addresses already collected.
    if let Ok(links) = command_output("ip", &["-o", "link", "show"]) {
        let macs = parse_link_macs(&links);
        for entry in &mut entries {
            if let Some(mac) = macs.get(&entry.name) {
                entry.mac = mac.clone();
            }
        }
    }
    collected.section = network_section(entries);
    collected
}

pub fn processes() -> Collected {
    let mut collected = Collected::new("processes");
    let mut entries = Vec::new();
    let directory = match fs::read_dir("/proc") {
        Ok(directory) => directory,
        Err(error) => {
            collected.push_error(format!("cannot read /proc: {error}"));
            return collected;
        }
    };
    for item in directory {
        let item = match item {
            Ok(item) => item,
            Err(_) => continue,
        };
        let name = item.file_name();
        let name = name.to_string_lossy();
        let pid = match name.parse::<u32>() {
            Ok(pid) => pid,
            Err(_) => continue,
        };
        let process_name = fs::read_to_string(item.path().join("comm"))
            .map(|value| clean_text(&value))
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "unknown".to_string());
        entries.push(ProcessEntry { pid, name: process_name });
    }
    entries.sort_by_key(|entry| entry.pid);
    let total = entries.len();
    collected.section = processes_section(total, entries);
    collected
}

pub fn parse_os_release(content: &str) -> BTreeMap<String, String> {
    let mut values = BTreeMap::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let value = value.trim();
            let value = if value.len() >= 2
                && ((value.starts_with('"') && value.ends_with('"'))
                    || (value.starts_with('\'') && value.ends_with('\'')))
            {
                &value[1..value.len() - 1]
            } else {
                value
            };
            values.insert(key.trim().to_string(), value.replace("\\\"", "\""));
        }
    }
    values
}

pub fn parse_meminfo(content: &str) -> BTreeMap<String, u64> {
    let mut values = BTreeMap::new();
    for line in content.lines() {
        let mut parts = line.split_whitespace();
        let key = match parts.next() {
            Some(key) => key.trim_end_matches(':'),
            None => continue,
        };
        let amount = match parts.next().and_then(|value| value.parse::<u64>().ok()) {
            Some(amount) => amount,
            None => continue,
        };
        let multiplier = match parts.next() {
            Some("kB") => 1_024,
            Some("MB") => 1_024 * 1_024,
            Some("GB") => 1_024 * 1_024 * 1_024,
            _ => 1,
        };
        values.insert(key.to_string(), amount.saturating_mul(multiplier));
    }
    values
}

pub fn parse_cpu_model(content: &str) -> Option<String> {
    let mut fallback = None;
    for line in content.lines() {
        let (key, value) = match line.split_once(':') {
            Some(parts) => parts,
            None => continue,
        };
        let value = clean_text(value);
        if value.is_empty() {
            continue;
        }
        match key.trim() {
            "model name" => return Some(value),
            "Hardware" | "Processor" if fallback.is_none() => fallback = Some(value),
            _ => {}
        }
    }
    fallback
}

/// Parse df output. With `has_type`, columns are filesystem, type, blocks,
/// used, available, capacity, mount; otherwise type is omitted.
pub fn parse_df(content: &str, has_type: bool) -> Vec<DiskEntry> {
    let mut entries = Vec::new();
    for (line_index, line) in content.lines().enumerate() {
        if line_index == 0 || line.trim().is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let source = match parts.next() {
            Some(source) => source,
            None => continue,
        };
        let (filesystem, blocks, _used, available) = if has_type {
            let filesystem = parts.next().unwrap_or("unknown").to_string();
            let blocks = parts.next().and_then(|value| value.parse::<u64>().ok());
            let used = parts.next();
            let available = parts.next().and_then(|value| value.parse::<u64>().ok());
            (filesystem, blocks, used, available)
        } else {
            let blocks = parts.next().and_then(|value| value.parse::<u64>().ok());
            let used = parts.next();
            let available = parts.next().and_then(|value| value.parse::<u64>().ok());
            ("unknown".to_string(), blocks, used, available)
        };
        let (blocks, available) = match (blocks, available) {
            (Some(blocks), Some(available)) => (blocks, available),
            _ => continue,
        };
        // Skip capacity and retain the rest as the mount point. Joining also
        // handles mount paths containing spaces in common df implementations.
        let _capacity = parts.next();
        let mount = parts.collect::<Vec<_>>().join(" ");
        let kind = classify_disk(source, &filesystem, &mount);
        entries.push(DiskEntry {
            name: source.to_string(),
            filesystem,
            kind,
            size_bytes: blocks.saturating_mul(1_024),
            available_bytes: available.saturating_mul(1_024),
            mount,
        });
    }
    entries
}

fn classify_disk(source: &str, filesystem: &str, mount: &str) -> String {
    let filesystem = filesystem.to_ascii_lowercase();
    let source = source.to_ascii_lowercase();
    let pseudo_filesystems = [
        "autofs",
        "bpf",
        "binfmt_misc",
        "cgroup",
        "cgroup2",
        "configfs",
        "debugfs",
        "devtmpfs",
        "fusectl",
        "hugetlbfs",
        "mqueue",
        "proc",
        "pstore",
        "ramfs",
        "securityfs",
        "sysfs",
        "tracefs",
        "tmpfs",
    ];
    let network_filesystems = ["cifs", "nfs", "nfs4", "smb3", "sshfs"];
    if pseudo_filesystems.contains(&filesystem.as_str())
        || pseudo_filesystems.contains(&source.as_str())
        || mount.starts_with("/proc")
        || mount.starts_with("/sys")
    {
        "pseudo".to_string()
    } else if network_filesystems.contains(&filesystem.as_str())
        || source.starts_with("//")
        || source.contains(":/")
    {
        "network".to_string()
    } else {
        "fixed".to_string()
    }
}

pub fn parse_ip_addresses(content: &str) -> Vec<NetworkEntry> {
    let mut entries = Vec::new();
    for line in content.lines() {
        let cells: Vec<&str> = line.split_whitespace().collect();
        if cells.len() < 4 {
            continue;
        }
        let family_index = cells
            .iter()
            .position(|cell| *cell == "inet" || *cell == "inet6");
        let family_index = match family_index {
            Some(index) => index,
            None => continue,
        };
        let address = match cells.get(family_index + 1) {
            Some(address) => *address,
            None => continue,
        };
        entries.push(NetworkEntry {
            name: normalize_interface_name(cells.get(1).copied().unwrap_or("unknown")),
            address: address.to_string(),
            family: if cells[family_index] == "inet6" {
                "ipv6".to_string()
            } else {
                "ipv4".to_string()
            },
            mac: String::new(),
        });
    }
    entries
}

pub fn parse_link_macs(content: &str) -> BTreeMap<String, String> {
    let mut macs = BTreeMap::new();
    for line in content.lines() {
        let cells: Vec<&str> = line.split_whitespace().collect();
        if cells.len() < 4 {
            continue;
        }
        if let Some(index) = cells.iter().position(|cell| *cell == "link/ether") {
            if let (Some(name), Some(mac)) = (cells.get(1), cells.get(index + 1)) {
                macs.insert(normalize_interface_name(name), mac.to_string());
            }
        }
    }
    macs
}

fn normalize_interface_name(value: &str) -> String {
    value
        .trim_end_matches(':')
        .split('@')
        .next()
        .unwrap_or("unknown")
        .to_string()
}

pub fn parse_hostname_addresses(content: &str) -> Vec<NetworkEntry> {
    content
        .split_whitespace()
        .filter(|address| !address.is_empty())
        .map(|address| NetworkEntry {
            name: "unknown".to_string(),
            address: address.to_string(),
            family: if address.contains(':') {
                "ipv6".to_string()
            } else {
                "ipv4".to_string()
            },
            mac: String::new(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_release_and_meminfo_are_parsed() {
        let release = parse_os_release("NAME=\"Example OS\"\nPRETTY_NAME=\"Example OS 1\"\nVERSION_ID=\"1\"\n");
        assert_eq!(release.get("PRETTY_NAME").map(String::as_str), Some("Example OS 1"));
        let memory = parse_meminfo("MemTotal:        1024 kB\nMemAvailable:    512 kB\nMemFree:         256 kB\n");
        assert_eq!(memory.get("MemTotal"), Some(&1_048_576));
        assert_eq!(memory.get("MemAvailable"), Some(&524_288));
    }

    #[test]
    fn df_parser_handles_typed_and_posix_output() {
        let typed = parse_df(
            "Filesystem Type 1024-blocks Used Available Capacity Mounted on\n/dev/sda1 ext4 1000 100 900 10% /\n",
            true,
        );
        assert_eq!(typed.len(), 1);
        assert_eq!(typed[0].filesystem, "ext4");
        assert_eq!(typed[0].size_bytes, 1_024_000);
        assert_eq!(typed[0].mount, "/");

        let posix = parse_df(
            "Filesystem 1024-blocks Used Available Capacity Mounted on\n/tmpfs 2000 100 1900 5% /tmp\n",
            false,
        );
        assert_eq!(posix[0].available_bytes, 1_945_600);
    }

    #[test]
    fn ip_parser_extracts_addresses_and_macs() {
        let addresses = parse_ip_addresses(
            "1: lo    inet 127.0.0.1/8 scope host lo\\\n2: eth0    inet 192.168.1.2/24 scope global eth0\\\n2: eth0    inet6 fe80::1/64 scope link\n",
        );
        assert_eq!(addresses.len(), 3);
        assert_eq!(addresses[1].name, "eth0");
        assert_eq!(addresses[2].family, "ipv6");
        let macs = parse_link_macs("2: eth0: <BROADCAST> mtu 1500\\ link/ether 00:11:22:33:44:55 brd ff:ff:ff:ff:ff:ff\n");
        assert_eq!(macs.get("eth0").map(String::as_str), Some("00:11:22:33:44:55"));
    }
}
