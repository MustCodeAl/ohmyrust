//! Per-subcommand `usage-rs` argument structs for `ohmyrust`.

use std::path::PathBuf;

use usage_rs::Args;

/// Arguments for `ohmyrust install`.
#[derive(Debug, Args)]
pub struct InstallArgs {
    /// Install into a project directory instead of global user agent directories (defaults to `.`).
    #[usage(long, default_missing = ".", value_hint = ValueHint::DirPath)]
    pub project: Option<PathBuf>,
    /// Target agent harness (skills: claude, codex, gemini, cursor, opencode, agents, copilot; MCP: +antigravity).
    #[usage(
        long,
        choices(
            "claude",
            "codex",
            "gemini",
            "cursor",
            "opencode",
            "agents",
            "copilot",
            "antigravity",
            "antigravity-cli"
        ),
        choices_strict = false
    )]
    pub target: Option<String>,
    /// Apply to all known agent directories, not only detected ones.
    #[usage(long)]
    pub all: bool,
    /// Also install or uninstall `ohmyrust mcp` client configurations.
    #[usage(long)]
    pub mcp: bool,
    /// Only install or uninstall `ohmyrust mcp` client configurations (skip skill bundle).
    #[usage(long)]
    pub mcp_only: bool,
    /// Preview actions without writing or deleting files.
    #[usage(long)]
    pub dry_run: bool,
    /// Remove installed skill bundle (and MCP config when `--mcp` or `--mcp-only` is set).
    #[usage(long)]
    pub uninstall: bool,
    /// Verify installed skill bundle files match the embedded assets.
    #[usage(long)]
    pub verify: bool,
}

/// Arguments for `ohmyrust new`.
#[derive(Debug, Args)]
pub struct NewArgs {
    /// Project template kind (default: `cli`).
    #[usage(
        arg,
        name = "KIND",
        default = "cli",
        choices(
            "cli",
            "lib",
            "service",
            "workspace",
            "rune-gui",
            "gpui",
            "iced",
            "egui"
        ),
        choices_strict = false
    )]
    pub kind: String,
    /// Crate or workspace name.
    #[usage(arg, name = "NAME", value_hint = ValueHint::Other)]
    pub name: Option<String>,
    /// Parent directory in which to create the project (alias: `--cwd`).
    #[usage(long = "dir", visible_alias = "cwd", value_hint = ValueHint::DirPath)]
    pub dir: Option<PathBuf>,
    /// Configure a fast linker (`mold` or `lld`) in `.cargo/config.toml`.
    #[usage(long, choices("mold", "lld"), choices_strict = false)]
    pub linker: Option<String>,
    /// Generate a CI workflow (`github`).
    #[usage(long, choices("github"), choices_strict = false)]
    pub ci: Option<String>,
    /// Install a git pre-commit hook in the scaffolded repository.
    #[usage(long)]
    pub hooks: bool,
    /// Register the scaffolded crate as a member of an enclosing workspace.
    #[usage(long)]
    pub member: bool,
    /// Preview planned files without writing to disk.
    #[usage(long)]
    pub dry_run: bool,
    /// Emit structured JSON output.
    #[usage(long)]
    pub json: bool,
}

/// Arguments for `ohmyrust doctor`.
#[derive(Debug, Args)]
pub struct DoctorArgs {
    /// Target Rust project directory (default: current directory).
    #[usage(long, value_hint = ValueHint::DirPath)]
    pub cwd: Option<PathBuf>,
    /// Emit structured JSON diagnostics.
    #[usage(long)]
    pub json: bool,
}

