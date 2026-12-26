use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::cli::{ArgCursor, OutputMode, cli_error, required_value};
use crate::fs_util::{home_dir, probe_command, resolve_cwd};
use crate::json::{JsonValue, parse_json};
pub use crate::mbx::{MbxInspection, WrapperSource};
use crate::mbx::{inspect_mbx, is_mbx_rustc_wrapper, is_superseded_by_mbx, probe_mbx_doctor};

#[derive(Debug, Clone)]
pub struct ToolStatus {
    pub installed: bool,
    pub version: Option<String>,
}

impl ToolStatus {
    fn from_probe(res: Option<String>) -> Self {
        match res {
            Some(v) => Self {
                installed: true,
                version: Some(v),
            },
            None => Self {
                installed: false,
                version: None,
            },
        }
    }

    fn to_json_for(&self, name: &str) -> JsonValue {
        let parsed = (name != "relax")
            .then(|| self.version.as_deref().and_then(version_token))
            .flatten();
        let hint = (!self.installed)
            .then(|| hints::install_hint(name))
            .flatten();
        let opt_str =
            |v: Option<&str>| v.map_or(JsonValue::Null, |s| JsonValue::String(s.to_owned()));
        JsonValue::from_pairs(vec![
            ("installed", JsonValue::Bool(self.installed)),
            ("version", opt_str(self.version.as_deref())),
            ("parsed_version", opt_str(parsed)),
            ("install_hint", opt_str(hint)),
        ])
    }
}

// Render only a short version token, not a tool's arbitrary output line.
fn version_token(output: &str) -> Option<&str> {
    output.split_ascii_whitespace().find(|token| {
        let version = token.strip_prefix('v').unwrap_or(token);
        let (number, suffix) = match version.split_once(['-', '+']) {
            Some((_, "")) => return false,
            Some(pair) => pair,
            None => (version, ""),
        };
        token.len() <= 64
            && number.contains('.')
            && number
                .split('.')
                .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
            && suffix
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'+'))
    })
}

fn format_optional_tool(name: &str, info: &ToolStatus) -> String {
    if !info.installed {
        return format!("{name}=no");
    }
    // Relax is probed with --help, so its first line isn't a version probe.
    if name != "relax"
        && let Some(version) = info.version.as_deref().and_then(version_token)
    {
        return format!("{name}=yes ({version})");
    }
    format!("{name}=yes")
}

#[derive(Debug, Clone)]
pub struct ProjectInspection {
    pub cwd: PathBuf,
    pub is_rust_project: bool,
    pub is_workspace: bool,
    pub tokio_full_in_lib: bool,
    pub has_cargo_lock: bool,
    pub has_rust_toolchain: bool,
    pub has_clippy_toml: bool,
    pub has_lints_section: bool,
    pub has_deny_toml: bool,
    pub has_justfile: bool,
    pub edition: Option<String>,
    pub ci_cache: Option<String>,
    pub project_memory: Option<JsonValue>,
    pub rustc_wrappers: Vec<WrapperSource>,
    pub rustc_wrapper_conflict: bool,
    pub mbx: MbxInspection,
}

#[derive(Debug, Clone)]
pub struct DoctorReport {
    pub status: String,
    pub exit_code: i32,
    pub core: Vec<(&'static str, ToolStatus)>,
    pub tooling: Vec<(&'static str, Vec<(&'static str, ToolStatus)>)>,
    pub project: ProjectInspection,
    pub blocking: Vec<String>,
    pub degraded: Vec<String>,
    pub recommendations: Vec<String>,
}

fn external_wrapper_names(wrappers: &[WrapperSource]) -> BTreeSet<String> {
    wrappers
        .iter()
        .filter(|w| !is_mbx_rustc_wrapper(&w.value))
        .map(|w| {
            w.value
                .trim()
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(w.value.as_str())
                .to_owned()
        })
        .collect()
}

fn collect_degraded_tools(
    tooling: &[(&'static str, Vec<(&'static str, ToolStatus)>)],
    cache_mode: hints::CacheHintMode,
) -> Vec<String> {
    let mut degraded = Vec::new();
    for (group, tools) in tooling {
        for (name, info) in tools {
            if !info.installed
                && !(cache_mode == hints::CacheHintMode::MbxActive && is_superseded_by_mbx(name))
            {
                degraded.push(format!("{group}.{name}"));
            }
        }
    }
    degraded
}

