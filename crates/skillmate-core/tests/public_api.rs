use skillmate_core::{InstallPreview, InstallPreviewOptions, PreviewAction};

#[test]
fn public_preview_types_and_json_are_usable_by_clients() {
    let options = InstallPreviewOptions {
        package: "writer".into(),
        source: "local".into(),
        assistant_name: "SkillMate".into(),
        install_mode: Some("library".into()),
        project_path: None,
        selected_skill_paths: None,
        preferred_skill_id: None,
    };
    let preview: InstallPreview = options.failed_preview("预览中断".into());
    let actions: &[PreviewAction] = &preview.target_actions;
    assert!(actions.is_empty());
    let json = serde_json::to_value(preview).unwrap();
    assert_eq!(json["can_apply"], false);
    assert!(json["plan_token"].is_string());
    assert_eq!(json["install_policy"]["allowed"], false);
}

// Unix 可通过子进程的 HOME 和 XDG_DATA_HOME 隔离真实数据，Windows 使用系统已知目录。
#[cfg(unix)]
mod isolated {
    use super::*;
    use skillmate_core::{self as core, AppState};
    use std::{env, fs, path::Path, process::Command};

    fn run(name: &str, test: impl FnOnce(&Path)) {
        let root = env::temp_dir().join(format!("skillmate-api-{}-{name}", std::process::id()));
        if let Some(path) = env::var_os("SKILLMATE_TEST_HOME") {
            let home = Path::new(&path);
            assert_eq!(dirs::home_dir().as_deref(), Some(home));
            assert!(dirs::data_dir().unwrap().starts_with(home));
            test(home);
            return;
        }
        fs::create_dir(&root).unwrap();
        let output = Command::new(env::current_exe().unwrap())
            .args(["--exact", &format!("isolated::{name}"), "--nocapture"])
            .env("SKILLMATE_TEST_HOME", &root)
            .env("HOME", &root)
            .env("XDG_DATA_HOME", root.join("data"))
            .env("SKILLMATE_LIBRARY_DIR", root.join("library"))
            .env_remove("SKILLMATE_NSH_LIBRARY_DIR")
            .output()
            .unwrap();
        fs::remove_dir_all(root).unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    }

    #[test]
    fn nsh_profile() {
        run("nsh_profile", |home| {
            use core::DataProfile;
            core::select_data_profile(DataProfile::Nsh).unwrap();
            core::doctor().unwrap();
            assert_eq!(fs::read_dir(home).unwrap().count(), 0);
            let data = dirs::data_dir().unwrap();
            let primary = data.join("skillmate");
            let nsh = data.join("skillmate-nsh");
            let state = AppState::open().unwrap();
            core::select_data_profile(DataProfile::Nsh).unwrap();
            assert!(core::select_data_profile(DataProfile::Default).is_err());
            assert!(nsh.join("data.db").is_file());
            assert!(primary.join("operations.lock").is_file());
            assert_eq!(
                Path::new(&core::get_library_settings().unwrap().path),
                nsh.join("skills")
            );
            let path = core::create_library_skill("writer".into(), "写作".into(), None).unwrap();
            assert!(nsh.join("skills/.skillmate-nsh-state.json").is_file());
            assert_eq!(core::dashboard_inventory().unwrap().1.len(), 1);
            let receipt = core::trash_skill(&state, path).unwrap();
            assert!(nsh.join("skills/.skillmate-nsh-trash").is_dir());
            core::restore_trashed_skill(&state, receipt.token).unwrap();
            assert_eq!(fs::read_dir(primary).unwrap().count(), 1);
            assert!(!home.join("library/writer").exists());
        });
    }

    #[test]
    fn first_use() {
        run("first_use", |home| {
            core::doctor().unwrap();
            assert_eq!(fs::read_dir(home).unwrap().count(), 0);
            let workers = (0..4)
                .map(|_| std::thread::spawn(core::get_library_skills))
                .collect::<Vec<_>>();
            for worker in workers {
                assert!(worker.join().unwrap().unwrap().is_empty());
            }
            let state = AppState::open().unwrap();
            core::get_all_tags(&state).unwrap();
            assert!(core::list_trashed_skills(&state).unwrap().is_empty());
        });
    }

    #[test]
    fn unavailable_database() {
        run("unavailable_database", |_| {
            let data = dirs::data_dir().unwrap();
            fs::create_dir_all(data.parent().unwrap()).unwrap();
            fs::write(data, "阻止创建数据目录").unwrap();
            let error = AppState::open().err().expect("严格启动应失败");
            assert!(error.contains("数据库初始化失败"));
            let state = AppState::initialize();
            assert_eq!(core::get_all_tags(&state).unwrap_err(), error);
            assert_eq!(core::list_trashed_skills(&state).unwrap_err(), error);
            assert_eq!(core::get_library_skills().unwrap_err(), error);
            assert_eq!(
                core::purge_trashed_skill(&state, "missing".into()).unwrap_err(),
                error
            );
        });
    }

    #[test]
    fn install_and_enable() {
        run("install_and_enable", |home| {
            let source = home.join("source/writer");
            let library = home.join("library/writer");
            let project = home.join("project");
            fs::create_dir_all(&source).unwrap();
            fs::create_dir(&project).unwrap();
            let content = "---\nname: writer\ndescription: 写作\n---\n";
            fs::write(source.join("SKILL.md"), content).unwrap();
            let options = InstallPreviewOptions {
                package: source.display().to_string(),
                source: "local".into(),
                assistant_name: "SkillMate".into(),
                install_mode: Some("library".into()),
                project_path: None,
                selected_skill_paths: None,
                preferred_skill_id: None,
            };
            let preview = core::preview_install_skill(options.clone()).unwrap();
            assert!(preview.can_apply, "{}", preview.message);
            fs::write(source.join("SKILL.md"), format!("{content}修改后")).unwrap();
            let stale =
                core::try_install_skill(options.clone().with_plan(preview.plan_token)).unwrap();
            assert!(!stale.success && stale.message.contains("重新预览"));
            assert!(!library.exists());
            assert!(core::list_library_skills().unwrap().is_empty());
            let preview = core::preview_install_skill(options.clone()).unwrap();
            core::cli::run(vec![
                "add".into(),
                options.package.clone(),
                "--plan-token".into(),
                preview.plan_token,
            ])
            .unwrap();
            let enable = InstallPreviewOptions {
                package: library.display().to_string(),
                assistant_name: "Codex".into(),
                install_mode: Some("symlink".into()),
                project_path: Some(project.display().to_string()),
                ..options
            };
            let preview = core::preview_install_skill(enable.clone()).unwrap();
            let target = preview
                .target_actions
                .iter()
                .find(|action| action.action == "symlink")
                .unwrap()
                .target
                .clone();
            let result = core::try_install_skill(enable.with_plan(preview.plan_token)).unwrap();
            assert!(result.success, "{} {}", result.message, result.output);
            assert_eq!(core::list_library_skills().unwrap().len(), 1);
            assert!(core::get_library_skills().unwrap().is_empty());
            core::unlink_symlink_skill(target.clone()).unwrap();
            assert!(!Path::new(&target).is_symlink());
            assert!(library.join("SKILL.md").is_file());
            core::delete_skill(library.display().to_string()).unwrap();
            assert!(!library.exists());
            assert!(source.join("SKILL.md").is_file());
        });
    }
}
