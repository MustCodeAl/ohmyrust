use std::fs;
use std::path::Path;

use crate::cli::ApplyMode;
use crate::fs_util::atomic_write;
use crate::mbx::{extract_cargo_target_dir, is_mbx_rustc_wrapper};

use super::FixStep;

const VALID_WRAPPERS: &[&str] = &["kache", "sccache", "cargo-steward", "mbx"];

fn is_rustc_wrapper_line(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed
        .strip_prefix("rustc-wrapper")
        .is_some_and(|after| after.trim_start().starts_with('='))
}

fn strip_rustc_wrapper_lines(existing: &str) -> (String, usize) {
    let mut kept: Vec<&str> = Vec::new();
    let mut removed = 0_usize;
    let mut removed_in_build = false;
    let mut in_build = false;

    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_build = trimmed == "[build]";
        }
        if is_rustc_wrapper_line(line) {
            removed += 1;
            if in_build {
                removed_in_build = true;
            }
            continue;
        }
        kept.push(line);
    }

    if removed == 0 {
        return (existing.to_owned(), 0);
    }

    if removed_in_build {
        kept = prune_empty_build_headers(&kept);
    }

    let trimmed_end: Vec<&str> = kept
        .into_iter()
        .rev()
        .skip_while(|l| l.trim().is_empty())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    if trimmed_end.is_empty() {
        (String::new(), removed)
    } else {
        (format!("{}\n", trimmed_end.join("\n")), removed)
    }
}

fn prune_empty_build_headers<'a>(lines: &[&'a str]) -> Vec<&'a str> {
    let mut out = Vec::with_capacity(lines.len());
    let mut idx = 0;
    while idx < lines.len() {
        if lines[idx].trim() == "[build]" {
            let mut next = idx + 1;
            while next < lines.len() && lines[next].trim().is_empty() {
                next += 1;
            }
            let section_is_empty = next >= lines.len() || lines[next].trim().starts_with('[');
            if section_is_empty {
                idx = next;
                continue;
            }
        }
        out.push(lines[idx]);
        idx += 1;
    }
    out
}

fn mbx_extra_notes(config_text: &str) -> String {
    let mut notes = Vec::new();
    if let Some(target_dir) = extract_cargo_target_dir(Some(config_text)) {
        notes.push(format!(
            "Note: [build] target-dir = \"{target_dir}\" is still set in .cargo/config.toml; remove it to let mbx manage symlinked ./target."
        ));
    }
    if let Ok(env_w) = std::env::var("RUSTC_WRAPPER")
        && !env_w.trim().is_empty()
        && !is_mbx_rustc_wrapper(&env_w)
    {
        notes.push(format!(
            "Note: env RUSTC_WRAPPER={env_w} is still set in this shell; unset it."
        ));
    }
    if notes.is_empty() {
        String::new()
    } else {
        format!(" {}", notes.join(" "))
    }
}

fn resolve_for_mbx(cwd: &Path, apply: ApplyMode) -> FixStep {
    let config_path = cwd.join(".cargo").join("config.toml");
    let existing = match fs::read_to_string(&config_path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let extra = mbx_extra_notes("");
            return FixStep {
                name: "resolve_wrapper".to_owned(),
                status: if apply == ApplyMode::Apply {
                    "pass"
                } else {
                    "dry_run"
                }
                .to_owned(),
                detail: format!(
                    "No .cargo/config.toml rustc-wrapper to clear for mr-boxington (mbx); ensure 'mbx setup' or mise mr_boxington = true is active.{extra}"
                ),
            };
        }
        Err(e) => {
            return FixStep {
                name: "resolve_wrapper".to_owned(),
                status: "fail".to_owned(),
                detail: format!("Failed to read {}: {e}", config_path.display()),
            };
        }
    };

    let (updated, removed) = strip_rustc_wrapper_lines(&existing);
    let extra = mbx_extra_notes(&updated);
    if removed == 0 {
        return FixStep {
            name: "resolve_wrapper".to_owned(),
            status: if apply == ApplyMode::Apply {
                "pass"
            } else {
                "dry_run"
            }
            .to_owned(),
            detail: format!(
                ".cargo/config.toml has no rustc-wrapper configured for mr-boxington (mbx); ensure 'mbx setup' or mise mr_boxington = true is active.{extra}"
            ),
        };
    }

    if apply == ApplyMode::Apply {
        if let Err(e) = atomic_write(&config_path, updated.as_bytes()) {
            return FixStep {
                name: "resolve_wrapper".to_owned(),
                status: "fail".to_owned(),
                detail: e.to_string(),
            };
        }
        FixStep {
            name: "resolve_wrapper".to_owned(),
            status: "pass".to_owned(),
            detail: format!(
                "Removed rustc-wrapper from .cargo/config.toml for mr-boxington (mbx); ensure 'mbx setup' or mise mr_boxington = true is active.{extra}"
            ),
        }
    } else {
        FixStep {
            name: "resolve_wrapper".to_owned(),
            status: "dry_run".to_owned(),
            detail: format!(
                "Would remove rustc-wrapper from .cargo/config.toml for mr-boxington (mbx); ensure 'mbx setup' or mise mr_boxington = true is active.{extra}"
            ),
        }
    }
}

