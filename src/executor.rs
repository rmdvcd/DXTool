use crate::analyzer;
use crate::cli::Selection;
use crate::collector;
use crate::jobs::{Risk, MODULES};
use crate::model::json_string;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const MAX_BENCHMARK_BYTES: u64 = 16 * 1024 * 1024;
const BENCHMARK_BUFFER_SIZE: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExecutionMode {
    Executed,
    DryRun,
}

impl ExecutionMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Executed => "executed",
            Self::DryRun => "dry_run",
        }
    }
}

/// Result of a real module execution or an explicit dry-run. This type is
/// separate from `JobPlan`: a plan describes an action, while this value
/// contains the mode and result of the requested operation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExecutionOutcome {
    pub module: String,
    pub operation: String,
    pub target: String,
    pub risk: Risk,
    pub mode: ExecutionMode,
    pub output: String,
}

impl ExecutionOutcome {
    pub fn to_json(&self) -> String {
        let mut json = String::from("{");
        json.push_str("\"module\":");
        json.push_str(&json_string(&self.module));
        json.push_str(",\"operation\":");
        json.push_str(&json_string(&self.operation));
        json.push_str(",\"target\":");
        json.push_str(&json_string(&self.target));
        json.push_str(",\"risk\":");
        json.push_str(&json_string(self.risk.as_str()));
        json.push_str(",\"execution\":");
        json.push_str(&json_string(self.mode.as_str()));
        json.push_str(",\"output\":");
        json.push_str(&json_string(&self.output));
        json.push('}');
        json
    }
}

/// Execute a read-only module with the default options. Controlled modules
/// require the explicit options API and a validated adapter.
pub fn execute_module(module: &str, operation: &str, target: &str) -> Result<ExecutionOutcome, String> {
    execute_module_with_options(module, operation, target, false, false)
}

/// Execute a module with explicit confirmation and dry-run controls.
///
/// Only read-only adapters and the bounded file-read benchmark are enabled.
/// Controlled and destructive adapters must implement their own confirmation,
/// simulation, device identification and rollback checks before being registered
/// here; they must never be simulated as successful execution.
pub fn execute_module_with_options(
    module: &str,
    operation: &str,
    target: &str,
    confirmed: bool,
    dry_run: bool,
) -> Result<ExecutionOutcome, String> {
    let info = MODULES
        .iter()
        .find(|module_info| module_info.id == module)
        .ok_or_else(|| format!("unknown module '{module}'"))?;
    let operation = operation.trim();
    let target = target.trim();
    if operation.is_empty() {
        return Err("operation cannot be empty".to_string());
    }
    if target.is_empty() {
        return Err("target cannot be empty".to_string());
    }
    if !matches!(
        info.id,
        "hardware" | "processes" | "disk_health" | "storage_analysis" | "benchmark"
    ) {
        return Err(format!(
            "module '{}' has no validated execution adapter; execution is blocked",
            info.id
        ));
    }
    let allowed_operations: &[&str] = match info.id {
        "hardware" | "disk_health" => &["inventory", "scan"],
        "processes" => &["list", "scan"],
        "storage_analysis" => &["analyze", "scan"],
        "benchmark" => &["read"],
        _ => unreachable!("supported module check above"),
    };
    ensure_operation(operation, allowed_operations, info.id)?;
    if info.risk != Risk::ReadOnly && !dry_run && !confirmed {
        return Err(format!(
            "confirmation required for controlled module '{}'; rerun with --confirm",
            info.id
        ));
    }

    let mode = if dry_run { ExecutionMode::DryRun } else { ExecutionMode::Executed };
    if dry_run {
        return Ok(ExecutionOutcome {
            module: info.id.to_string(),
            operation: operation.to_string(),
            target: target.to_string(),
            risk: info.risk,
            mode,
            output: format!(
                "Dry run for module '{}' operation '{}' on '{}'; no changes or module commands were executed.",
                info.id, operation, target
            ),
        });
    }

    let output = match info.id {
        "hardware" => {
            let mut selection = Selection::none();
            selection.hardware = true;
            collector::collect(&selection).to_text()
        }
        "processes" => {
            let mut selection = Selection::none();
            selection.processes = true;
            collector::collect(&selection).to_text()
        }
        "disk_health" => {
            let mut selection = Selection::none();
            selection.storage = true;
            let report = collector::collect(&selection);
            format!(
                "warning: SMART collection is not implemented; showing logical disk inventory only.\n{}",
                report.to_text()
            )
        }
        "storage_analysis" => {
            let report = analyzer::analyze(Path::new(target), 5_000, 32)
                .map_err(|error| format!("storage analysis failed: {error}"))?;
            report.to_json()
        }
        "benchmark" => run_read_benchmark(target)?,
        _ => unreachable!("supported module check above"),
    };

    Ok(ExecutionOutcome {
        module: info.id.to_string(),
        operation: operation.to_string(),
        target: target.to_string(),
        risk: info.risk,
        mode,
        output,
    })
}

fn ensure_operation(operation: &str, allowed: &[&str], module: &str) -> Result<(), String> {
    if allowed.contains(&operation) {
        Ok(())
    } else {
        Err(format!(
            "unsupported operation '{operation}' for module '{module}'; expected one of: {}",
            allowed.join(", ")
        ))
    }
}

