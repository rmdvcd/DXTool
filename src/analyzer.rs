use crate::model::json_string;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UsageNode {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub file_count: u64,
    pub children: Vec<UsageNode>,
}

impl UsageNode {
    fn new(path: &Path) -> Self {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        Self {
            name,
            path: path.to_string_lossy().into_owned(),
            size_bytes: 0,
            file_count: 0,
            children: Vec::new(),
        }
    }

    pub fn to_json(&self) -> String {
        let mut json = String::from("{");
        json.push_str("\"name\":");
        json.push_str(&json_string(&self.name));
        json.push_str(",\"path\":");
        json.push_str(&json_string(&self.path));
        json.push_str(",\"size_bytes\":");
        json.push_str(&self.size_bytes.to_string());
        json.push_str(",\"file_count\":");
        json.push_str(&self.file_count.to_string());
        json.push_str(",\"children\":[");
        for (index, child) in self.children.iter().enumerate() {
            if index > 0 {
                json.push(',');
            }
            json.push_str(&child.to_json());
        }
        json.push_str("]}");
        json
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UsageReport {
    pub root: UsageNode,
    pub truncated: bool,
    pub errors: Vec<String>,
}

impl UsageReport {
    pub fn to_json(&self) -> String {
        let mut json = String::from("{\"root\":");
        json.push_str(&self.root.to_json());
        json.push_str(",\"truncated\":");
        json.push_str(if self.truncated { "true" } else { "false" });
        json.push_str(",\"errors\":[");
        for (index, error) in self.errors.iter().enumerate() {
            if index > 0 {
                json.push(',');
            }
            json.push_str(&json_string(error));
        }
        json.push_str("]}");
        json
    }
}

struct Budget {
    remaining: usize,
    truncated: bool,
    errors: Vec<String>,
}

/// Analyze a directory without following symbolic links or modifying files.
/// The budget limits both the number of visited entries and the output size.
pub fn analyze(root: &Path, max_entries: usize, max_depth: usize) -> Result<UsageReport, String> {
    if max_entries == 0 {
        return Err("max_entries must be greater than zero".to_string());
    }
    if max_depth == 0 {
        return Err("max_depth must be greater than zero".to_string());
    }
    let mut budget = Budget {
        remaining: max_entries,
        truncated: false,
        errors: Vec::new(),
    };
    let root_node = visit(root, 0, max_depth, &mut budget)?;
    Ok(UsageReport {
        root: root_node,
        truncated: budget.truncated,
        errors: budget.errors,
    })
}

fn visit(path: &Path, depth: usize, max_depth: usize, budget: &mut Budget) -> Result<UsageNode, String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("cannot inspect {}: {error}", path.display()))?;
    let mut node = UsageNode::new(path);

    if metadata.is_dir() && !metadata.file_type().is_symlink() {
        if depth >= max_depth {
            budget.truncated = true;
            return Ok(node);
        }
        let entries = match fs::read_dir(path) {
            Ok(entries) => entries,
            Err(error) => {
                budget
                    .errors
                    .push(format!("cannot read {}: {error}", path.display()));
                return Ok(node);
            }
        };
        for entry in entries {
            if budget.remaining == 0 {
                budget.truncated = true;
                break;
            }
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    budget
                        .errors
                        .push(format!("cannot read an entry in {}: {error}", path.display()));
                    continue;
                }
            };
            budget.remaining -= 1;
            match visit(&entry.path(), depth + 1, max_depth, budget) {
                Ok(child) => {
                    node.size_bytes = node.size_bytes.saturating_add(child.size_bytes);
                    node.file_count = node.file_count.saturating_add(child.file_count);
                    node.children.push(child);
                }
                Err(error) => budget.errors.push(error),
            }
        }
    } else {
        // Symbolic links are counted as directory entries but are not followed.
        node.size_bytes = metadata.len();
        node.file_count = 1;
    }

    node.children.sort_by(|left, right| {
        right
            .size_bytes
            .cmp(&left.size_bytes)
            .then_with(|| left.name.cmp(&right.name))
    });
    Ok(node)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temporary_directory() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("dxdiag-analyzer-{}-{nanos}-{id}", std::process::id()))
    }

    #[test]
    fn analyzes_sizes_and_sorts_children() {
        let root = temporary_directory();
        fs::create_dir_all(root.join("documents")).unwrap();
        fs::write(root.join("large.bin"), vec![7_u8; 100]).unwrap();
        fs::write(root.join("documents/note.txt"), vec![3_u8; 20]).unwrap();
        let report = analyze(&root, 100, 8).unwrap();
        assert_eq!(report.root.size_bytes, 120);
        assert_eq!(report.root.file_count, 2);
        assert_eq!(report.root.children[0].name, "large.bin");
        assert!(!report.truncated);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn budget_marks_truncated_results() {
        let root = temporary_directory();
        fs::create_dir_all(&root).unwrap();
        for index in 0..5 {
            fs::write(root.join(format!("file{index}")), [index as u8]).unwrap();
        }
        let report = analyze(&root, 2, 8).unwrap();
        assert!(report.truncated);
        assert_eq!(report.root.children.len(), 2);
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn does_not_follow_symbolic_links() {
        let base = temporary_directory();
        let root = base.join("root");
        let outside = base.join("outside");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.txt"), b"not part of the root").unwrap();
        std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
        let report = analyze(&root, 100, 8).unwrap();
        assert_eq!(report.root.file_count, 1);
        assert!(!report.root.to_json().contains("secret.txt"));
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn rejects_invalid_limits() {
        assert!(analyze(Path::new("."), 0, 8).is_err());
        assert!(analyze(Path::new("."), 10, 0).is_err());
    }
}
