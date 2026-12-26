//! Declarative `usage-rs` CLI specification for `ohmyrust`.
//!
//! Single source of truth for argument parsing, help pages, shell completions,
//! and the committed `completions/ohmyrust.usage.kdl` Usage KDL spec.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use usage_rs::complete::Shell;
use usage_rs::{Args, Cli, Subcommands, ValueEnum};

pub use super::args_commands::{
    AuditArgs, CleanArgs, DepsArgs, DoctorArgs, FixArgs, GateArgs, ImproveArgs, InitArgs,
    InspectArgs, InstallArgs, InvestigateArgs, NewArgs, PortArgs, PrescribeArgs, TimingsArgs,
    WaiveArgs,
};

/// Root `ohmyrust` CLI definition compiled by `usage-rs`.
#[derive(Debug, Cli)]
#[usage(
    bin = "ohmyrust",
    version = env!("CARGO_PKG_VERSION"),
    about = "Rust AI-agent skill & deterministic CLI toolkit for starting, caching, linting, testing, and porting Rust projects.",
    unknown_flags = "error",
    disable_version_flag,
    completion
)]
pub struct OhMyRustCli {
    /// Print version information.
    #[usage(short = 'v', long = "version", action = usage_rs::ArgAction::Version)]
    pub version: bool,
    /// Subcommand to execute.
    #[usage(subcommand)]
    pub command: Option<OhMyRustCommand>,
}

impl OhMyRustCli {
    /// Emits the portable Usage KDL specification generated from the CLI definition.
    #[must_use]
    pub fn usage_spec() -> String {
        Self::to_kdl()
    }

    /// Renders the root help page directly from the compiled CLI specification.
    #[must_use]
    pub fn render_root_help() -> String {
        Self::render_help(Self::command(), false).unwrap_or_default()
    }

    /// Handles `usage-rs` runtime spec (`__usage_spec__`) and dynamic completion
    /// (`__complete_word__`) endpoints before normal subcommand dispatch.
    #[must_use]
    pub fn handle_runtime_endpoint(argv_with_bin: &[OsString]) -> Option<String> {
        let args_after_bin: Vec<&OsStr> = argv_with_bin
            .iter()
            .skip(1)
            .map(OsString::as_os_str)
            .collect();
        Self::spec_request(&args_after_bin).or_else(|| Self::completion_request(argv_with_bin))
    }
}

/// Top-level `ohmyrust` subcommands.
#[derive(Debug, Subcommands)]
pub enum OhMyRustCommand {
    /// Install, verify, or uninstall the embedded skill bundle (and optional MCP configs).
    #[usage(
        help_heading = "Setup & scaffolding",
        example(
            "ohmyrust install --project . --dry-run",
            help = "Preview installing the skill bundle into the current project"
        )
    )]
    Install(Box<InstallArgs>),

    /// Scaffold a new Rust project or workspace member with strict lints and CI.
    #[usage(
        help_heading = "Setup & scaffolding",
        example(
            "ohmyrust new cli my-tool --linker mold --ci github",
            help = "Scaffold a CLI crate with mold linker and GitHub Actions CI"
        )
    )]
    New(Box<NewArgs>),

    /// Audit toolchain, build-cache wrappers, and Cargo.toml configuration.
    #[usage(
        help_heading = "Setup & scaffolding",
        example("ohmyrust doctor --json", help = "Emit toolchain diagnostics as JSON")
    )]
    Doctor(DoctorArgs),

    /// Preview, check, or scaffold `clippy.toml`, `[lints]`, `deny.toml`, CI, and git hooks.
    #[usage(
        help_heading = "Setup & scaffolding",
        example(
            "ohmyrust init --apply --hooks",
            help = "Write starter guardrails and install pre-commit hook"
        )
    )]
    Init(Box<InitArgs>),

    /// Run zero-compile 29-rule static Rust audit with scoring and SARIF/GitHub output.
    #[usage(
        help_heading = "Audit & remediation",
        example(
            "ohmyrust audit --changed --strict",
            help = "Audit only git-changed files and fail on warnings"
        )
    )]
    Audit(Box<AuditArgs>),

    /// Examine audit findings with grouped context lines and remediation questions.
    #[usage(
        help_heading = "Audit & remediation",
        example(
            "ohmyrust investigate --rule PROD_UNWRAP --save",
            help = "Collect evidence for PROD_UNWRAP findings into .ohmyrust/cases.json"
        )
    )]
    Investigate(Box<InvestigateArgs>),

    /// Rank case-specific remediation prescriptions from audit findings or diagnoses.
    #[usage(
        help_heading = "Audit & remediation",
        example(
            "ohmyrust prescribe --severity error --format markdown",
            help = "Render a Markdown remediation checklist for error findings"
        )
    )]
    Prescribe(Box<PrescribeArgs>),

    /// Plan, apply one offline auto-applicable recipe, or verify case clearance.
    #[usage(
        help_heading = "Audit & remediation",
        example(
            "ohmyrust improve --case CASE-001 --verify",
            help = "Verify whether CASE-001 was cleared by recent edits"
        )
    )]
    Improve(ImproveArgs),

    /// Record, list, or remove justified rule waivers in .ohmyrust/project.json.
    #[usage(
        help_heading = "Audit & remediation",
        example(
            "ohmyrust waive PROD_UNWRAP --reason \"Validated in constructor\" --file src/lib.rs",
            help = "Record a file-scoped waiver for PROD_UNWRAP"
        )
    )]
    Waive(Box<WaiveArgs>),

    /// Auto-fix configs, formatting, clippy lints, RUSTC_WRAPPER conflicts, and floating git deps.
    #[usage(
        help_heading = "Audit & remediation",
        example(
            "ohmyrust fix --apply --pin-git",
            help = "Apply automated fixes and pin floating git dependencies"
        )
    )]
    Fix(Box<FixArgs>),

    /// Inspect Cargo.lock for duplicate crate versions and native OpenSSL dependencies.
    #[usage(
        help_heading = "Dependencies, timings & porting",
        example(
            "ohmyrust deps --fail-on-duplicates --json",
            help = "Check Cargo.lock for duplicates and emit JSON"
        )
    )]
    Deps(DepsArgs),

    /// Analyze, diff, record, and trend `cargo build --timings` reports.
    #[usage(
        help_heading = "Dependencies, timings & porting",
        example(
            "ohmyrust timings --top 10 --threshold-secs 1.0",
            help = "List the 10 slowest crates taking at least 1s"
        )
    )]
    Timings(Box<TimingsArgs>),

    /// Analyze a non-Rust repository and recommend an incremental Rust porting strategy.
    #[usage(
        help_heading = "Dependencies, timings & porting",
        example("ohmyrust port --json", help = "Emit porting recommendations as JSON")
    )]
    Port(PortArgs),

    /// Measure, analyze, or compact ./target via cargo-gc, cargo-steward, or fallback cleanup.
    #[usage(
        help_heading = "Dependencies, timings & porting",
        example(
            "ohmyrust clean --analyze --top 15",
            help = "Explain ./target disk usage without deleting files"
        )
    )]
    Clean(Box<CleanArgs>),

    /// Run staged verification gate and emit an honest taint-tracked receipt.
    #[usage(
        help_heading = "Verification & receipts",
        example(
            "ohmyrust gate --strict --receipt",
            help = "Run the full verification gate and write .ohmyrust/receipt.json"
        )
    )]
    Gate(Box<GateArgs>),

    /// Inspect a verification receipt or diff two receipts to detect regressions.
    #[usage(
        help_heading = "Verification & receipts",
        example(
            "ohmyrust inspect --diff base.json head.json --format markdown",
            help = "Compare two verification receipts as Markdown"
        )
    )]
    Inspect(InspectArgs),

    /// Run the stdio JSON-RPC 2.0 MCP server or install MCP client configurations.
    #[usage(
        help_heading = "Agent & CLI",
        example(
            "ohmyrust mcp install --dry-run",
            help = "Preview MCP config registration for detected AI clients"
        )
    )]
    Mcp(McpArgs),

    /// Generate shell completion scripts via `usage-rs`.
    #[usage(
        help_heading = "Agent & CLI",
        example(
            "ohmyrust completions zsh",
            help = "Print Zsh completion script to stdout"
        )
    )]
    Completions(CompletionsArgs),

    /// Emit the portable Usage KDL specification for `ohmyrust`.
    #[usage(
        name = "usage-spec",
        alias = "spec",
        help_heading = "Agent & CLI",
        example(
            "ohmyrust usage-spec > completions/ohmyrust.usage.kdl",
            help = "Write the Usage KDL spec to a file"
        )
    )]
    UsageSpec,

    /// Print the `ohmyrust` version.
    #[usage(help_heading = "Agent & CLI")]
    Version,
}