/// Arguments for `ohmyrust init`.
#[derive(Debug, Args)]
pub struct InitArgs {
    /// Target Rust project directory (default: current directory).
    #[usage(long, value_hint = ValueHint::DirPath)]
    pub cwd: Option<PathBuf>,
    /// Write missing config files and hook scripts atomically.
    #[usage(long, overrides("--dry-run"))]
    pub apply: bool,
    /// Preview planned changes without modifying disk (default).
    #[usage(long, overrides("--apply"))]
    pub dry_run: bool,
    /// Check for guardrail drift without modifying disk (exits 2 on drift).
    #[usage(long)]
    pub check: bool,
    /// Overwrite existing managed config files.
    #[usage(long)]
    pub force: bool,
    /// Configure a fast linker (`mold` or `lld`) in `.cargo/config.toml`.
    #[usage(long, choices("mold", "lld"), choices_strict = false)]
    pub linker: Option<String>,
    /// Generate a CI workflow (`github`).
    #[usage(long, choices("github"), choices_strict = false)]
    pub ci: Option<String>,
    /// Install a git pre-commit hook.
    #[usage(long)]
    pub hooks: bool,
    /// Emit structured JSON output.
    #[usage(long)]
    pub json: bool,
}

/// Arguments for `ohmyrust audit`.
#[derive(Debug, Args)]
pub struct AuditArgs {
    /// Target Rust project directory (default: current directory).
    #[usage(long, value_hint = ValueHint::DirPath)]
    pub cwd: Option<PathBuf>,
    /// Fail (exit 2) on warnings in addition to errors.
    #[usage(long)]
    pub strict: bool,
    /// Scan only git-changed and untracked Rust/Cargo files.
    #[usage(long)]
    pub changed: bool,
    /// Print all built-in audit rules and exit.
    #[usage(long)]
    pub list_rules: bool,
    /// Output format (`human`, `json`, `github`, or `sarif`).
    #[usage(
        long,
        choices("human", "json", "github", "sarif"),
        choices_strict = false
    )]
    pub format: Option<String>,
    /// Shorthand for `--format json`.
    #[usage(long)]
    pub json: bool,
    /// Fail (exit 2) if raw audit score is below `<0-100>`.
    #[usage(long, allow_negative_numbers, value_hint = ValueHint::Other)]
    pub min_score: Option<String>,
    /// Fail (exit 2) if normalized audit score is below `<0-100>`.
    #[usage(long, allow_negative_numbers, value_hint = ValueHint::Other)]
    pub min_normalized_score: Option<String>,
    /// Comma-separated rule IDs or relative paths to exclude (repeatable).
    #[usage(long, delimiter = ',', value_hint = ValueHint::Other)]
    pub exclude: Vec<String>,
    /// Comma-separated rule IDs to run exclusively (repeatable).
    #[usage(long, delimiter = ',', value_hint = ValueHint::Other)]
    pub rule: Vec<String>,
    /// Emit a per-rule summary table (or include `summary` in JSON).
    #[usage(long)]
    pub summary: bool,
}

/// Arguments for `ohmyrust investigate`.
#[derive(Debug, Args)]
pub struct InvestigateArgs {
    /// Target Rust project directory (default: current directory).
    #[usage(long, value_hint = ValueHint::DirPath)]
    pub cwd: Option<PathBuf>,
    /// Filter cases to a specific rule ID.
    #[usage(long, value_hint = ValueHint::Other)]
    pub rule: Option<String>,
    /// Filter cases to a specific case/finding ID.
    #[usage(long, value_hint = ValueHint::Other)]
    pub finding: Option<String>,
    /// Scope filter (`production` or `all`; default: `production`).
    #[usage(long, choices("production", "all"), choices_strict = false)]
    pub scope: Option<String>,
    /// Number of surrounding source lines to capture per match (default: 2).
    #[usage(long, allow_negative_numbers, value_hint = ValueHint::Other)]
    pub context: Option<String>,
    /// Persist cases to `.ohmyrust/cases.json` (or `--output`).
    #[usage(long)]
    pub save: bool,
    /// Custom relative output path for `--save`.
    #[usage(long, value_hint = ValueHint::FilePath, extensions("json"))]
    pub output: Option<String>,
    /// Emit structured JSON output.
    #[usage(long)]
    pub json: bool,
}

