use std::fmt::Write as _;
use std::time::{SystemTime, UNIX_EPOCH};

/// Operating systems for which a native collector is available.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Platform {
    Linux,
    Windows,
    Unsupported,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "linux") {
            Self::Linux
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Unsupported
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Linux => "linux",
            Self::Windows => "windows",
            Self::Unsupported => std::env::consts::OS,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CheckStatus {
    Pass,
    Warn,
    Fail,
    Skip,
}

impl CheckStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Warn => "warn",
            Self::Fail => "fail",
            Self::Skip => "skip",
        }
    }

    pub fn is_problem(self) -> bool {
        matches!(self, Self::Warn | Self::Fail)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Field {
    pub key: String,
    pub value: String,
}

impl Field {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
        }
    }
}

/// A named, ordered collection of string fields.
///
/// Keeping values as strings makes the report stable across platforms and
/// avoids exposing platform-specific data types in the public JSON schema.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Section {
    pub name: String,
    pub fields: Vec<Field>,
}

impl Section {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            fields: Vec::new(),
        }
    }

    pub fn push(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.fields.push(Field::new(key, value));
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|field| field.key == key)
            .map(|field| field.value.as_str())
    }

    pub fn get_u64(&self, key: &str) -> Option<u64> {
        self.get(key)?.parse().ok()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Check {
    pub id: String,
    pub section: String,
    pub status: CheckStatus,
    pub message: String,
}

impl Check {
    pub fn new(
        id: impl Into<String>,
        section: impl Into<String>,
        status: CheckStatus,
        message: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            section: section.into(),
            status,
            message: message.into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Report {
    pub tool_version: String,
    pub collected_at_unix: u64,
    pub platform: Platform,
    pub sections: Vec<Section>,
    pub checks: Vec<Check>,
    pub errors: Vec<String>,
}

impl Report {
    pub fn new(platform: Platform) -> Self {
        let collected_at_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        Self {
            tool_version: env!("CARGO_PKG_VERSION").to_string(),
            collected_at_unix,
            platform,
            sections: Vec::new(),
            checks: Vec::new(),
            errors: Vec::new(),
        }
    }

    pub fn section(&self, name: &str) -> Option<&Section> {
        self.sections.iter().find(|section| section.name == name)
    }

    pub fn add_collection_error(&mut self, section: &str, message: String) {
        let base_id = format!("collector.{section}");
        let id = if self.checks.iter().any(|check| check.id == base_id) {
            format!("{base_id}.{}", self.errors.len() + 1)
        } else {
            base_id
        };
        self.errors.push(format!("{section}: {message}"));
        self.checks.push(Check::new(
            id,
            section,
            CheckStatus::Fail,
            message,
        ));
    }

    pub fn has_problems(&self) -> bool {
        self.checks.iter().any(|check| check.status.is_problem())
    }

    pub fn to_text(&self) -> String {
        let mut output = String::new();
        let _ = writeln!(output, "DXTool diagnostic report");
        let _ = writeln!(output, "Tool: dxdiag {}", self.tool_version);
        let _ = writeln!(
            output,
            "Collected (UTC): {}",
            format_timestamp(self.collected_at_unix)
        );
        let _ = writeln!(output, "Platform: {}", self.platform.as_str());

        for section in &self.sections {
            let _ = writeln!(output, "\n[{}]", section.name);
            if section.fields.is_empty() {
                let _ = writeln!(output, "  (no data)");
            }
            for field in &section.fields {
                let _ = writeln!(output, "  {} = {}", field.key, field.value);
            }
        }

        let _ = writeln!(output, "\n[checks]");
        if self.checks.is_empty() {
            let _ = writeln!(output, "  (no checks)");
        }
        for check in &self.checks {
            let _ = writeln!(
                output,
                "  {} {}: {}",
                check.status.as_str().to_uppercase(),
                check.id,
                check.message
            );
        }

        if !self.errors.is_empty() {
            let _ = writeln!(output, "\n[errors]");
            for error in &self.errors {
                let _ = writeln!(output, "  - {error}");
            }
        }
        output
    }

    pub fn to_json(&self) -> String {
        let mut output = String::from("{\n");
        let _ = writeln!(output, "  \"tool\": \"dxdiag\",");
        let _ = writeln!(
            output,
            "  \"version\": {},",
            json_string(&self.tool_version)
        );
        let _ = writeln!(
            output,
            "  \"collected_at\": {},",
            json_string(&format_timestamp(self.collected_at_unix))
        );
        let _ = writeln!(
            output,
            "  \"collected_at_unix\": {},",
            self.collected_at_unix
        );
        let _ = writeln!(
            output,
            "  \"platform\": {},",
            json_string(self.platform.as_str())
        );

        output.push_str("  \"sections\": [");
        if self.sections.is_empty() {
            output.push_str("],\n");
        } else {
            output.push('\n');
            for (index, section) in self.sections.iter().enumerate() {
                output.push_str("    {\n");
                let _ = writeln!(
                    output,
                    "      \"name\": {},",
                    json_string(&section.name)
                );
                output.push_str("      \"fields\": [");
                if section.fields.is_empty() {
                    output.push_str("]\n");
                } else {
                    output.push('\n');
                    for (field_index, field) in section.fields.iter().enumerate() {
                        output.push_str("        {\"key\": ");
                        output.push_str(&json_string(&field.key));
                        output.push_str(", \"value\": ");
                        output.push_str(&json_string(&field.value));
                        output.push('}');
                        if field_index + 1 != section.fields.len() {
                            output.push(',');
                        }
                        output.push('\n');
                    }
                    output.push_str("      ]\n");
                }
                output.push_str("    }");
                if index + 1 != self.sections.len() {
                    output.push(',');
                }
                output.push('\n');
            }
            output.push_str("  ],\n");
        }

        output.push_str("  \"checks\": [");
        if self.checks.is_empty() {
            output.push_str("],\n");
        } else {
            output.push('\n');
            for (index, check) in self.checks.iter().enumerate() {
                output.push_str("    {\"id\": ");
                output.push_str(&json_string(&check.id));
                output.push_str(", \"section\": ");
                output.push_str(&json_string(&check.section));
                output.push_str(", \"status\": ");
                output.push_str(&json_string(check.status.as_str()));
                output.push_str(", \"message\": ");
                output.push_str(&json_string(&check.message));
                output.push('}');
                if index + 1 != self.checks.len() {
                    output.push(',');
                }
                output.push('\n');
            }
            output.push_str("  ],\n");
        }

        output.push_str("  \"errors\": [");
        if self.errors.is_empty() {
            output.push_str("]\n");
        } else {
            output.push('\n');
            for (index, error) in self.errors.iter().enumerate() {
                output.push_str("    ");
                output.push_str(&json_string(error));
                if index + 1 != self.errors.len() {
                    output.push(',');
                }
                output.push('\n');
            }
            output.push_str("  ]\n");
        }
        output.push_str("}\n");
        output
    }
}

/// Escape a string for inclusion in a JSON document.
pub fn json_string(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len() + 2);
    escaped.push('"');
    for character in value.chars() {
        match character {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            '\u{08}' => escaped.push_str("\\b"),
            '\u{0c}' => escaped.push_str("\\f"),
            character if character <= '\u{1f}' => {
                let _ = write!(escaped, "\\u{:04x}", character as u32);
            }
            character => escaped.push(character),
        }
    }
    escaped.push('"');
    escaped
}

/// Format a Unix timestamp without requiring a date/time dependency.
pub fn format_timestamp(unix_seconds: u64) -> String {
    let days = (unix_seconds / 86_400) as i64;
    let seconds_of_day = unix_seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    let hour = seconds_of_day / 3_600;
    let minute = (seconds_of_day % 3_600) / 60;
    let second = seconds_of_day % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

// Howard Hinnant's civil-from-days algorithm, with day zero at 1970-01-01.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    (year, month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_handles_epoch_and_leap_day() {
        assert_eq!(format_timestamp(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_timestamp(1_582_934_400), "2020-02-29T00:00:00Z");
    }

    #[test]
    fn json_escapes_control_characters_and_quotes() {
        assert_eq!(json_string("a\"b\\c\n\u{1}"), "\"a\\\"b\\\\c\\n\\u0001\"");
    }

    #[test]
    fn json_report_is_well_formed_for_empty_report() {
        let report = Report::new(Platform::Linux);
        let json = report.to_json();
        assert!(json.contains("\"sections\": []"));
        assert!(json.contains("\"checks\": []"));
        assert!(json.ends_with("}\n"));
    }
}