fn read_text_safe(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}

fn extract_rustc_wrappers(toml_text: Option<&str>) -> Vec<String> {
    let Some(text) = toml_text else {
        return Vec::new();
    };
    let mut wrappers = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("rustc-wrapper") {
            let rest = rest.trim_start();
            if let Some(after_eq) = rest.strip_prefix('=') {
                let val = after_eq.trim();
                if let Some(quoted) = strip_quotes(val)
                    && !quoted.is_empty()
                {
                    wrappers.push(quoted.to_owned());
                }
            }
        }
    }
    wrappers
}

fn strip_quotes(s: &str) -> Option<&str> {
    if let Some(rest) = s.strip_prefix('"') {
        rest.split('"').next()
    } else if let Some(rest) = s.strip_prefix('\'') {
        rest.split('\'').next()
    } else {
        None
    }
}

fn extract_edition(cargo_toml: &str) -> Option<String> {
    for line in cargo_toml.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("edition") {
            let rest = rest.trim_start();
            if let Some(after_eq) = rest.strip_prefix('=')
                && let Some(val) = strip_quotes(after_eq.trim())
            {
                return Some(val.to_owned());
            }
        }
    }
    None
}

fn has_tokio_full(cargo_toml: &str) -> bool {
    for line in cargo_toml.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            continue;
        }
        if trimmed.contains("tokio")
            && trimmed.contains("features")
            && (trimmed.contains("\"full\"") || trimmed.contains("'full'"))
        {
            return true;
        }
    }
    false
}

fn has_section_prefix(toml: &str, prefix: &str) -> bool {
    toml.lines()
        .any(|line| line.trim_start().starts_with(prefix))
}

pub fn inspect_project(cwd: &Path) -> ProjectInspection {
    let cargo_toml_path = cwd.join("Cargo.toml");
    let cargo_toml = read_text_safe(&cargo_toml_path);
    let has_cargo_toml = cargo_toml.is_some();

    let has_clippy_toml = cwd.join("clippy.toml").exists() || cwd.join(".clippy.toml").exists();
    let has_deny_toml = cwd.join("deny.toml").exists();
    let has_justfile = cwd.join("justfile").exists() || cwd.join("Justfile").exists();
    let has_rust_toolchain =
        cwd.join("rust-toolchain.toml").exists() || cwd.join("rust-toolchain").exists();
    let has_cargo_lock = cwd.join("Cargo.lock").exists();

    let (has_lints_section, is_workspace, has_lib_target, tokio_full_in_lib, edition) =
        match cargo_toml.as_deref() {
            Some(toml) => {
                let lints = has_section_prefix(toml, "[lints.")
                    || has_section_prefix(toml, "[workspace.lints");
                let workspace = has_section_prefix(toml, "[workspace]");
                let lib_target =
                    has_section_prefix(toml, "[lib]") || cwd.join("src").join("lib.rs").exists();
                let tokio_full = lib_target && has_tokio_full(toml);
                let edition = extract_edition(toml);
                (lints, workspace, lib_target, tokio_full, edition)
            }
            None => (false, false, false, false, None),
        };
    let _ = has_lib_target;

    let project_cargo_config = read_text_safe(&cwd.join(".cargo").join("config.toml"));
    let home_cargo_config =
        home_dir().and_then(|h| read_text_safe(&h.join(".cargo").join("config.toml")));

    let mut wrapper_sources = Vec::new();
    if let Ok(env_wrapper) = std::env::var("RUSTC_WRAPPER")
        && !env_wrapper.trim().is_empty()
    {
        wrapper_sources.push(WrapperSource {
            source: "env:RUSTC_WRAPPER".to_owned(),
            value: env_wrapper,
        });
    }
    for w in extract_rustc_wrappers(project_cargo_config.as_deref()) {
        wrapper_sources.push(WrapperSource {
            source: "project:.cargo/config.toml".to_owned(),
            value: w,
        });
    }
    for w in extract_rustc_wrappers(home_cargo_config.as_deref()) {
        wrapper_sources.push(WrapperSource {
            source: "home:~/.cargo/config.toml".to_owned(),
            value: w,
        });
    }

    let mbx = inspect_mbx(
        cwd,
        &wrapper_sources,
        project_cargo_config.as_deref(),
        home_cargo_config.as_deref(),
    );
    let unique_wrappers = external_wrapper_names(&wrapper_sources);
    let wrapper_conflict = unique_wrappers.len() > 1 || (mbx.active && !unique_wrappers.is_empty());

    let workflows_dir = cwd.join(".github").join("workflows");
    let mut ci_cache = None;
    if let Ok(entries) = fs::read_dir(&workflows_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if !name_str.ends_with(".yml") && !name_str.ends_with(".yaml") {
                continue;
            }
            if let Some(content) = read_text_safe(&entry.path()) {
                if content.contains("Swatinem/rust-cache") {
                    ci_cache = Some("Swatinem/rust-cache".to_owned());
                }
                if content.contains("kunobi-ninja/kache-action") {
                    ci_cache = Some("kunobi-ninja/kache-action".to_owned());
                }
                if ci_cache.is_none()
                    && (content.contains("mr-boxington") || content.contains("mr_boxington"))
                {
                    ci_cache = Some("mr-boxington".to_owned());
                }
            }
        }
    }

    let project_memory = read_text_safe(&cwd.join(".ohmyrust").join("project.json")).map(|raw| {
        parse_json(&raw)
            .unwrap_or_else(|_| JsonValue::from_pairs(vec![("parse_error", JsonValue::Bool(true))]))
    });

    ProjectInspection {
        cwd: cwd.to_path_buf(),
        is_rust_project: has_cargo_toml,
        is_workspace,
        tokio_full_in_lib,
        has_cargo_lock,
        has_rust_toolchain,
        has_clippy_toml,
        has_lints_section,
        has_deny_toml,
        has_justfile,
        edition,
        ci_cache,
        project_memory,
        rustc_wrappers: wrapper_sources,
        rustc_wrapper_conflict: wrapper_conflict,
        mbx,
    }
}

