//! Unified `usage-rs` command dispatcher for `ohmyrust`.

use std::ffi::OsStr;
use std::io::{self, ErrorKind, Write};

use usage_rs::Error as UsageError;

use crate::cli::args::{OhMyRustCli, OhMyRustCommand};
use crate::cli::{OutputMode, cli_error};

fn write_text_stdout(text: &str) {
    let mut out = io::stdout().lock();
    let result = if text.ends_with('\n') {
        out.write_all(text.as_bytes())
    } else {
        writeln!(out, "{text}")
    };
    match result {
        Ok(()) => {}
        Err(err) if err.kind() == ErrorKind::BrokenPipe => {}
        Err(err) => drop(writeln!(
            io::stderr().lock(),
            "ohmyrust: stdout write error: {err}"
        )),
    }
}

fn write_text_stderr(text: &str) {
    let mut err = io::stderr().lock();
    let result = if text.ends_with('\n') {
        err.write_all(text.as_bytes())
    } else {
        writeln!(err, "{text}")
    };
    drop(result);
}

fn error_output_mode(args: &[String]) -> OutputMode {
    let json = args.iter().any(|a| a == "--json" || a == "--format=json")
        || args
            .windows(2)
            .any(|pair| pair[0] == "--format" && pair[1] == "json");
    if json {
        OutputMode::Json
    } else {
        OutputMode::Human
    }
}

/// Parses `args` (excluding `argv[0]`) with `OhMyRustCli` and executes the matched command.
pub fn dispatch(args: &[String]) -> i32 {
    if args.is_empty() {
        write_text_stdout(&OhMyRustCli::render_root_help());
        return 0;
    }

    let os_refs: Vec<&OsStr> = args.iter().map(|s| OsStr::new(s.as_str())).collect();
    let parsed = match OhMyRustCli::parse_from(&os_refs) {
        Ok(cli) => cli,
        Err(UsageError::Help { cmd, long }) => {
            let rendered = OhMyRustCli::render_help(cmd, long).unwrap_or_default();
            write_text_stdout(&rendered);
            return 0;
        }
        Err(UsageError::Version { .. }) => {
            write_text_stdout(&format!("ohmyrust v{}", crate::VERSION));
            return 0;
        }
        Err(err) => {
            let rendered = OhMyRustCli::render_failure(&os_refs, &err);
            return match error_output_mode(args) {
                OutputMode::Json => cli_error(OutputMode::Json, rendered.trim()),
                OutputMode::Human => {
                    write_text_stderr(&rendered);
                    2
                }
            };
        }
    };

    let Some(command) = parsed.command else {
        write_text_stdout(&OhMyRustCli::render_root_help());
        return 0;
    };

    match command {
        OhMyRustCommand::Install(a) => crate::install::run_parsed(*a),
        OhMyRustCommand::New(a) => crate::scaffold::run_parsed(*a),
        OhMyRustCommand::Doctor(a) => crate::doctor::run_parsed(a),
        OhMyRustCommand::Init(a) => crate::init::run_parsed(*a),
        OhMyRustCommand::Audit(a) => crate::audit_cli::run_parsed(*a),
        OhMyRustCommand::Investigate(a) => crate::investigate::run_parsed(*a),
        OhMyRustCommand::Prescribe(a) => crate::prescribe::run_parsed(*a),
        OhMyRustCommand::Improve(a) => crate::improve::run_parsed(a),
        OhMyRustCommand::Waive(a) => crate::waive::run_parsed(*a),
        OhMyRustCommand::Fix(a) => crate::fix::run_parsed(*a),
        OhMyRustCommand::Deps(a) => crate::deps::run_parsed(a),
        OhMyRustCommand::Timings(a) => crate::timings::run_parsed(*a),
        OhMyRustCommand::Port(a) => crate::port::run_parsed(a),
        OhMyRustCommand::Clean(a) => crate::clean::run_parsed(*a),
        OhMyRustCommand::Gate(a) => crate::gate::run_parsed(*a),
        OhMyRustCommand::Inspect(a) => crate::inspect::run_parsed(a),
        OhMyRustCommand::Mcp(a) => crate::mcp::run_parsed(a),
        OhMyRustCommand::Completions(a) => {
            write_text_stdout(&OhMyRustCli::completion_script(a.shell.into_shell()));
            0
        }
        OhMyRustCommand::UsageSpec => {
            write_text_stdout(&OhMyRustCli::usage_spec());
            0
        }
        OhMyRustCommand::Version => {
            write_text_stdout(&format!("ohmyrust v{}", crate::VERSION));
            0
        }
    }
}

/// Parses and dispatches arguments for a specific subcommand name (preserving per-module `run_cli` entrypoints).
pub fn dispatch_subcommand(subcommand: &str, args: &[String]) -> i32 {
    let mut full = Vec::with_capacity(args.len() + 1);
    full.push(subcommand.to_owned());
    full.extend(args.iter().cloned());
    dispatch(&full)
}