pub(super) fn apply_wrapper_resolution(cwd: &Path, wrapper: &str, apply: ApplyMode) -> FixStep {
    if !VALID_WRAPPERS.contains(&wrapper) {
        return FixStep {
            name: "resolve_wrapper".to_owned(),
            status: "fail".to_owned(),
            detail: format!(
                "Invalid wrapper '{wrapper}'. Valid: {}",
                VALID_WRAPPERS.join(", ")
            ),
        };
    }
    if wrapper == "mbx" {
        return resolve_for_mbx(cwd, apply);
    }

    let config_path = cwd.join(".cargo").join("config.toml");
    let existing = match fs::read_to_string(&config_path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => {
            return FixStep {
                name: "resolve_wrapper".to_owned(),
                status: "fail".to_owned(),
                detail: format!("Failed to read {}: {e}", config_path.display()),
            };
        }
    };
    let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
    let mut replaced = false;
    for line in &mut lines {
        if is_rustc_wrapper_line(line) {
            *line = format!("rustc-wrapper = \"{wrapper}\"");
            replaced = true;
        }
    }
    if !replaced {
        let entry = format!("rustc-wrapper = \"{wrapper}\"");
        if let Some(build_idx) = lines.iter().position(|l| l.trim() == "[build]") {
            lines.insert(build_idx + 1, entry);
        } else {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push("[build]".to_owned());
            lines.push(entry);
        }
    }
    let updated = format!("{}\n", lines.join("\n"));
    if apply == ApplyMode::Apply {
        if let Some(parent) = config_path.parent()
            && let Err(e) = fs::create_dir_all(parent)
        {
            return FixStep {
                name: "resolve_wrapper".to_owned(),
                status: "fail".to_owned(),
                detail: e.to_string(),
            };
        }
        if let Err(e) = atomic_write(&config_path, updated.as_bytes()) {
            return FixStep {
                name: "resolve_wrapper".to_owned(),
                status: "fail".to_owned(),
                detail: e.to_string(),
            };
        }
        FixStep {
            name: "resolve_wrapper".to_owned(),
            status: "pass".to_owned(),
            detail: format!("Set rustc-wrapper = \"{wrapper}\" in .cargo/config.toml."),
        }
    } else {
        FixStep {
            name: "resolve_wrapper".to_owned(),
            status: "dry_run".to_owned(),
            detail: format!("Would set rustc-wrapper = \"{wrapper}\" in .cargo/config.toml."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

    fn unique_temp_dir(prefix: &str) -> PathBuf {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "ohmyrust-fix-wrapper-{prefix}-{}-{seq}",
            std::process::id(),
        ));
        fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    #[test]
    fn resolve_wrapper_mbx_removes_rustc_wrapper_and_preserves_other_settings() {
        let dir = unique_temp_dir("preserve");
        fs::create_dir_all(dir.join(".cargo")).expect("mkdir .cargo");
        let cfg_path = dir.join(".cargo/config.toml");
        fs::write(
            &cfg_path,
            "[build]\nrustc-wrapper = \"cargo-steward\"\njobs = 4\n\n[net]\nretry = 2\n",
        )
        .expect("write config");

        let dry = apply_wrapper_resolution(&dir, "mbx", ApplyMode::DryRun);
        assert_eq!(dry.status, "dry_run");
        assert!(dry.detail.contains("Would remove rustc-wrapper"));
        assert!(
            fs::read_to_string(&cfg_path)
                .expect("read after dry-run")
                .contains("cargo-steward")
        );

        let applied = apply_wrapper_resolution(&dir, "mbx", ApplyMode::Apply);
        assert_eq!(applied.status, "pass");
        let after = fs::read_to_string(&cfg_path).expect("read after apply");
        assert!(!after.contains("rustc-wrapper"));
        assert!(after.contains("[build]"));
        assert!(after.contains("jobs = 4"));
        assert!(after.contains("[net]"));
        assert!(after.contains("retry = 2"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_wrapper_mbx_prunes_now_empty_build_section() {
        let (updated, removed) =
            strip_rustc_wrapper_lines("[build]\nrustc-wrapper = \"kache\"\n\n[net]\nretry = 2\n");
        assert_eq!(removed, 1);
        assert!(!updated.contains("[build]"));
        assert!(!updated.contains("rustc-wrapper"));
        assert!(updated.contains("[net]\nretry = 2"));
    }

    #[test]
    fn resolve_wrapper_keeps_existing_kache_and_rejects_unknown() {
        let dir = unique_temp_dir("kache");
        let step = apply_wrapper_resolution(&dir, "kache", ApplyMode::Apply);
        assert_eq!(step.status, "pass");
        let cfg = fs::read_to_string(dir.join(".cargo/config.toml")).expect("read config");
        assert!(cfg.contains("rustc-wrapper = \"kache\""));

        let bad = apply_wrapper_resolution(&dir, "bogus", ApplyMode::DryRun);
        assert_eq!(bad.status, "fail");
        assert!(bad.detail.contains("mbx"));

        let _ = fs::remove_dir_all(&dir);
    }
}