pub fn run_doctor(cwd_opt: Option<&Path>) -> DoctorReport {
    let cwd = resolve_cwd(cwd_opt);

    let (results, mbx_doctor_probe): (Vec<(&str, &str, ToolStatus)>, Option<_>) =
        std::thread::scope(|s| {
            let handles: Vec<_> = probes::PROBE_SPECS
                .iter()
                .map(|(group, name, cmd, args)| {
                    s.spawn(move || {
                        (
                            *group,
                            *name,
                            ToolStatus::from_probe(probe_command(cmd, args)),
                        )
                    })
                })
                .collect();
            let mbx_handle = s.spawn(|| probe_mbx_doctor(&cwd));
            let tool_results = handles.into_iter().filter_map(|h| h.join().ok()).collect();
            let mbx_probe = mbx_handle.join().ok().flatten();
            (tool_results, mbx_probe)
        });

    let mut core = Vec::new();
    let mut build_and_cache = Vec::new();
    let mut fast_iteration = Vec::new();
    let mut quality_and_security = Vec::new();
    let mut porting = Vec::new();
    for (group, name, status) in results {
        match group {
            "core" => core.push((name, status)),
            "build_and_cache" => build_and_cache.push((name, status)),
            "fast_iteration" => fast_iteration.push((name, status)),
            "quality_and_security" => quality_and_security.push((name, status)),
            "porting" => porting.push((name, status)),
            _ => {}
        }
    }
    let tooling = vec![
        ("build_and_cache", build_and_cache),
        ("fast_iteration", fast_iteration),
        ("quality_and_security", quality_and_security),
        ("porting", porting),
    ];

    let mut project = inspect_project(&cwd);
    let mbx_installed = tooling
        .iter()
        .find(|(g, _)| *g == "build_and_cache")
        .and_then(|(_, list)| list.iter().find(|(n, _)| *n == "mbx"))
        .is_some_and(|(_, s)| s.installed);
    if mbx_installed && let Some(probe) = mbx_doctor_probe {
        project
            .mbx
            .apply_doctor_probe(probe, &project.rustc_wrappers);
        let unique_external = external_wrapper_names(&project.rustc_wrappers);
        project.rustc_wrapper_conflict =
            unique_external.len() > 1 || (project.mbx.active && !unique_external.is_empty());
    }

    let mut blocking = Vec::new();
    let rustc_ok = core
        .iter()
        .find(|(k, _)| *k == "rustc")
        .is_some_and(|(_, v)| v.installed);
    let cargo_ok = core
        .iter()
        .find(|(k, _)| *k == "cargo")
        .is_some_and(|(_, v)| v.installed);
    if !rustc_ok || !cargo_ok {
        blocking.push("Missing core Rust toolchain (rustc/cargo). Install via rustup.".to_owned());
    }
    let unique_external = external_wrapper_names(&project.rustc_wrappers);
    if unique_external.len() > 1 {
        let joined: Vec<String> = project
            .rustc_wrappers
            .iter()
            .filter(|w| !is_mbx_rustc_wrapper(&w.value))
            .map(|w| format!("{}={}", w.source, w.value))
            .collect();
        blocking.push(format!(
            "Multiple RUSTC_WRAPPER tools configured ({}). Keep only one.",
            joined.join(", ")
        ));
    }
    for conflict in &project.mbx.conflicts {
        blocking.push(conflict.to_owned());
    }

    let cache_mode = if project.mbx.active {
        hints::CacheHintMode::MbxActive
    } else {
        hints::CacheHintMode::Default
    };
    let degraded = collect_degraded_tools(&tooling, cache_mode);

    let mut recommendations = Vec::new();
    if mbx_installed {
        if project.mbx.doctor_ok == Some(false) {
            recommendations.push(
                "mbx is installed, but 'mbx doctor' reported setup or cache issues; run 'mbx doctor' to inspect."
                    .to_owned(),
            );
        } else if !project.mbx.active && unique_external.is_empty() {
            recommendations.push(
                "mbx is installed but not active for Cargo; run 'mbx setup' or enable mr_boxington = true in mise."
                    .to_owned(),
            );
        }
    }
    if project.is_rust_project {
        if !project.has_clippy_toml {
            recommendations
                .push("Add clippy.toml (ohmyrust init) for BeautifulRust rules.".to_owned());
        }
        if !project.has_lints_section {
            recommendations.push("Add [lints] section (ohmyrust init) to Cargo.toml.".to_owned());
        }
        if !project.has_deny_toml {
            recommendations
                .push("Consider deny.toml + cargo-deny for supply-chain checks.".to_owned());
        }
        if project.tokio_full_in_lib {
            recommendations.push(
                "Library crate uses tokio features=[\"full\"]; trim to only required features."
                    .to_owned(),
            );
        }
        if let Some(ed) = &project.edition
            && ed != "2024"
        {
            recommendations.push(format!(
                "Cargo.toml uses edition = \"{ed}\"; consider upgrading to edition = \"2024\"."
            ));
        }
        let hakari_installed = tooling
            .iter()
            .find(|(g, _)| *g == "build_and_cache")
            .and_then(|(_, list)| list.iter().find(|(n, _)| *n == "cargo_hakari"))
            .is_some_and(|(_, s)| s.installed);
        if project.is_workspace && !hakari_installed {
            recommendations.push(
                "Workspace detected; consider cargo-hakari if feature unification slows builds."
                    .to_owned(),
            );
        }
    }

    if let Some(home) = home_dir() {
        let skill_candidates = [
            home.join(".gemini/skills/ohmyrust/SKILL.md"),
            home.join(".claude/skills/ohmyrust/SKILL.md"),
            home.join(".codex/skills/ohmyrust/SKILL.md"),
        ];
        for skill_path in skill_candidates {
            if let Some(content) = read_text_safe(&skill_path)
                && (content.contains("scripts/ohmyrust.mjs") || content.contains("12 anti-pattern"))
            {
                recommendations.push(format!(
                    "Installed skill at {} is outdated (legacy Node.js); run 'ohmyrust install --mcp' to sync.",
                    skill_path.display()
                ));
            }
        }
    }

    let has_blocking = !blocking.is_empty();
    DoctorReport {
        status: if has_blocking { "issues" } else { "ok" }.to_owned(),
        exit_code: if has_blocking { 2 } else { 0 },
        core,
        tooling,
        project,
        blocking,
        degraded,
        recommendations,
    }
}

