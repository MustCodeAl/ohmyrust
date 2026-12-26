//! `mr-boxington` (`mbx`) detection, symlink inspection, and compatibility helpers.

use std::ffi::OsStr;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use crate::fs_util::{home_dir, normalize_path, run_command_with_timeout};
use crate::json::{JsonParseError, JsonValue, parse_json};
use crate::toml_util::strip_toml_quotes;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrapperSource {
    pub source: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetKind {
    Missing,
    RealDir,
    MbxManagedSymlink {
        link_target: PathBuf,
        resolved_target: PathBuf,
        target_exists: bool,
    },
    OtherSymlink {
        link_target: PathBuf,
        resolved_target: PathBuf,
        target_exists: bool,
    },
    OtherFile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MiseMbxMatch {
    None,
    CargoWrapper,
    RustOption,
    Both,
}

impl MiseMbxMatch {
    fn label(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::CargoWrapper => Some("wrappers.cargo"),
            Self::RustOption => Some("mr_boxington=true"),
            Self::Both => Some("wrappers.cargo, mr_boxington=true"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MbxDoctorProbe {
    pub doctor_ok: bool,
    pub setup_active: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct MbxEnvSnapshot {
    pub mbx_shim_mode: Option<String>,
    pub mbx_shim_path: Option<String>,
    pub mbx_cache_dir: Option<PathBuf>,
    pub mbx_target_root: Option<PathBuf>,
    pub cargo_target_dir: Option<String>,
    pub mise_config_file: Option<PathBuf>,
    pub xdg_config_home: Option<PathBuf>,
    pub home_dir: Option<PathBuf>,
    pub path_var: Option<std::ffi::OsString>,
}

impl MbxEnvSnapshot {
    pub(crate) fn from_process() -> Self {
        let non_empty_str = |key: &str| {
            std::env::var(key)
                .ok()
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        let non_empty_path = |key: &str| {
            std::env::var_os(key)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        Self {
            mbx_shim_mode: non_empty_str("MBX_CARGO_SHIM_MODE"),
            mbx_shim_path: non_empty_str("MBX_CARGO_SHIM_PATH"),
            mbx_cache_dir: non_empty_path("MBX_CACHE_DIR"),
            mbx_target_root: non_empty_path("MBX_TARGET_ROOT"),
            cargo_target_dir: non_empty_str("CARGO_TARGET_DIR"),
            mise_config_file: non_empty_path("MISE_CONFIG_FILE"),
            xdg_config_home: non_empty_path("XDG_CONFIG_HOME"),
            home_dir: home_dir(),
            path_var: std::env::var_os("PATH"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MbxInspection {
    pub active: bool,
    pub signals: Vec<String>,
    pub mise_configured: bool,
    pub cargo_shim_active: bool,
    pub target_symlink_managed: bool,
    pub target_symlink: Option<String>,
    pub shared_target_dir: Option<String>,
    pub doctor_ok: Option<bool>,
    pub conflicts: Vec<String>,
}

impl MbxInspection {
    pub(crate) fn apply_doctor_probe(&mut self, probe: MbxDoctorProbe, wrappers: &[WrapperSource]) {
        self.doctor_ok = Some(probe.doctor_ok);
        if probe.setup_active {
            push_unique(&mut self.signals, "mbx:doctor-setup-pass".to_owned());
            self.active = true;
            self.recompute_conflicts(wrappers);
        }
    }

    pub fn to_json(&self) -> JsonValue {
        let opt_str =
            |v: Option<&str>| v.map_or(JsonValue::Null, |s| JsonValue::String(s.to_owned()));
        JsonValue::from_pairs(vec![
            ("active", JsonValue::Bool(self.active)),
            (
                "signals",
                JsonValue::Array(
                    self.signals
                        .iter()
                        .map(|s| JsonValue::String(s.to_owned()))
                        .collect(),
                ),
            ),
            ("mise_configured", JsonValue::Bool(self.mise_configured)),
            ("cargo_shim_active", JsonValue::Bool(self.cargo_shim_active)),
            (
                "target_symlink_managed",
                JsonValue::Bool(self.target_symlink_managed),
            ),
            ("target_symlink", opt_str(self.target_symlink.as_deref())),
            (
                "shared_target_dir",
                opt_str(self.shared_target_dir.as_deref()),
            ),
            (
                "doctor_ok",
                self.doctor_ok.map_or(JsonValue::Null, JsonValue::Bool),
            ),
            (
                "conflicts",
                JsonValue::Array(
                    self.conflicts
                        .iter()
                        .map(|c| JsonValue::String(c.to_owned()))
                        .collect(),
                ),
            ),
        ])
    }

    fn recompute_conflicts(&mut self, wrappers: &[WrapperSource]) {
        self.conflicts.clear();
        if !self.active {
            return;
        }
        let mut steward_sources = Vec::new();
        let mut other_sources = Vec::new();
        for w in wrappers {
            if is_mbx_rustc_wrapper(&w.value) {
                continue;
            }
            let stem = executable_stem(&w.value);
            let entry = format!("{}={}", w.source, w.value);
            if stem.contains("steward") {
                steward_sources.push(entry);
            } else {
                other_sources.push(entry);
            }
        }
        if !steward_sources.is_empty() {
            self.conflicts.push(format!(
                "mr-boxington (mbx) conflicts with cargo-steward ({}): both wrap Cargo and manage target directories. Keep mbx (run 'ohmyrust fix --apply --resolve-wrapper mbx' and unset RUSTC_WRAPPER) or disable mbx.",
                steward_sources.join(", ")
            ));
        }
        if !other_sources.is_empty() {
            self.conflicts.push(format!(
                "mr-boxington (mbx) conflicts with RUSTC_WRAPPER ({}): mbx manages its own rustc shim and does not stack with external wrappers. Run 'ohmyrust fix --apply --resolve-wrapper mbx' (and unset RUSTC_WRAPPER) or disable mbx.",
                other_sources.join(", ")
            ));
        }
        if let Some(shared_dir) = &self.shared_target_dir {
            self.conflicts.push(format!(
                "mr-boxington (mbx) conflicts with manual target-dir ({shared_dir}): unset CARGO_TARGET_DIR and remove [build] target-dir so mbx can manage symlinked ./target directories without lock contention."
            ));
        }
    }
}

pub(crate) fn is_superseded_by_mbx(tool_name: &str) -> bool {
    matches!(
        tool_name,
        "kache" | "sccache" | "cargo_steward" | "cargo_gc"
    )
}

#[cfg(windows)]
fn is_reparse_point(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    meta.file_attributes() & 0x0400 != 0
}

#[cfg(not(windows))]
fn is_reparse_point(_: &fs::Metadata) -> bool {
    false
}

pub fn inspect_target_link(cwd: &Path) -> TargetKind {
    let cache_dir = std::env::var_os("MBX_CACHE_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    let target_root = std::env::var_os("MBX_TARGET_ROOT")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    inspect_target_link_with_roots(cwd, cache_dir.as_deref(), target_root.as_deref())
}

pub(crate) fn inspect_target_link_with_roots(
    cwd: &Path,
    mbx_cache_dir: Option<&Path>,
    mbx_target_root: Option<&Path>,
) -> TargetKind {
    let target_dir = cwd.join("target");
    let Ok(meta) = fs::symlink_metadata(&target_dir) else {
        return TargetKind::Missing;
    };
    if meta.file_type().is_symlink() || is_reparse_point(&meta) {
        let Ok(link_target) = fs::read_link(&target_dir) else {
            let target_exists = fs::metadata(&target_dir).is_ok_and(|m| m.is_dir());
            return TargetKind::OtherSymlink {
                link_target: target_dir.to_path_buf(),
                resolved_target: target_dir,
                target_exists,
            };
        };
        let resolved_target = if link_target.is_relative() {
            normalize_path(&cwd.join(&link_target))
        } else {
            normalize_path(&link_target)
        };
        let target_exists = fs::metadata(&resolved_target).is_ok_and(|m| m.is_dir());
        if is_mbx_target_path(&resolved_target, mbx_cache_dir, mbx_target_root)
            || is_mbx_target_path(&link_target, mbx_cache_dir, mbx_target_root)
        {
            TargetKind::MbxManagedSymlink {
                link_target,
                resolved_target,
                target_exists,
            }
        } else {
            TargetKind::OtherSymlink {
                link_target,
                resolved_target,
                target_exists,
            }
        }
    } else if meta.is_dir() {
        TargetKind::RealDir
    } else {
        TargetKind::OtherFile
    }
}

fn lowercase_segments(path: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for comp in path.components() {
        if let Component::Normal(part) = comp {
            let text = part.to_string_lossy();
            for sub in text.split(['/', '\\']) {
                if !sub.is_empty() {
                    out.push(sub.to_ascii_lowercase());
                }
            }
        }
    }
    out
}

fn path_starts_with_root(path: &Path, root: &Path) -> bool {
    let norm_path = normalize_path(path);
    let norm_root = normalize_path(root);
    if norm_path.starts_with(&norm_root) {
        return true;
    }
    let path_segs = lowercase_segments(&norm_path);
    let root_segs = lowercase_segments(&norm_root);
    !root_segs.is_empty()
        && path_segs.len() >= root_segs.len()
        && path_segs[..root_segs.len()] == root_segs[..]
}

pub(crate) fn is_mbx_target_path(
    path: &Path,
    mbx_cache_dir: Option<&Path>,
    mbx_target_root: Option<&Path>,
) -> bool {
    if mbx_target_root.is_some_and(|root| path_starts_with_root(path, root)) {
        return true;
    }
    if mbx_cache_dir.is_some_and(|cache| path_starts_with_root(path, cache)) {
        return true;
    }
    let segments = lowercase_segments(path);
    for (idx, seg) in segments.iter().enumerate() {
        if seg == "mbx" || seg == "mr-boxington" {
            if segments[idx + 1..].iter().any(|s| s == "targets") {
                return true;
            }
            if idx > 0
                && matches!(
                    segments[idx - 1].as_str(),
                    "caches" | ".cache" | "cache" | "local"
                )
            {
                return true;
            }
        }
    }
    false
}

fn executable_stem(value: &str) -> String {
    let trimmed = value.trim();
    let file_name = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    let lower = file_name.to_ascii_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_owned()
}

pub(crate) fn is_mbx_command(value: &str) -> bool {
    let stem = executable_stem(value);
    matches!(stem.as_str(), "mbx" | "mr-boxington")
}

pub(crate) fn is_mbx_rustc_wrapper(value: &str) -> bool {
    let stem = executable_stem(value);
    if matches!(stem.as_str(), "mbx" | "mbx-rustc" | "mr-boxington")
        || stem.starts_with("mbx-rustc")
    {
        return true;
    }
    let normalized = value.replace('\\', "/").to_ascii_lowercase();
    normalized.contains("/mbx/shims/")
}

fn is_truthy_env(val: &str) -> bool {
    let lower = val.trim().to_ascii_lowercase();
    !lower.is_empty() && !matches!(lower.as_str(), "0" | "false" | "no" | "off")
}

fn is_mbx_cargo_shim_file(path: &Path) -> bool {
    let segments = lowercase_segments(path);
    if segments.len() >= 3 {
        let tail = &segments[segments.len() - 3..];
        if (tail[0] == "mbx" || tail[0] == "mr-boxington")
            && tail[1] == "bin"
            && matches!(tail[2].as_str(), "cargo" | "cargo.exe" | "cargo.cmd")
        {
            return true;
        }
    }
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() > 8192 {
        return false;
    }
    fs::read_to_string(path)
        .is_ok_and(|raw| raw.contains("MBX_CARGO_SHIM_MODE") || raw.contains("mbx cargo shim"))
}

fn detect_path_mbx_cargo_shim(path_var: Option<&OsStr>) -> Option<PathBuf> {
    let path_var = path_var?;
    #[cfg(windows)]
    let names: &[&str] = &["cargo.exe", "cargo.cmd", "cargo"];
    #[cfg(not(windows))]
    let names: &[&str] = &["cargo"];

    for dir in std::env::split_paths(path_var) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return is_mbx_cargo_shim_file(&candidate).then_some(candidate);
            }
        }
    }
    None
}

fn strip_toml_comment(line: &str) -> &str {
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if in_double {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_double = false;
            }
        } else if in_single {
            if ch == '\'' {
                in_single = false;
            }
        } else if ch == '"' {
            in_double = true;
        } else if ch == '\'' {
            in_single = true;
        } else if ch == '#' {
            return &line[..idx];
        }
    }
    line
}

fn extract_first_command_value(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    if let Some(val) = strip_toml_quotes(trimmed) {
        return Some(val);
    }
    if let Some(inner) = trimmed.strip_prefix('[') {
        return strip_toml_quotes(inner.trim_start());
    }
    None
}

fn is_ident_boundary(ch: Option<char>) -> bool {
    ch.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
}

fn has_unquoted_bool_true(line: &str, key: &str) -> bool {
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if in_double {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_double = false;
            }
            continue;
        }
        if in_single {
            if ch == '\'' {
                in_single = false;
            }
            continue;
        }
        if ch == '"' {
            in_double = true;
            continue;
        }
        if ch == '\'' {
            in_single = true;
            continue;
        }
        if line[idx..].starts_with(key) {
            let prev = line[..idx].chars().next_back();
            let after_key = &line[idx + key.len()..];
            let next = after_key.chars().next();
            if is_ident_boundary(prev) && is_ident_boundary(next) {
                let after_ws = after_key.trim_start();
                if let Some(after_eq) = after_ws.strip_prefix('=') {
                    let val = after_eq.trim_start();
                    if let Some(rest) = val.strip_prefix("true")
                        && is_ident_boundary(rest.chars().next())
                    {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn inline_table_command_is_mbx(table: &str) -> bool {
    let trimmed = table.trim();
    let Some(inner) = trimmed.strip_prefix('{') else {
        return false;
    };
    let inner = inner.strip_suffix('}').unwrap_or(inner);
    for field in inner.split(',') {
        let field = field.trim();
        if let Some(rest) = field.strip_prefix("command")
            && let Some(after_eq) = rest.trim_start().strip_prefix('=')
            && let Some(cmd) = extract_first_command_value(after_eq)
            && is_mbx_command(cmd)
        {
            return true;
        }
    }
    false
}

pub(crate) fn inspect_mise_toml(content: &str) -> MiseMbxMatch {
    let mut section = String::new();
    let mut has_wrapper = false;
    let mut has_rust_opt = false;

    for raw_line in content.lines() {
        let line = strip_toml_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(header) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = header.trim().to_owned();
            continue;
        }
        if has_unquoted_bool_true(line, "mr_boxington") {
            has_rust_opt = true;
        }
        let is_wrappers_cargo = matches!(
            section.as_str(),
            "wrappers.cargo" | "wrappers.'cargo'" | "wrappers.\"cargo\""
        );
        if is_wrappers_cargo
            && let Some(rest) = line.strip_prefix("command")
            && is_ident_boundary(rest.chars().next())
            && let Some(after_eq) = rest.trim_start().strip_prefix('=')
            && let Some(cmd) = extract_first_command_value(after_eq)
            && is_mbx_command(cmd)
        {
            has_wrapper = true;
        }
        if section == "wrappers"
            && let Some(rest) = line.strip_prefix("cargo")
            && is_ident_boundary(rest.chars().next())
            && let Some(after_eq) = rest.trim_start().strip_prefix('=')
        {
            let val = after_eq.trim();
            if extract_first_command_value(val).is_some_and(is_mbx_command)
                || inline_table_command_is_mbx(val)
            {
                has_wrapper = true;
            }
        }
    }

    match (has_wrapper, has_rust_opt) {
        (true, true) => MiseMbxMatch::Both,
        (true, false) => MiseMbxMatch::CargoWrapper,
        (false, true) => MiseMbxMatch::RustOption,
        (false, false) => MiseMbxMatch::None,
    }
}

pub(crate) fn extract_cargo_target_dir(toml_text: Option<&str>) -> Option<String> {
    let text = toml_text?;
    let mut in_build = false;
    for raw_line in text.lines() {
        let line = strip_toml_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(header) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            in_build = header.trim() == "build";
            continue;
        }
        if in_build
            && let Some(rest) = line.strip_prefix("target-dir")
            && is_ident_boundary(rest.chars().next())
            && let Some(after_eq) = rest.trim_start().strip_prefix('=')
            && let Some(val) = strip_toml_quotes(after_eq)
            && !val.trim().is_empty()
        {
            return Some(val.to_owned());
        }
    }
    None
}

pub(crate) fn parse_mbx_doctor_json(raw: &str) -> Result<Option<MbxDoctorProbe>, JsonParseError> {
    let val = parse_json(raw)?;
    let Some(obj) = val.as_object() else {
        return Ok(None);
    };
    let failures = obj
        .get("failures")
        .and_then(|v| match v {
            JsonValue::Integer(n) => Some(*n),
            _ => None,
        })
        .unwrap_or(0);
    let setup_active = obj
        .get("checks")
        .and_then(|v| match v {
            JsonValue::Array(items) => Some(items),
            _ => None,
        })
        .is_some_and(|checks| {
            checks.iter().any(|item| {
                let Some(check) = item.as_object() else {
                    return false;
                };
                let is_setup = check.get("name").and_then(JsonValue::as_str) == Some("setup");
                let is_pass = check.get("severity").and_then(JsonValue::as_str) == Some("pass");
                let detail = check
                    .get("detail")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .to_ascii_lowercase();
                is_setup
                    && is_pass
                    && (detail.contains("active")
                        || detail.contains("shim")
                        || detail.contains("mise cargo wrapper"))
            })
        });
    Ok(Some(MbxDoctorProbe {
        doctor_ok: failures == 0,
        setup_active,
    }))
}

pub(crate) fn probe_mbx_doctor(cwd: &Path) -> Option<MbxDoctorProbe> {
    let res = match run_command_with_timeout(
        "mbx",
        &["doctor", "--json"],
        Some(cwd),
        Duration::from_secs(4),
    ) {
        Ok(r) => r,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return None,
        Err(_) => {
            return Some(MbxDoctorProbe {
                doctor_ok: false,
                setup_active: false,
            });
        }
    };
    if res.timed_out {
        return None;
    }
    match parse_mbx_doctor_json(&res.stdout) {
        Ok(Some(mut parsed)) => {
            parsed.doctor_ok = parsed.doctor_ok && res.exit_code == 0;
            Some(parsed)
        }
        Ok(None) | Err(_) => Some(MbxDoctorProbe {
            doctor_ok: res.exit_code == 0,
            setup_active: false,
        }),
    }
}

fn push_unique(items: &mut Vec<String>, item: String) {
    if !items.contains(&item) {
        items.push(item);
    }
}

pub(crate) fn inspect_mbx(
    cwd: &Path,
    wrappers: &[WrapperSource],
    project_cargo_config: Option<&str>,
    home_cargo_config: Option<&str>,
) -> MbxInspection {
    let env = MbxEnvSnapshot::from_process();
    inspect_mbx_with_env(cwd, wrappers, project_cargo_config, home_cargo_config, &env)
}

pub(crate) fn inspect_mbx_with_env(
    cwd: &Path,
    wrappers: &[WrapperSource],
    project_cargo_config: Option<&str>,
    home_cargo_config: Option<&str>,
    env: &MbxEnvSnapshot,
) -> MbxInspection {
    let mut signals = Vec::new();
    let mut mise_configured = false;
    let mut cargo_shim_active = false;

    if env.mbx_shim_mode.as_deref().is_some_and(is_truthy_env) {
        cargo_shim_active = true;
        push_unique(&mut signals, "env:MBX_CARGO_SHIM_MODE".to_owned());
    }
    if env.mbx_shim_path.is_some() {
        cargo_shim_active = true;
        push_unique(&mut signals, "env:MBX_CARGO_SHIM_PATH".to_owned());
    }
    for w in wrappers {
        if is_mbx_rustc_wrapper(&w.value) {
            cargo_shim_active = true;
            push_unique(&mut signals, format!("{} (mbx-rustc)", w.source));
        }
    }
    if detect_path_mbx_cargo_shim(env.path_var.as_deref()).is_some() {
        cargo_shim_active = true;
        push_unique(&mut signals, "path:mbx-cargo-shim".to_owned());
    }

    let mut mise_candidates: Vec<(String, PathBuf)> = vec![
        ("project:mise.toml".to_owned(), cwd.join("mise.toml")),
        ("project:.mise.toml".to_owned(), cwd.join(".mise.toml")),
        (
            "project:mise.local.toml".to_owned(),
            cwd.join("mise.local.toml"),
        ),
        (
            "project:.mise.local.toml".to_owned(),
            cwd.join(".mise.local.toml"),
        ),
    ];
    if let Some(explicit) = &env.mise_config_file {
        mise_candidates.push(("env:MISE_CONFIG_FILE".to_owned(), explicit.to_path_buf()));
    }
    if let Some(xdg) = &env.xdg_config_home {
        mise_candidates.push((
            "home:$XDG_CONFIG_HOME/mise/config.toml".to_owned(),
            xdg.join("mise").join("config.toml"),
        ));
    } else if let Some(home) = &env.home_dir {
        mise_candidates.push((
            "home:~/.config/mise/config.toml".to_owned(),
            home.join(".config").join("mise").join("config.toml"),
        ));
    }
    for (source, path) in mise_candidates {
        if let Ok(content) = fs::read_to_string(&path)
            && let Some(label) = inspect_mise_toml(&content).label()
        {
            mise_configured = true;
            push_unique(&mut signals, format!("{source} ({label})"));
        }
    }

    let (target_symlink_managed, target_symlink) = match inspect_target_link_with_roots(
        cwd,
        env.mbx_cache_dir.as_deref(),
        env.mbx_target_root.as_deref(),
    ) {
        TargetKind::MbxManagedSymlink { link_target, .. } => {
            push_unique(&mut signals, "target:mbx-managed-symlink".to_owned());
            (true, Some(link_target.to_string_lossy().into_owned()))
        }
        _ => (false, None),
    };

    let raw_shared_target = env
        .cargo_target_dir
        .as_deref()
        .map(|v| ("env:CARGO_TARGET_DIR", v.to_owned()))
        .or_else(|| {
            extract_cargo_target_dir(project_cargo_config)
                .map(|v| ("project:.cargo/config.toml", v))
        })
        .or_else(|| {
            extract_cargo_target_dir(home_cargo_config).map(|v| ("home:~/.cargo/config.toml", v))
        });
    let shared_target_dir = raw_shared_target.and_then(|(src, val)| {
        let candidate = Path::new(&val);
        if is_mbx_target_path(
            candidate,
            env.mbx_cache_dir.as_deref(),
            env.mbx_target_root.as_deref(),
        ) {
            None
        } else {
            Some(format!("{src}={val}"))
        }
    });

    let active = !signals.is_empty();
    let mut inspection = MbxInspection {
        active,
        signals,
        mise_configured,
        cargo_shim_active,
        target_symlink_managed,
        target_symlink,
        shared_target_dir,
        doctor_ok: None,
        conflicts: Vec::new(),
    };
    inspection.recompute_conflicts(wrappers);
    inspection
}

#[cfg(test)]
mod tests;
