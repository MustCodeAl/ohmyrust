pub mod args;
mod args_commands;
mod dispatch;
#[cfg(test)]
mod usage_tests;

pub use self::args::{OhMyRustCli, OhMyRustCommand, ShellArg};
pub use self::dispatch::{dispatch, dispatch_subcommand};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputMode {
    Human,
    Json,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyMode {
    DryRun,
    Apply,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StrictMode {
    #[default]
    Normal,
    Strict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverwriteMode {
    Preserve,
    Force,
}

/// CLI argument cursor supporting `--flag val` and `--flag=val`.
#[derive(Debug)]
pub struct ArgCursor<'a> {
    args: &'a [String],
    idx: usize,
}

impl<'a> ArgCursor<'a> {
    pub fn new(args: &'a [String]) -> Self {
        Self { args, idx: 0 }
    }

    pub fn next_arg(&mut self) -> Option<&'a str> {
        let arg = self.args.get(self.idx)?;
        self.idx += 1;
        Some(arg.as_str())
    }

    /// Parses `--flag value` or `--flag=value`, returning `Some(value)` if matched.
    pub fn match_value(&mut self, arg: &'a str, flag: &str) -> Option<&'a str> {
        if arg == flag {
            let val = self.args.get(self.idx)?;
            self.idx += 1;
            return Some(val.as_str());
        }
        arg.strip_prefix(flag)?.strip_prefix('=')
    }

    /// Consumes the next argument only if it does not look like a flag (`-...`).
    pub fn take_optional_positional(&mut self) -> Option<&'a str> {
        let next = self.args.get(self.idx)?;
        if next.starts_with('-') {
            return None;
        }
        self.idx += 1;
        Some(next.as_str())
    }
}

pub(crate) fn emit_case_output(
    mode: OutputMode,
    result: Result<(crate::json::JsonValue, String, i32), String>,
) -> i32 {
    use crate::fs_util::{sanitize_terminal_text, write_stdout_line};
    use crate::json::JsonValue;

    match result {
        Ok((value, text, code)) => {
            match mode {
                OutputMode::Json => {
                    write_stdout_line(&value.to_pretty_string());
                }
                OutputMode::Human => {
                    write_stdout_line(&sanitize_terminal_text(&text));
                }
            }
            code
        }
        Err(error) => {
            match mode {
                OutputMode::Json => {
                    write_stdout_line(
                        &JsonValue::from_pairs(vec![
                            ("status", JsonValue::String("error".to_owned())),
                            ("exit_code", JsonValue::Integer(2)),
                            ("error", JsonValue::String(error)),
                        ])
                        .to_pretty_string(),
                    );
                }
                OutputMode::Human => {
                    eprintln!("Error: {}", sanitize_terminal_text(&error));
                }
            }
            2
        }
    }
}

/// Prints a CLI usage error in the requested output mode and returns exit code 2.
pub(crate) fn cli_error(mode: OutputMode, msg: &str) -> i32 {
    use crate::fs_util::sanitize_terminal_text;
    use crate::json::JsonValue;

    let msg = sanitize_terminal_text(msg);
    match mode {
        OutputMode::Json => {
            let err = JsonValue::from_pairs(vec![
                ("status", JsonValue::String("error".to_owned())),
                ("exit_code", JsonValue::Integer(2)),
                ("error", JsonValue::String(msg)),
            ]);
            println!("{}", err.to_pretty_string());
        }
        OutputMode::Human => eprintln!("Error: {msg}"),
    }
    2
}

pub fn push_csv(target: &mut Vec<String>, csv: &str) {
    for part in csv.split(',') {
        let trimmed = part.trim();
        if !trimmed.is_empty() {
            target.push(trimmed.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ArgCursor, OutputMode, emit_case_output, push_csv};
    use crate::json::JsonValue;

    #[test]
    fn emit_case_output_preserves_handler_status_and_maps_errors() {
        for mode in [OutputMode::Human, OutputMode::Json] {
            let success =
                emit_case_output(mode, Ok((JsonValue::Null, "example result".to_owned(), 7)));
            assert_eq!(success, 7);
            let error = emit_case_output(mode, Err("example error".to_owned()));
            assert_eq!(error, 2);
        }
    }

    #[test]
    fn arg_cursor_handles_split_and_equals_flags() {
        let args = vec![
            "--cwd".to_owned(),
            "/tmp/a".to_owned(),
            "--skip=fmt,clippy".to_owned(),
            "--receipt".to_owned(),
            "--strict".to_owned(),
        ];
        let mut cur = ArgCursor::new(&args);
        let mut cwd = None;
        let mut skip = Vec::new();
        let mut receipt = None;
        let mut strict = false;
        while let Some(arg) = cur.next_arg() {
            if let Some(v) = cur.match_value(arg, "--cwd") {
                cwd = Some(v.to_owned());
            } else if let Some(v) = cur.match_value(arg, "--skip") {
                push_csv(&mut skip, v);
            } else if arg == "--receipt" {
                receipt = Some(cur.take_optional_positional().unwrap_or("default"));
            } else if arg == "--strict" {
                strict = true;
            }
        }
        assert_eq!(cwd.as_deref(), Some("/tmp/a"));
        assert_eq!(skip, vec!["fmt", "clippy"]);
        assert_eq!(receipt, Some("default"));
        assert!(strict);
    }
}