impl DoctorReport {
    pub fn to_json(&self) -> JsonValue {
        let core_pairs: Vec<(&str, JsonValue)> = self
            .core
            .iter()
            .map(|(k, v)| (*k, v.to_json_for(k)))
            .collect();
        let tooling_pairs: Vec<(&str, JsonValue)> = self
            .tooling
            .iter()
            .map(|(group, tools)| {
                let inner: Vec<(&str, JsonValue)> =
                    tools.iter().map(|(k, v)| (*k, v.to_json_for(k))).collect();
                (*group, JsonValue::from_pairs(inner))
            })
            .collect();

        let wrappers_json: Vec<JsonValue> = self
            .project
            .rustc_wrappers
            .iter()
            .map(|w| {
                JsonValue::from_pairs(vec![
                    ("source", JsonValue::String(w.source.clone())),
                    ("value", JsonValue::String(w.value.clone())),
                ])
            })
            .collect();

        let project_json = JsonValue::from_pairs(vec![
            (
                "cwd",
                JsonValue::String(self.project.cwd.to_string_lossy().into_owned()),
            ),
            (
                "is_rust_project",
                JsonValue::Bool(self.project.is_rust_project),
            ),
            ("is_workspace", JsonValue::Bool(self.project.is_workspace)),
            (
                "tokio_full_in_lib",
                JsonValue::Bool(self.project.tokio_full_in_lib),
            ),
            (
                "has_cargo_lock",
                JsonValue::Bool(self.project.has_cargo_lock),
            ),
            (
                "has_rust_toolchain",
                JsonValue::Bool(self.project.has_rust_toolchain),
            ),
            (
                "has_clippy_toml",
                JsonValue::Bool(self.project.has_clippy_toml),
            ),
            (
                "has_lints_section",
                JsonValue::Bool(self.project.has_lints_section),
            ),
            ("has_deny_toml", JsonValue::Bool(self.project.has_deny_toml)),
            ("has_justfile", JsonValue::Bool(self.project.has_justfile)),
            (
                "edition",
                match &self.project.edition {
                    Some(ed) => JsonValue::String(ed.clone()),
                    None => JsonValue::Null,
                },
            ),
            (
                "ci_cache",
                match &self.project.ci_cache {
                    Some(c) => JsonValue::String(c.clone()),
                    None => JsonValue::Null,
                },
            ),
            (
                "project_memory",
                self.project
                    .project_memory
                    .clone()
                    .unwrap_or(JsonValue::Null),
            ),
            ("rustc_wrappers", JsonValue::Array(wrappers_json)),
            (
                "rustc_wrapper_conflict",
                JsonValue::Bool(self.project.rustc_wrapper_conflict),
            ),
            ("mbx", self.project.mbx.to_json()),
        ]);

        JsonValue::from_pairs(vec![
            ("status", JsonValue::String(self.status.clone())),
            ("exit_code", JsonValue::Integer(i64::from(self.exit_code))),
            ("core", JsonValue::from_pairs(core_pairs)),
            ("tooling", JsonValue::from_pairs(tooling_pairs)),
            ("project", project_json),
            (
                "blocking",
                JsonValue::Array(
                    self.blocking
                        .iter()
                        .cloned()
                        .map(JsonValue::String)
                        .collect(),
                ),
            ),
            (
                "degraded",
                JsonValue::Array(
                    self.degraded
                        .iter()
                        .cloned()
                        .map(JsonValue::String)
                        .collect(),
                ),
            ),
            (
                "recommendations",
                JsonValue::Array(
                    self.recommendations
                        .iter()
                        .cloned()
                        .map(JsonValue::String)
                        .collect(),
                ),
            ),
        ])
    }

