#![cfg(unix)]

use nsh_app_skillmate::{Library, registry};
use std::{
    env, fs,
    future::Future,
    process::Command,
    task::{Context, Poll, Waker},
};

// 桥接方法由 NSH 调度，内部同步调用 Core。
fn call<T>(future: impl Future<Output = Result<T, String>>) -> T {
    let mut future = std::pin::pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(result) => result.unwrap(),
        Poll::Pending => panic!("桥接方法需要异步运行时"),
    }
}

#[test]
fn add_from_nsh() {
    let Some(home) = env::var_os("NSH_BRIDGE_TEST_HOME") else {
        let root = env::temp_dir().join(format!("skillmate-nsh-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let output = Command::new(env::current_exe().unwrap())
            .args(["--exact", "add_from_nsh"])
            .env("NSH_BRIDGE_TEST_HOME", &root)
            .env("HOME", &root)
            .env("XDG_DATA_HOME", root.join("data"))
            .env_remove("SKILLMATE_NSH_LIBRARY_DIR")
            .output()
            .unwrap();
        fs::remove_dir_all(root).unwrap();
        assert!(output.status.success(), "{output:?}");
        return;
    };
    let home = std::path::PathBuf::from(home);
    assert_eq!(env::var_os("HOME").unwrap(), home);
    registry();
    assert!(skillmate_core::select_data_profile(skillmate_core::DataProfile::Default).is_err());
    assert!(call(Library::initialize()));
    let source = home.join("writer");
    fs::create_dir(&source).unwrap();
    fs::write(
        source.join("SKILL.md"),
        "---\nname: writer\ndescription: 写作\n---\n",
    )
    .unwrap();
    let path = source.display().to_string();
    let preview = call(Library::previewInstallSkill(
        path.clone(),
        "local".into(),
        String::new(),
        Some("library".into()),
        None,
        None,
        None,
    ));
    let preview: serde_json::Value = serde_json::from_str(&preview).unwrap();
    assert_eq!(preview["can_apply"], true, "{preview}");
    let apply = |token| {
        let result = call(Library::installSkill(
            path.clone(),
            "local".into(),
            String::new(),
            Some("library".into()),
            None,
            None,
            None,
            Some(token),
        ));
        serde_json::from_str::<serde_json::Value>(&result).unwrap()
    };
    assert_eq!(apply("invalid".into())["success"], false);
    assert!(call(Library::loadDashboard()).library_skills.is_empty());
    assert_eq!(
        apply(preview["plan_token"].as_str().unwrap().into())["success"],
        true
    );
    let dashboard = call(Library::loadDashboard());
    assert_eq!(dashboard.library_skills.len(), 1);
    assert_eq!(dashboard.library_skills[0].name, "writer");
}