/// Arguments for `ohmyrust prescribe`.
#[derive(Debug, Args)]
pub struct PrescribeArgs {
    /// Target Rust project directory (default: current directory).
    #[usage(long, value_hint = ValueHint::DirPath)]
    pub cwd: Option<PathBuf>,
    /// Filter prescriptions to a specific case ID.
    #[usage(long, value_hint = ValueHint::Other)]
    pub case: Option<String>,
    /// Filter cases by severity (`error` or `warn`).
    #[usage(long, choices("error", "warn"), choices_strict = false)]
    pub severity: Option<String>,
    /// Filter cases by scope (`production`, `test`, `bench`, `example`, or `build-script`).
    #[usage(
        long,
        choices("production", "test", "bench", "example", "build-script"),
        choices_strict = false
    )]
    pub scope: Option<String>,
    /// Merge agent diagnoses from a JSON file.
    #[usage(long, value_hint = ValueHint::FilePath, extensions("json"))]
    pub diagnoses: Option<PathBuf>,
    /// Output format (`human`, `json`, or `markdown`).
    #[usage(long, choices("human", "json", "markdown"), choices_strict = false)]
    pub format: Option<String>,
    /// Emit structured JSON output.
    #[usage(long)]
    pub json: bool,
}

/// Arguments for `ohmyrust improve`.
#[derive(Debug, Args)]
pub struct ImproveArgs {
    /// Target Rust project directory (default: current directory).
    #[usage(long, value_hint = ValueHint::DirPath)]
    pub cwd: Option<PathBuf>,
    /// Target case ID (required).
    #[usage(long, value_hint = ValueHint::Other)]
    pub case: Option<String>,
    /// Show the improvement plan without modifying files (default).
    #[usage(long, conflicts("--apply", "--verify"))]
    pub plan: bool,
    /// Apply one offline auto-applicable recipe.
    #[usage(long, conflicts("--plan", "--verify"))]
    pub apply: bool,
    /// Re-audit and verify whether the case was cleared.
    #[usage(long, conflicts("--plan", "--apply"))]
    pub verify: bool,
    /// Run the verification gate alongside verify/apply.
    #[usage(long)]
    pub gate: bool,
    /// Emit structured JSON output.
    #[usage(long)]
    pub json: bool,
}

/// Arguments for `ohmyrust waive`.
#[derive(Debug, Args)]
pub struct WaiveArgs {
    /// Audit rule ID to waive (omit with `--list` or `--remove`).
    #[usage(arg, name = "RULE_ID", value_hint = ValueHint::Other)]
    pub rule: Option<String>,
    /// Substantive justification explaining why the rule is waived.
    #[usage(long, value_hint = ValueHint::Other)]
    pub reason: Option<String>,
    /// Restrict waiver to one relative file path.
    #[usage(long, value_hint = ValueHint::FilePath)]
    pub file: Option<String>,
    /// Optional expiration date (`YYYY-MM-DD`).
    #[usage(long, value_hint = ValueHint::Other)]
    pub expires: Option<String>,
    /// List active waivers recorded in `.ohmyrust/project.json`.
    #[usage(long)]
    pub list: bool,
    /// Remove an existing waiver for `<RULE_ID>`.
    #[usage(long, value_hint = ValueHint::Other)]
    pub remove: Option<String>,
    /// Target Rust project directory (default: current directory).
    #[usage(long, value_hint = ValueHint::DirPath)]
    pub cwd: Option<PathBuf>,
    /// Emit structured JSON output.
    #[usage(long)]
    pub json: bool,
}

/// Arguments for `ohmyrust fix`.
#[derive(Debug, Args)]
pub struct FixArgs {
    /// Target Rust project directory (default: current directory).
    #[usage(long, value_hint = ValueHint::DirPath)]
    pub cwd: Option<PathBuf>,
    /// Apply automated fixes to disk.
    #[usage(long, overrides("--dry-run"))]
    pub apply: bool,
    /// Preview planned fixes without modifying disk (default).
    #[usage(long, overrides("--apply"))]
    pub dry_run: bool,
    /// Pin floating git dependencies in Cargo.toml using Cargo.lock revisions.
    #[usage(long)]
    pub pin_git: bool,
    /// Re-enable `overflow-checks` in release profiles.
    #[usage(long)]
    pub fix_overflow_checks: bool,
    /// Resolve conflicting `RUSTC_WRAPPER` configuration in favor of `<NAME>`.
    #[usage(long, value_hint = ValueHint::Other)]
    pub resolve_wrapper: Option<String>,
    /// Emit structured JSON output.
    #[usage(long)]
    pub json: bool,
}