    pub fn format_human(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "ohmyrust doctor — status: {}",
            self.status.to_uppercase()
        ));
        lines.push(format!(
            "cwd: {} (rust project: {})",
            self.project.cwd.display(),
            self.project.is_rust_project
        ));
        if self.project.mbx.active {
            let mut detail = format!("mbx: active ({})", self.project.mbx.signals.join(", "));
            if let Some(link) = &self.project.mbx.target_symlink {
                detail.push_str(&format!("; ./target -> {link}"));
            }
            lines.push(detail);
        }
        lines.push(String::new());
        lines.push("Core toolchain:".to_owned());
        for (name, info) in &self.core {
            let label = info.version.as_deref().unwrap_or("MISSING");
            lines.push(format!("  - {name}: {label}"));
        }
        lines.push(String::new());
        lines.push("Optional tooling:".to_owned());
        for (group, tools) in &self.tooling {
            let summary: Vec<String> = tools
                .iter()
                .map(|(name, info)| format_optional_tool(name, info))
                .collect();
            lines.push(format!("  - {group}: {}", summary.join(", ")));
        }
        if !self.blocking.is_empty() {
            lines.push(String::new());
            lines.push("BLOCKING:".to_owned());
            for b in &self.blocking {
                lines.push(format!("  ! {b}"));
            }
        }
        if !self.recommendations.is_empty() {
            lines.push(String::new());
            lines.push("Recommendations:".to_owned());
            for r in &self.recommendations {
                lines.push(format!("  * {r}"));
            }
        }
        let cache_mode = if self.project.mbx.active {
            hints::CacheHintMode::MbxActive
        } else {
            hints::CacheHintMode::Default
        };
        let missing_hints = hints::missing_hint_lines(&self.core, &self.tooling, cache_mode);
        if !missing_hints.is_empty() {
            lines.push(String::new());
            lines.push("Install hints (missing tools):".to_owned());
            lines.extend(missing_hints);
        }
        lines.join("\n")
    }
}