/// Arguments for `ohmyrust mcp`.
#[derive(Debug, Args)]
pub struct McpArgs {
    /// Subcommand (`install` to configure AI clients; omit to start the stdio MCP server).
    #[usage(subcommand)]
    pub action: Option<McpCommand>,
}

/// Subcommands under `ohmyrust mcp`.
#[derive(Debug, Subcommands)]
pub enum McpCommand {
    /// Install or uninstall `ohmyrust mcp` entries in AI client configs.
    Install(McpInstallArgs),
}

/// Arguments for `ohmyrust mcp install`.
#[derive(Debug, Args)]
pub struct McpInstallArgs {
    /// Configure project-scoped MCP files instead of global user configs (defaults to `.`).
    #[usage(long, default_missing = ".", value_hint = ValueHint::DirPath)]
    pub project: Option<PathBuf>,
    /// Target MCP client harness (global: claude, codex, gemini, antigravity, antigravity-cli, cursor, opencode; project: claude, codex, cursor, opencode, copilot).
    #[usage(
        long,
        choices(
            "claude",
            "codex",
            "gemini",
            "antigravity",
            "antigravity-cli",
            "cursor",
            "opencode",
            "copilot"
        ),
        choices_strict = false
    )]
    pub target: Option<String>,
    /// Configure all known MCP clients, not only detected ones.
    #[usage(long)]
    pub all: bool,
    /// Preview config edits without writing to disk.
    #[usage(long)]
    pub dry_run: bool,
    /// Remove `ohmyrust` from MCP client configs.
    #[usage(long)]
    pub uninstall: bool,
}

/// Shell target for `ohmyrust completions <shell>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[usage(ignore_case)]
pub enum ShellArg {
    /// Bourne Again SHell.
    Bash,
    /// Z shell.
    Zsh,
    /// Friendly interactive shell.
    Fish,
    /// PowerShell.
    #[usage(visible_alias = "pwsh")]
    Powershell,
    /// Elvish shell.
    Elvish,
}

impl ShellArg {
    /// Converts this CLI shell argument into a `usage_rs::complete::Shell`.
    #[must_use]
    pub const fn into_shell(self) -> Shell {
        match self {
            Self::Bash => Shell::Bash,
            Self::Zsh => Shell::Zsh,
            Self::Fish => Shell::Fish,
            Self::Powershell => Shell::PowerShell,
            Self::Elvish => Shell::Elvish,
        }
    }
}

/// Arguments for `ohmyrust completions`.
#[derive(Debug, Args)]
pub struct CompletionsArgs {
    /// Target shell for completion script generation.
    #[usage(value_enum)]
    pub shell: ShellArg,
}
