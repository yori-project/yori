use super::*;

fn scratch_paths(root: &Path) -> SandboxPaths {
    let yori_home = root.join("yori-home");
    let app_home = root.join("app-home");
    let config_home = root.join("config-home");
    let user_home = root.join("user-home");
    for d in [&yori_home, &app_home, &config_home, &user_home] {
        fs::create_dir_all(d).unwrap();
    }
    SandboxPaths { yori_home, app_home, config_home, user_home: Some(user_home) }
}

#[test]
fn parse_defaults_and_fails_closed_on_unknown_or_wrong_type_network() {
    let (cfg, problems) = SandboxConfig::parse("enabled = true\nnetwork = \"wildcard\"\n");
    assert!(cfg.enabled);
    assert_eq!(cfg.network, NetworkMode::Offline);
    assert_eq!(problems.len(), 1);

    let (wrong_type, problems2) = SandboxConfig::parse("enabled = true\nnetwork = false\n");
    assert_eq!(wrong_type.network, NetworkMode::Offline);
    assert_eq!(problems2.len(), 1);

    let (broken, problems3) = SandboxConfig::parse("not = [valid toml");
    assert_eq!(broken.network, NetworkMode::Offline);
    assert_eq!(problems3.len(), 1);
}

#[test]
fn round_trip_save_and_load() {
    let root = std::env::temp_dir().join(format!("yori-sb-cfg-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let paths = scratch_paths(&root);
    let proj = root.join("user-home/projects/alpha");
    fs::create_dir_all(&proj).unwrap();

    let mut cfg = SandboxConfig {
        enabled: true,
        visibility: HostVisibility::SandboxOnly,
        network: NetworkMode::Internet,
        cpus: 6,
        memory_mib: 6144,
        ..SandboxConfig::default()
    };
    let added = cfg.add_mount(proj.clone(), &paths).unwrap();
    assert_eq!(added.guest_name, "alpha");
    cfg.save(&paths.config_file()).unwrap();

    let (loaded, problems) = SandboxConfig::load(&paths.config_file());
    assert!(problems.is_empty());
    assert_eq!(loaded, cfg);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn rejects_sensitive_mounts_and_clone_sources() {
    let root = std::env::temp_dir().join(format!("yori-sb-sens-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let paths = scratch_paths(&root);
    let mut cfg = SandboxConfig::default();

    for bad in [
        PathBuf::from("/"),
        paths.user_home.clone().unwrap(),
        paths.yori_home.clone(),
        paths.app_home.clone(),
        paths.config_home.clone(),
    ] {
        assert!(cfg.add_mount(bad.clone(), &paths).is_err());
        assert!(validate_clone_source(&bad, &paths, None).is_err());
    }
    let ok_proj = root.join("user-home/projects/safe-repo");
    fs::create_dir_all(&ok_proj).unwrap();
    assert_eq!(validate_clone_source(&ok_proj, &paths, None).unwrap(), "safe-repo");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn unreadable_or_non_utf8_config_fails_closed_to_offline() {
    let root = std::env::temp_dir().join(format!("yori-sb-badutf8-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let cfg_path = root.join(SANDBOX_CONFIG_FILE);
    fs::write(&cfg_path, [0xFF, 0xFE, 0x00, 0x80]).unwrap();
    let (loaded, problems) = SandboxConfig::load(&cfg_path);
    assert_eq!(loaded.network, NetworkMode::Offline);
    assert!(!problems.is_empty());
    let _ = fs::remove_dir_all(&root);
}
