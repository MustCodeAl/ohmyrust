use super::*;

use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn unique_temp_dir(prefix: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "ohmyrust-mbx-{prefix}-{}-{seq}",
        std::process::id(),
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn mise_toml_parser_detects_wrappers_and_rust_option_without_false_positives() {
    assert_eq!(
        inspect_mise_toml("[wrappers.cargo]\ncommand = \"mbx\"\n"),
        MiseMbxMatch::CargoWrapper
    );
    assert_eq!(
        inspect_mise_toml("[wrappers]\ncargo = { command = \"/usr/local/bin/mbx\" }\n"),
        MiseMbxMatch::CargoWrapper
    );
    assert_eq!(
        inspect_mise_toml("[tools]\nrust = { version = \"1.100\", mr_boxington = true }\n"),
        MiseMbxMatch::RustOption
    );
    assert_eq!(
        inspect_mise_toml(
            "[tools]\nrust = { mr_boxington = true }\n[wrappers.cargo]\ncommand = \"mbx\"\n"
        ),
        MiseMbxMatch::Both
    );
    assert_eq!(
        inspect_mise_toml(
            "# [wrappers.cargo]\n# command = \"mbx\"\n[tools]\nrust = { version = \"1.100\", mr_boxington = false }\n"
        ),
        MiseMbxMatch::None
    );
    assert_eq!(
        inspect_mise_toml("[wrappers.cargo]\ncommand = \"sccache\"\n"),
        MiseMbxMatch::None
    );
}

#[test]
fn mbx_target_path_and_wrapper_classification_cover_platforms() {
    assert!(is_mbx_target_path(
        Path::new("/Users/dev/Library/Caches/mbx/targets/v1/9569bb1c"),
        None,
        None
    ));
    assert!(is_mbx_target_path(
        Path::new("/home/dev/.cache/mbx/targets/v1/abcdef"),
        None,
        None
    ));
    assert!(is_mbx_target_path(
        Path::new(r"C:\Users\dev\AppData\Local\mbx\targets\v1\abcdef"),
        None,
        None
    ));
    assert!(is_mbx_target_path(
        Path::new("/custom/cache/v1/abcdef"),
        Some(Path::new("/custom/cache")),
        None
    ));
    assert!(!is_mbx_target_path(
        Path::new("/tmp/shared-target"),
        None,
        None
    ));

    assert!(is_mbx_rustc_wrapper(
        "/Users/dev/Library/Caches/mbx/shims/rust/525cb0/mbx-rustc"
    ));
    assert!(is_mbx_rustc_wrapper(r"C:\mbx\shims\rust\abc\mbx-rustc.exe"));
    assert!(!is_mbx_rustc_wrapper("kache"));
    assert!(!is_mbx_rustc_wrapper("cargo-steward"));
}

#[test]
fn mbx_inspection_handles_clean_active_and_conflict_scenarios() {
    let dir = unique_temp_dir("conflicts");

    // 1. Clean active mbx via MBX_CARGO_SHIM_MODE + mbx-rustc env wrapper: zero conflicts.
    let active_env = MbxEnvSnapshot {
        mbx_shim_mode: Some("1".to_owned()),
        ..MbxEnvSnapshot::default()
    };
    let mbx_wrappers = vec![WrapperSource {
        source: "env:RUSTC_WRAPPER".to_owned(),
        value: "/Users/dev/Library/Caches/mbx/shims/rust/abc/mbx-rustc".to_owned(),
    }];
    let clean = inspect_mbx_with_env(&dir, &mbx_wrappers, None, None, &active_env);
    assert!(clean.active);
    assert!(clean.cargo_shim_active);
    assert!(clean.conflicts.is_empty(), "{:?}", clean.conflicts);

    // 2. Active mbx + cargo-steward wrapper => conflict.
    let steward_wrappers = vec![WrapperSource {
        source: "project:.cargo/config.toml".to_owned(),
        value: "cargo-steward".to_owned(),
    }];
    let steward_conflict = inspect_mbx_with_env(&dir, &steward_wrappers, None, None, &active_env);
    assert!(steward_conflict.active);
    assert_eq!(steward_conflict.conflicts.len(), 1);
    assert!(steward_conflict.conflicts[0].contains("cargo-steward"));

    // 3. Active mbx + manual CARGO_TARGET_DIR => conflict.
    let target_dir_env = MbxEnvSnapshot {
        mbx_shim_mode: Some("1".to_owned()),
        cargo_target_dir: Some("/tmp/shared-target".to_owned()),
        ..MbxEnvSnapshot::default()
    };
    let target_conflict = inspect_mbx_with_env(&dir, &[], None, None, &target_dir_env);
    assert_eq!(target_conflict.conflicts.len(), 1);
    assert!(target_conflict.conflicts[0].contains("CARGO_TARGET_DIR"));

    // 4. Active mbx + [build] target-dir in .cargo/config.toml => conflict.
    let cfg_target = "[build]\ntarget-dir = \"/tmp/shared-target\"\n";
    let cfg_conflict = inspect_mbx_with_env(&dir, &[], Some(cfg_target), None, &active_env);
    assert_eq!(cfg_conflict.conflicts.len(), 1);
    assert!(cfg_conflict.conflicts[0].contains("target-dir"));

    // 5. Inactive mbx + kache => no mbx conflicts.
    let inactive_env = MbxEnvSnapshot::default();
    let kache_wrappers = vec![WrapperSource {
        source: "project:.cargo/config.toml".to_owned(),
        value: "kache".to_owned(),
    }];
    let inactive = inspect_mbx_with_env(&dir, &kache_wrappers, None, None, &inactive_env);
    assert!(!inactive.active);
    assert!(inactive.conflicts.is_empty());

    fs::remove_dir_all(&dir).expect("cleanup temp dir");
}

#[test]
fn parses_mbx_doctor_json_report() {
    let sample = r#"{
        "version": 1,
        "checks": [
            {"severity": "pass", "name": "cache", "detail": "/tmp/mbx is writable"},
            {"severity": "pass", "name": "setup", "detail": "mise Cargo wrapper is active and the fallback shim is current"}
        ],
        "failures": 0,
        "warnings": 0
    }"#;
    let parsed = parse_mbx_doctor_json(sample)
        .expect("parse sample")
        .expect("sample object");
    assert!(parsed.doctor_ok);
    assert!(parsed.setup_active);

    let failing = r#"{"version":1,"checks":[{"severity":"fail","name":"setup","detail":"shim missing"}],"failures":1,"warnings":0}"#;
    let parsed_fail = parse_mbx_doctor_json(failing)
        .expect("parse failing")
        .expect("failing object");
    assert!(!parsed_fail.doctor_ok);
    assert!(!parsed_fail.setup_active);
}

