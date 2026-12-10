use std::{env, fs, path::Path, process::Command, time::SystemTime};

#[test]
fn configure_and_restore_in_isolated_profile() {
    let profile = env::temp_dir().join(format!(
        "agyline-test-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let dir = profile.join(".gemini/antigravity-cli");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("settings.json");
    let run = |args: &[&str], success: bool| {
        let out = Command::new(env!("CARGO_BIN_EXE_agyline"))
            .env("HOME", &profile)
            .env("USERPROFILE", &profile)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            out.status.success(),
            success,
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    let backups = || {
        fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension() == Some(Path::new("bak").as_os_str()))
            .collect::<Vec<_>>()
    };
    run(&["--configure"], true);
    let created = fs::read_to_string(&path).unwrap();
    let lines: Vec<_> = created.lines().collect();
    assert_eq!(lines.len(), 10);
    assert_eq!(lines[1], r#"  "statusLine": {"#);
    assert_eq!(lines[5], r#"  "title": {"#);
    for start in [1, 5] {
        assert_eq!(lines[start + 1], r#"    "type": "command","#);
        assert!(lines[start + 2].starts_with(r#"    "command": ""#));
    }
    assert_eq!(lines[4], "  },");
    assert_eq!(lines[8], "  }");
    run(&["--restore", "--new"], true);
    assert_eq!(fs::read_to_string(&path).unwrap(), "{}\n");
    let count = backups().len();
    for invalid in [
        "{",
        r#"{"a":1,"a":2}"#,
        r#"{"\u+123":7}"#,
        r#"{"\uD800":1}"#,
    ] {
        fs::write(&path, invalid).unwrap();
        run(&["--configure", "--replace"], false);
        assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
    }
    let original =
        r#"{"statusLine":{"command":"custom","padding":12},"other":900719925474099312345}"#;
    fs::write(&path, original).unwrap();
    run(&["--configure"], false);
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).unwrap();
    }
    run(&["--configure", "--replace"], true);
    let backup = backups()
        .into_iter()
        .find(|p| fs::read(p).unwrap() == original.as_bytes())
        .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for file in [&path, &backup] {
            assert_eq!(
                fs::metadata(file).unwrap().permissions().mode() & 0o777,
                0o400
            );
        }
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    }
    let installed = fs::read_to_string(&path).unwrap();
    assert!(installed.contains("900719925474099312345") && installed.contains("padding"));
    run(&["--configure"], true);
    assert_eq!(backups().len(), count + 1);
    let edited = installed.replace(r#""type": "command""#, r#""type": "edited""#);
    fs::write(&path, &edited).unwrap();
    run(&["--restore", backup.to_str().unwrap()], false);
    assert_eq!(fs::read_to_string(&path).unwrap(), edited);
    fs::write(&path, installed.replacen('{', "{\"later\":true,", 1)).unwrap();
    run(&["--restore", backup.to_str().unwrap()], true);
    let restored = fs::read_to_string(&path).unwrap();
    assert!(
        restored.contains("\"later\": true")
            && restored.contains("custom")
            && !restored.contains("\"title\"")
    );
    fs::remove_dir_all(profile).unwrap();
}
