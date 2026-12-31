use super::*;

#[test]
fn hides_local_only_when_supported_enabled_running_verified_and_sandbox_only() {
    let mut m = SandboxModel { supported: true, ..SandboxModel::default() };
    assert!(!m.hides_local());
    assert!(!m.is_expanded());
    m.config.enabled = true;
    assert!(m.is_expanded());
    assert!(!m.hides_local());
    m.visibility = HostVisibility::SandboxOnly;
    assert!(!m.hides_local());
    m.phase = SandboxPhase::Running;
    m.verified_id = Some(MachineId::new("2222222222222222"));
    assert!(!m.hides_local(), "cached verified_id alone must not hide local without live_verified_id");
    m.live_verified_id = Some(MachineId::new("2222222222222222"));
    assert!(m.hides_local());
    m.config.enabled = false;
    assert!(!m.hides_local());
}

#[test]
fn migrates_legacy_visibility_and_reads_persisted_identity_for_immediate_guardrails() {
    let root = std::env::temp_dir().join(format!("yori-app-sb-mig-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = crate::paths::Paths {
        yori_home: root.join("home"),
        app_home: root.join("app"),
        config: root.join("cfg"),
        home: Some(root.clone()),
    };
    std::fs::create_dir_all(&paths.config).unwrap();
    std::fs::create_dir_all(paths.app_home.join("sandbox/default")).unwrap();
    std::fs::write(paths.config.join("sandbox.toml"), "visibility = \"sandbox_only\"\n").unwrap();
    std::fs::write(
        paths.app_home.join("sandbox/default/state.json"),
        r#"{"fingerprint":"0123456789abcdef","public_key":"test"}"#,
    )
    .unwrap();

    // Pre-Phase-1 layout (saved_visibility: None, saved_id: None) migrates both.
    let m = SandboxModel::load_initial_from(None, None, &paths);
    assert_eq!(m.visibility, HostVisibility::SandboxOnly);
    assert!(m.visibility_explicit);
    assert_eq!(m.verified_id, Some(MachineId::new("0123456789abcdef")));

    // Explicit "both" in layout.json is never overridden by legacy sandbox.toml.
    let explicit_both = SandboxModel::load_initial_from(Some(&OrUnknown::Known(HostVisibility::Both)), None, &paths);
    assert_eq!(explicit_both.visibility, HostVisibility::Both);
    assert!(explicit_both.visibility_explicit);

    // Unknown future value is NOT replaced by legacy sandbox.toml and stays
    // non-explicit so `carry_window` preserves it verbatim across saves.
    let unknown_vis = SandboxModel::load_initial_from(Some(&OrUnknown::Unknown("future_mode".into())), None, &paths);
    assert_eq!(unknown_vis.visibility, HostVisibility::Both);
    assert!(!unknown_vis.visibility_explicit);

    // Daemon-private active.json is NOT parsed directly by yori-app; legacy
    // app-owned state.json remains the only startup fallback when layout.json
    // has not cached a verified ID yet.
    std::fs::create_dir_all(paths.yori_home.join("sandbox/instances/default/gen-2")).unwrap();
    std::fs::write(paths.yori_home.join("sandbox/instances/default/active.json"), r#"{"active_generation":2}"#)
        .unwrap();
    std::fs::write(
        paths.yori_home.join("sandbox/instances/default/gen-2/identity.json"),
        r#"{"generation":2,"fingerprint":"fedcba9876543210","public_key":"test"}"#,
    )
    .unwrap();
    let from_legacy_only = SandboxModel::load_initial_from(Some(&OrUnknown::Known(HostVisibility::Both)), None, &paths);
    assert_eq!(from_legacy_only.verified_id, Some(MachineId::new("0123456789abcdef")));

    // Explicit empty saved_id ("") marks an authoritative cleared sandbox and
    // must NOT re-import the old legacy state.json fingerprint.
    let cleared = SandboxModel::load_initial_from(Some(&OrUnknown::Known(HostVisibility::Both)), Some(""), &paths);
    assert_eq!(cleared.verified_id, None);
    assert!(cleared.id_authoritative);

    let _ = std::fs::remove_dir_all(&root);
}