/// Arguments for `ohmyrust deps`.
#[derive(Debug, Args)]
pub struct DepsArgs {
    /// Target Rust project directory (default: current directory).
    #[usage(long, value_hint = ValueHint::DirPath)]
    pub cwd: Option<PathBuf>,
    /// Exit 2 if duplicate crate versions are found in Cargo.lock.
    #[usage(long)]
    pub fail_on_duplicates: bool,
    /// Exit 2 if native `openssl-sys` is found in Cargo.lock.
    #[usage(long)]
    pub fail_on_openssl: bool,
    /// Emit structured JSON output.
    #[usage(long)]
    pub json: bool,
}

/// Arguments for `ohmyrust timings`.
#[derive(Debug, Args)]
pub struct TimingsArgs {
    /// Target Rust project directory (default: current directory).
    #[usage(long, value_hint = ValueHint::DirPath)]
    pub cwd: Option<PathBuf>,
    /// Run `cargo build --timings` before analyzing the generated report.
    #[usage(long, conflicts("--diff", "--record", "--trend"))]
    pub run: bool,
    /// Number of slowest crates to display (default: 15).
    #[usage(
        long,
        allow_negative_numbers,
        conflicts("--diff", "--record", "--trend"),
        value_hint = ValueHint::Other
    )]
    pub top: Option<String>,
    /// Only report crates taking at least `<S>` seconds (default: 0.0).
    #[usage(
        long,
        allow_negative_numbers,
        conflicts("--diff", "--record", "--trend"),
        value_hint = ValueHint::Other
    )]
    pub threshold_secs: Option<String>,
    /// Compare two Cargo timing HTML reports (`<base.html> <head.html>`).
    #[usage(
        long,
        num_args = 2,
        value_names = ["BASE", "HEAD"],
        conflicts("--run", "--top", "--threshold-secs", "--record", "--trend", "--limit"),
        value_hint = ValueHint::FilePath,
        extensions("html", "htm")
    )]
    pub diff: Vec<PathBuf>,
    /// Fail `--diff` (exit 2) if total elapsed build time regresses by more than `<N>%`.
    #[usage(
        long,
        allow_negative_numbers,
        requires("--diff"),
        value_hint = ValueHint::Other
    )]
    pub max_regression_pct: Option<String>,
    /// Record the latest Cargo timing report into `.ohmyrust/timings-history.jsonl`.
    #[usage(
        long,
        conflicts(
            "--trend",
            "--diff",
            "--run",
            "--top",
            "--threshold-secs",
            "--limit",
            "--max-regression-pct"
        )
    )]
    pub record: bool,
    /// Display build-time trends from `.ohmyrust/timings-history.jsonl`.
    #[usage(
        long,
        conflicts(
            "--record",
            "--diff",
            "--run",
            "--top",
            "--threshold-secs",
            "--max-regression-pct"
        )
    )]
    pub trend: bool,
    /// Maximum number of trend entries to show with `--trend` (default: 20).
    #[usage(
        long,
        allow_negative_numbers,
        requires("--trend"),
        value_hint = ValueHint::Other
    )]
    pub limit: Option<String>,
    /// Emit structured JSON output.
    #[usage(long)]
    pub json: bool,
}

/// Arguments for `ohmyrust port`.
#[derive(Debug, Args)]
pub struct PortArgs {
    /// Target repository directory (default: current directory).
    #[usage(long, value_hint = ValueHint::DirPath)]
    pub cwd: Option<PathBuf>,
    /// Emit structured JSON output.
    #[usage(long)]
    pub json: bool,
}