/// Run a bounded read-only benchmark on a regular file. Block devices, symbolic
/// links, directories and write operations are deliberately rejected.
fn run_read_benchmark(target: &str) -> Result<String, String> {
    let metadata = fs::symlink_metadata(target)
        .map_err(|error| format!("cannot inspect benchmark target '{target}': {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("benchmark target must be a regular file, not a link or directory".to_string());
    }
    let mut file = File::open(target)
        .map_err(|error| format!("cannot open benchmark target '{target}': {error}"))?;
    let mut buffer = [0_u8; BENCHMARK_BUFFER_SIZE];
    let mut total = 0_u64;
    let started = Instant::now();
    while total < MAX_BENCHMARK_BYTES {
        let wanted = ((MAX_BENCHMARK_BYTES - total) as usize).min(buffer.len());
        let count = file
            .read(&mut buffer[..wanted])
            .map_err(|error| format!("benchmark read failed: {error}"))?;
        if count == 0 {
            break;
        }
        total += count as u64;
    }
    let elapsed = started.elapsed().as_secs_f64();
    let rate = if elapsed > 0.0 {
        total as f64 / elapsed
    } else {
        0.0
    };
    Ok(format!(
        "bytes_read={total}\nelapsed_seconds={elapsed:.6}\nbytes_per_second={rate:.2}\nsource={target}"
    ))
}

/// Append one JSON audit record per line. The caller chooses the audit path;
/// target paths can be sensitive and must be protected like other local logs.
pub fn append_audit(
    path: &Path,
    module: &str,
    operation: &str,
    target: &str,
    result: &Result<ExecutionOutcome, String>,
) -> Result<(), String> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let (status, payload) = match result {
        Ok(outcome) => (outcome.mode.as_str(), outcome.to_json()),
        Err(error) => ("error", json_string(error)),
    };
    let record = format!(
        "{{\"timestamp_unix\":{timestamp},\"module\":{},\"operation\":{},\"target\":{},\"status\":{},\"result\":{payload}}}",
        json_string(module),
        json_string(operation),
        json_string(target),
        json_string(status)
    );
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| format!("cannot open audit log '{}': {error}", path.display()))?;
    file.write_all(record.as_bytes())
        .and_then(|_| file.write_all(b"\n"))
        .map_err(|error| format!("cannot write audit log '{}': {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temporary_directory() -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("dxdiag-executor-{}-{nanos}-{id}", std::process::id()))
    }

    #[test]
    fn executes_storage_analysis_for_real() {
        let root = temporary_directory();
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("sample.txt"), b"sample").unwrap();
        let outcome = execute_module("storage_analysis", "analyze", root.to_str().unwrap()).unwrap();
        assert_eq!(outcome.module, "storage_analysis");
        assert_eq!(outcome.mode, ExecutionMode::Executed);
        assert!(outcome.output.contains("sample.txt"));
        assert!(outcome.to_json().contains("\"execution\":\"executed\""));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn dry_run_does_not_execute_module_commands() {
        let outcome = execute_module_with_options("storage_analysis", "analyze", ".", false, true)
            .unwrap();
        assert_eq!(outcome.mode, ExecutionMode::DryRun);
        assert!(outcome.output.contains("no changes or module commands were executed"));
        assert!(outcome.to_json().contains("\"execution\":\"dry_run\""));
    }

    #[test]
    fn controlled_benchmark_requires_confirmation_and_limits_reads() {
        let root = temporary_directory();
        fs::create_dir_all(&root).unwrap();
        let file = root.join("sample.bin");
        fs::write(&file, b"sample").unwrap();
        let target = file.to_str().unwrap();
        assert!(execute_module_with_options("benchmark", "read", target, false, false).is_err());
        let dry = execute_module_with_options("benchmark", "read", target, false, true).unwrap();
        assert_eq!(dry.mode, ExecutionMode::DryRun);
        let outcome = execute_module_with_options("benchmark", "read", target, true, false).unwrap();
        assert!(outcome.output.contains("bytes_read=6"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn audit_appends_json_lines_for_success_and_error() {
        let root = temporary_directory();
        fs::create_dir_all(&root).unwrap();
        let audit = root.join("audit.jsonl");
        let outcome = execute_module("storage_analysis", "analyze", ".").unwrap();
        append_audit(&audit, "storage_analysis", "analyze", ".", &Ok(outcome)).unwrap();
        append_audit(
            &audit,
            "partitions",
            "resize",
            "/dev/test",
            &Err("blocked".to_string()),
        )
        .unwrap();
        let content = fs::read_to_string(&audit).unwrap();
        assert_eq!(content.lines().count(), 2);
        assert!(content.contains("\"module\":\"storage_analysis\""));
        assert!(content.contains("\"status\":\"error\""));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_modules_without_validated_adapters() {
        let partitions = execute_module("partitions", "resize", "/dev/test").unwrap_err();
        assert!(partitions.contains("no validated execution adapter"));
        let automation = execute_module("automation", "run", "script.ps1").unwrap_err();
        assert!(automation.contains("execution is blocked"));
    }

    #[test]
    fn rejects_unknown_operations_and_modules() {
        assert!(execute_module("storage_analysis", "delete", ".").is_err());
        assert!(execute_module_with_options("storage_analysis", "delete", ".", false, true).is_err());
        assert!(execute_module("unknown", "scan", ".").is_err());
        assert!(execute_module("hardware", "", ".").is_err());
    }
}
