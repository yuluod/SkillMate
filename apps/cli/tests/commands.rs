use std::process::Command;

#[test]
fn help_and_invalid_options_use_separate_streams() {
    let help = Command::new(env!("CARGO_BIN_EXE_smcli"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(help.status.success());
    assert!(help.stderr.is_empty());
    let usage = String::from_utf8(help.stdout).unwrap();
    assert_eq!(usage.matches("  smcli ").count(), 13);
    let invalid = Command::new(env!("CARGO_BIN_EXE_smcli"))
        .args(["add", "--plan-token"])
        .output()
        .unwrap();
    assert_eq!(invalid.status.code(), Some(1));
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("缺少令牌值"));
}

// Windows 使用系统已知目录，不能仅靠 HOME 隔离用户数据库。
#[cfg(unix)]
#[test]
fn doctor_is_readonly_and_add_requires_a_preview_token() {
    use std::fs;
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_smcli"))
            .env("HOME", &home)
            .env("XDG_DATA_HOME", home.join("data"))
            .env("SKILLMATE_LIBRARY_DIR", home.join("library"))
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    assert_eq!(run(&["doctor"])["status"], "healthy");
    assert_eq!(fs::read_dir(&home).unwrap().count(), 0);
    let source = home.join("source/writer");
    fs::create_dir_all(&source).unwrap();
    fs::write(
        source.join("SKILL.md"),
        "---\nname: writer\ndescription: 写作\n---\n",
    )
    .unwrap();
    let path = source.to_str().unwrap();
    let preview = run(&["add", path]);
    assert_eq!(preview["can_apply"], true, "{preview}");
    assert_eq!(run(&["list"]), serde_json::json!([]));
    let token = preview["plan_token"].as_str().unwrap();
    let result = run(&["add", path, "--plan-token", token]);
    assert_eq!(result["success"], true, "{result}");
    assert!(home.join("library/writer/SKILL.md").is_file());
    assert_eq!(run(&["list"])[0]["name"], "writer");
}