/// Arguments for `ohmyrust clean`.
#[derive(Debug, Args)]
pub struct CleanArgs {
    /// Target Rust project directory (default: current directory).
    #[usage(long, value_hint = ValueHint::DirPath)]
    pub cwd: Option<PathBuf>,
    /// Explain `./target` disk usage without deleting files.
    #[usage(
        long,
        conflicts(
            "--apply",
            "--dry-run",
            "--min-mb",
            "--older-than",
            "--doc",
            "--release",
            "--all-targets"
        )
    )]
    pub analyze: bool,
    /// Number of largest artifacts to show with `--analyze` (1..=1000, default: 20).
    #[usage(
        long,
        allow_negative_numbers,
        requires("--analyze"),
        value_hint = ValueHint::Other
    )]
    pub top: Option<String>,
    /// Skip cleanup if `./target` is smaller than `<N>` MB.
    #[usage(long, allow_negative_numbers, value_hint = ValueHint::Other)]
    pub min_mb: Option<String>,
    /// Remove artifacts older than `<DAYS>` days.
    #[usage(long, allow_negative_numbers, value_hint = ValueHint::Other)]
    pub older_than: Option<String>,
    /// Clean generated rustdoc output (`target/doc`).
    #[usage(long)]
    pub doc: bool,
    /// Clean release profile artifacts (`target/release`).
    #[usage(long)]
    pub release: bool,
    /// Clean all target artifacts rather than incremental/unused subsets.
    #[usage(long)]
    pub all_targets: bool,
    /// Execute cleanup actions on disk.
    #[usage(long, overrides("--dry-run"))]
    pub apply: bool,
    /// Measure and report planned cleanup without deleting files (default).
    #[usage(long, overrides("--apply"))]
    pub dry_run: bool,
    /// Emit structured JSON output.
    #[usage(long)]
    pub json: bool,
}

/// Arguments for `ohmyrust gate`.
#[derive(Debug, Args)]
pub struct GateArgs {
    /// Target Rust project directory (default: current directory).
    #[usage(long, value_hint = ValueHint::DirPath)]
    pub cwd: Option<PathBuf>,
    /// Fail (exit 2) on warnings or degraded steps.
    #[usage(long)]
    pub strict: bool,
    /// Per-step timeout in seconds (must be > 0).
    #[usage(long, allow_negative_numbers, value_hint = ValueHint::Other)]
    pub timeout: Option<String>,
    /// Comma-separated gate step names to skip (repeatable; marks receipt TAINTED).
    #[usage(
        long,
        delimiter = ',',
        choices(
            "static_audit",
            "audit",
            "fmt",
            "clippy",
            "test",
            "nextest",
            "doctest",
            "deny",
            "machete",
            "unsafe_verify"
        ),
        choices_strict = false
    )]
    pub skip: Vec<String>,
    /// Stop running later gate steps after the first failure.
    #[usage(long)]
    pub fail_fast: bool,
    /// Run unsafe-code verification checks (`cargo careful` / Miri when available).
    #[usage(long)]
    pub verify_unsafe: bool,
    /// Write verification receipt JSON (defaults to `.ohmyrust/receipt.json` when bare `--receipt` is given).
    #[usage(
        long,
        default_missing = ".ohmyrust/receipt.json",
        value_hint = ValueHint::FilePath,
        extensions("json")
    )]
    pub receipt: Option<PathBuf>,
    /// Emit structured JSON output.
    #[usage(long)]
    pub json: bool,
}

/// Arguments for `ohmyrust inspect`.
#[derive(Debug, Args)]
pub struct InspectArgs {
    /// Receipt JSON path (default: `.ohmyrust/receipt.json`), or `<base.json> <head.json>` with `--diff`.
    #[usage(arg, name = "PATHS", value_hint = ValueHint::FilePath, extensions("json"))]
    pub paths: Vec<PathBuf>,
    /// Compare two receipt JSON files (`<base.json> <head.json>`) and exit 2 on regression.
    #[usage(long)]
    pub diff: bool,
    /// Output format (`human`, `json`, or `markdown`).
    #[usage(long, choices("human", "json", "markdown"), choices_strict = false)]
    pub format: Option<String>,
    /// Shorthand for `--format json`.
    #[usage(long)]
    pub json: bool,
}
