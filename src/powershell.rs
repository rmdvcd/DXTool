/// Build the argument vector without interpolating the script into a shell
/// command line. `Command::args` preserves spaces, quotes and newlines in the
/// script as one argument.
pub fn command_args(script: &str) -> [&str; 4] {
    ["-NoProfile", "-NonInteractive", "-Command", script]
}

/// Return the executable candidates in their intended fallback order. Windows
/// PowerShell is tried first on Windows; PowerShell 7 is preferred elsewhere.
pub fn candidate_programs(windows: bool) -> &'static [&'static str] {
    if windows {
        &["powershell.exe", "pwsh"]
    } else {
        &["pwsh", "powershell"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_args_preserve_the_complete_script() {
        let script = "Write-Output 'a b'\n$value = \"x y\"";
        assert_eq!(
            command_args(script),
            ["-NoProfile", "-NonInteractive", "-Command", script]
        );
    }

    #[test]
    fn candidates_cover_windows_and_non_windows_fallbacks() {
        assert_eq!(candidate_programs(true), &["powershell.exe", "pwsh"]);
        assert_eq!(candidate_programs(false), &["pwsh", "powershell"]);
    }
}
