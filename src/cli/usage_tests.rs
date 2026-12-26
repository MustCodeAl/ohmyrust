//! `usage-rs` conformance tests and `completions/ohmyrust.usage.kdl` drift check.

use std::path::PathBuf;

use usage_rs::complete::Shell;
use usage_rs::spec::CommandMeta;
use usage_rs::test::{self as harness, Page};

use super::args::{OhMyRustCli, OhMyRustCommand};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn collect_unhinted(command: &CommandMeta<'_>, path: &str, found: &mut Vec<String>) {
    for flag in command.flags().iter().filter(|flag| !flag.hide()) {
        if flag.flag().takes_value
            && flag.choices().is_empty()
            && flag.complete_type().is_none()
            && flag.complete().is_none()
        {
            let name = flag.flag().longs.first().copied().unwrap_or("?");
            found.push(format!("{path} --{name}"));
        }
    }
    for arg in command.args().iter().filter(|arg| !arg.hide()) {
        if arg.choices().is_empty() && arg.complete_type().is_none() && arg.complete().is_none() {
            found.push(format!("{path} <{}>", arg.arg().name));
        }
    }
    for sub in command.subcommands().iter().filter(|cmd| !cmd.hide()) {
        let name = format!("{path} {}", sub.cmd().name);
        collect_unhinted(sub, &name, found);
    }
}

#[test]
fn every_cli_value_declares_completion_hint_or_choices() {
    let mut found = Vec::new();
    collect_unhinted(OhMyRustCli::spec().root, "ohmyrust", &mut found);
    assert!(
        found.is_empty(),
        "these CLI values fall back to filename completion; give each a value_hint, choices, or value_enum:\n{}",
        found.join("\n")
    );
}

#[test]
fn usage_spec_exposes_subcommands_completions_and_parsing_rules() {
    let cands = harness::candidates(OhMyRustCli::spec(), "ohmyrust au");
    assert!(cands.iter().any(|c| c == "audit"), "{cands:?}");

    let format_cands = harness::candidates(OhMyRustCli::spec(), "ohmyrust audit --format ");
    for expected in ["human", "json", "github", "sarif"] {
        assert!(
            format_cands.iter().any(|c| c == expected),
            "missing format choice {expected} in {format_cands:?}"
        );
    }

    let shell_cands = harness::candidates(OhMyRustCli::spec(), "ohmyrust completions ");
    for expected in ["bash", "zsh", "fish", "powershell", "elvish"] {
        assert!(
            shell_cands.iter().any(|c| c == expected),
            "missing shell choice {expected} in {shell_cands:?}"
        );
    }

    // Aliases and bare default_missing flags parse cleanly.
    let pwsh = harness::argv(["completions", "pwsh"]);
    assert!(OhMyRustCli::parse_from(&pwsh.words()).is_ok());

    let spec_alias = harness::argv(["spec"]);
    assert!(matches!(
        OhMyRustCli::parse_from(&spec_alias.words())
            .expect("parse spec alias")
            .command,
        Some(OhMyRustCommand::UsageSpec)
    ));

    let bare_receipt = harness::argv(["gate", "--receipt"]);
    let parsed_gate = OhMyRustCli::parse_from(&bare_receipt.words()).expect("parse bare --receipt");
    assert!(matches!(
        parsed_gate.command,
        Some(OhMyRustCommand::Gate(_))
    ));
    if let Some(OhMyRustCommand::Gate(g)) = parsed_gate.command {
        assert_eq!(g.receipt, Some(PathBuf::from(".ohmyrust/receipt.json")));
    }

    let bare_project = harness::argv(["install", "--project", "--dry-run"]);
    let parsed_install =
        OhMyRustCli::parse_from(&bare_project.words()).expect("parse bare --project");
    assert!(matches!(
        parsed_install.command,
        Some(OhMyRustCommand::Install(_))
    ));
    if let Some(OhMyRustCommand::Install(i)) = parsed_install.command {
        assert_eq!(i.project, Some(PathBuf::from(".")));
        assert!(i.dry_run);
    }

    // `new --cwd` alias maps onto `dir`.
    let new_cwd = harness::argv(["new", "lib", "demo", "--cwd", "/tmp/work"]);
    let parsed_new = OhMyRustCli::parse_from(&new_cwd.words()).expect("parse new --cwd");
    assert!(matches!(parsed_new.command, Some(OhMyRustCommand::New(_))));
    if let Some(OhMyRustCommand::New(n)) = parsed_new.command {
        assert_eq!(n.kind, "lib");
        assert_eq!(n.name.as_deref(), Some("demo"));
        assert_eq!(n.dir, Some(PathBuf::from("/tmp/work")));
    }

    // `help` subcommand and `-v` / `--version` / `version` work.
    let help_cmd = harness::argv(["help"]);
    assert!(matches!(
        OhMyRustCli::parse_from(&help_cmd.words()),
        Err(usage_rs::Error::Help { .. })
    ));
    let short_ver = harness::argv(["-v"]);
    assert!(matches!(
        OhMyRustCli::parse_from(&short_ver.words()),
        Err(usage_rs::Error::Version { .. })
    ));
    let long_ver = harness::argv(["--version"]);
    assert!(matches!(
        OhMyRustCli::parse_from(&long_ver.words()),
        Err(usage_rs::Error::Version { .. })
    ));
    let ver_cmd = harness::argv(["version"]);
    assert!(matches!(
        OhMyRustCli::parse_from(&ver_cmd.words())
            .expect("parse version subcommand")
            .command,
        Some(OhMyRustCommand::Version)
    ));

    // Conflicting modes rejected declaratively.
    let conflict = harness::argv(["timings", "--record", "--trend"]);
    assert!(OhMyRustCli::parse_from(&conflict.words()).is_err());

    let clean_conflict = harness::argv(["clean", "--analyze", "--apply"]);
    assert!(OhMyRustCli::parse_from(&clean_conflict.words()).is_err());

    let improve_conflict = harness::argv(["improve", "--case", "CASE-1", "--plan", "--apply"]);
    assert!(OhMyRustCli::parse_from(&improve_conflict.words()).is_err());

    // Unknown flags rejected.
    let unknown = harness::argv(["doctor", "--definitely-not-a-flag"]);
    assert!(OhMyRustCli::parse_from(&unknown.words()).is_err());

    // Shell completion scripts are non-empty and properly headed.
    let zsh = OhMyRustCli::completion_script(Shell::Zsh);
    assert!(zsh.starts_with("#compdef ohmyrust"), "{zsh}");

    let mcp_help = harness::help(OhMyRustCli::spec(), &["mcp"], Page::Long);
    assert!(mcp_help.contains("install"), "{mcp_help}");
}

#[test]
fn completions_usage_kdl_matches_cli() {
    let generated = OhMyRustCli::usage_spec();
    let path = repo_root().join("completions/ohmyrust.usage.kdl");
    if std::env::var_os("OHMYRUST_UPDATE_COMPLETIONS").is_some() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create completions directory");
        }
        std::fs::write(&path, &generated).expect("write completions/ohmyrust.usage.kdl");
        return;
    }
    let committed = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == generated,
        "completions/ohmyrust.usage.kdl is stale — run: OHMYRUST_UPDATE_COMPLETIONS=1 cargo test --lib completions_usage_kdl_matches_cli"
    );
}