const USAGE: &str = "Usage: ohmyrust doctor [--cwd <dir>] [--json]";

pub fn run_cli(args: &[String]) -> i32 {
    let mut cwd_arg: Option<PathBuf> = None;
    let mut mode = OutputMode::Human;
    let mut cur = ArgCursor::new(args);
    while let Some(arg) = cur.next_arg() {
        if arg == "-h" || arg == "--help" {
            println!("{USAGE}");
            return 0;
        } else if arg == "--json" {
            mode = OutputMode::Json;
        } else {
            match required_value(&mut cur, arg, "--cwd") {
                Ok(Some(val)) => {
                    cwd_arg = Some(PathBuf::from(val));
                    continue;
                }
                Ok(None) => {}
                Err(err) => return cli_error(mode, &err),
            }
            return cli_error(mode, &format!("Unexpected argument '{arg}'"));
        }
    }

    let report = run_doctor(cwd_arg.as_deref());
    match mode {
        OutputMode::Json => println!("{}", report.to_json().to_pretty_string()),
        OutputMode::Human => println!("{}", report.format_human()),
    }
    report.exit_code
}

mod hints;
mod probes;

#[cfg(test)]
mod version_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_edition_and_tokio_full_work() {
        let toml = "[package]\nname = \"demo\"\nedition = \"2024\"\n\n[dependencies]\ntokio = { version = \"1\", features = [\"full\"] }\n";
        assert_eq!(extract_edition(toml).as_deref(), Some("2024"));
        assert!(has_tokio_full(toml));
        assert_eq!(
            extract_rustc_wrappers(Some("[build]\nrustc-wrapper = \"kache\"\n")),
            vec!["kache"]
        );
    }

    #[test]
    fn mbx_active_suppresses_superseded_build_cache_degraded_entries() {
        let missing = ToolStatus {
            installed: false,
            version: None,
        };
        let present = ToolStatus {
            installed: true,
            version: Some("mbx 2.5.1".to_owned()),
        };
        let tooling = vec![
            (
                "build_and_cache",
                vec![
                    ("mbx", present),
                    ("kache", missing.clone()),
                    ("sccache", missing.clone()),
                    ("cargo_steward", missing.clone()),
                    ("cargo_gc", missing.clone()),
                    ("lld", missing.clone()),
                ],
            ),
            ("fast_iteration", vec![("bacon", missing)]),
        ];

        let default_degraded = collect_degraded_tools(&tooling, hints::CacheHintMode::Default);
        assert!(default_degraded.contains(&"build_and_cache.kache".to_owned()));
        assert!(default_degraded.contains(&"build_and_cache.sccache".to_owned()));
        assert!(default_degraded.contains(&"build_and_cache.cargo_steward".to_owned()));
        assert!(default_degraded.contains(&"build_and_cache.cargo_gc".to_owned()));

        let mbx_degraded = collect_degraded_tools(&tooling, hints::CacheHintMode::MbxActive);
        assert!(!mbx_degraded.contains(&"build_and_cache.kache".to_owned()));
        assert!(!mbx_degraded.contains(&"build_and_cache.sccache".to_owned()));
        assert!(!mbx_degraded.contains(&"build_and_cache.cargo_steward".to_owned()));
        assert!(!mbx_degraded.contains(&"build_and_cache.cargo_gc".to_owned()));
        assert!(mbx_degraded.contains(&"build_and_cache.lld".to_owned()));
        assert!(mbx_degraded.contains(&"fast_iteration.bacon".to_owned()));
    }
}