#[cfg(unix)]
#[test]
fn detects_mbx_managed_target_symlink_and_path_cargo_shim() {
    let dir = unique_temp_dir("symlink");
    let managed = dir.join("Caches/mbx/targets/v1/deadbeef");
    fs::create_dir_all(&managed).expect("mkdir managed target");
    std::os::unix::fs::symlink(&managed, dir.join("target")).expect("symlink target");

    let kind = inspect_target_link_with_roots(&dir, None, None);
    assert!(matches!(
        kind,
        TargetKind::MbxManagedSymlink {
            target_exists: true,
            ..
        }
    ));

    let bin_dir = dir.join("shims");
    fs::create_dir_all(&bin_dir).expect("mkdir shims");
    let shim = bin_dir.join("cargo");
    fs::write(&shim, "#!/bin/sh\nMBX_CARGO_SHIM_MODE=1\nexec mbx \"$@\"\n")
        .expect("write cargo shim");
    let env = MbxEnvSnapshot {
        path_var: Some(bin_dir.into_os_string()),
        ..MbxEnvSnapshot::default()
    };
    let inspected = inspect_mbx_with_env(&dir, &[], None, None, &env);
    assert!(inspected.active);
    assert!(inspected.target_symlink_managed);
    assert!(inspected.cargo_shim_active);
    assert!(inspected.conflicts.is_empty());

    fs::remove_dir_all(&dir).expect("cleanup temp dir");
}
