mod args;
use args::{ensure_positional_count, parse_options, CommandOptions, USAGE};
use serde::Serialize;
use skillmate_core::{
    self as core, InstallPreviewOptions, InstallResult, SkillMateManifestPreview,
};
use std::io::Write;

pub fn main() -> ! {
    let code = match run(std::env::args().skip(1).collect()) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    };
    std::process::exit(code);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ApplyOutput {
    success: bool,
    installed: usize,
    kept: usize,
    removed: usize,
    warnings: Vec<String>,
    message: String,
}

/// 返回进程退出码：正常命令恒为 0，doctor 按健康度返回 0/1/2；
/// Err 由入口统一映射为退出码 1。
pub fn run(args: Vec<String>) -> Result<i32, String> {
    let Some(command) = args.first().map(String::as_str) else {
        println!("{USAGE}");
        return Ok(0);
    };
    if matches!(command, "help" | "--help" | "-h") {
        println!("{USAGE}");
        return Ok(0);
    }
    let options = parse_options(&args[1..])?;
    // doctor 全程只读：不走数据库初始化的恢复、迁移与安装清理，
    // 否则会在生成报告前先抹掉正要诊断的断链与登记。
    if command == "doctor" {
        return run_doctor(options);
    }
    core::ensure_database()?;
    match command {
        "scan" => run_scan(options),
        "list" => run_list(options),
        "project" => run_project(options),
        "add" => run_add(options),
        "enable" => run_enable(options),
        "adopt" => run_adopt(options),
        "maintain" => run_maintain(options),
        "library" => run_library(options),
        "agent-skill" => run_agent_skill(options),
        "plan" => run_plan(options, false),
        "verify" => run_plan(options, true),
        "apply" => run_apply(options),
        _ => Err(format!("未知命令: {command}\n\n{USAGE}")),
    }
    .map(|_| 0)
}

fn run_scan(options: CommandOptions) -> Result<(), String> {
    ensure_positional_count(&options, 0, "scan")?;
    let assistants = core::get_all_assistants()?;
    if options.json {
        print_json(&assistants)
    } else {
        let assistant_count = assistants.iter().filter(|item| item.exists).count();
        let skill_count = assistants
            .iter()
            .map(|item| item.skills.len())
            .sum::<usize>();
        let diagnostic_count = assistants
            .iter()
            .map(|item| item.diagnostics.len())
            .sum::<usize>();
        println!("发现 {skill_count} 个 Skill，覆盖 {assistant_count} 个助手");
        for assistant in assistants
            .iter()
            .filter(|item| item.exists || !item.skills.is_empty())
        {
            println!(
                "- {}: {} 个 Skill，{} 个扫描提示",
                assistant.name,
                assistant.skills.len(),
                assistant.diagnostics.len()
            );
        }
        if diagnostic_count > 0 {
            println!("共 {diagnostic_count} 个扫描提示，可使用 --json 查看详情");
        }
        Ok(())
    }
}

fn run_list(options: CommandOptions) -> Result<(), String> {
    ensure_positional_count(&options, 0, "list")?;
    let skills = core::list_library_skills()?;
    if options.json {
        print_json(&skills)
    } else {
        println!("统一库中有 {} 个 Skill", skills.len());
        for skill in skills {
            println!("- {}  {}", skill.inventory.name, skill.inventory.path);
        }
        Ok(())
    }
}

fn run_project(options: CommandOptions) -> Result<(), String> {
    ensure_positional_count(&options, 1, "project")?;
    let inspection = core::inspect_project(options.positional[0].clone())?;
    if options.json {
        print_json(&inspection)
    } else {
        println!("项目：{}", inspection.project_path);
        for assistant in inspection.assistants {
            println!(
                "- {}: {} 个生效（项目 {} / 全局 {}），{} 个同名被覆盖",
                assistant.name,
                assistant.skills.len(),
                assistant.project_count,
                assistant.global_count,
                assistant.shadowed_count
            );
        }
        Ok(())
    }
}

fn run_add(options: CommandOptions) -> Result<(), String> {
    ensure_positional_count(&options, 1, "add")?;
    let package = options.positional[0].clone();
    let source = options.source.clone().unwrap_or_else(|| {
        if core::is_git_install_source(&package) {
            "git".to_string()
        } else {
            "local".to_string()
        }
    });
    if !matches!(source.as_str(), "git" | "local" | "claude_marketplace") {
        return Err("add 的 --source 仅支持 git、local 或 claude_marketplace".to_string());
    }
    run_install_command(
        options,
        package,
        source,
        "SkillMate".to_string(),
        "library".to_string(),
        None,
    )
}

fn run_enable(options: CommandOptions) -> Result<(), String> {
    ensure_positional_count(&options, 1, "enable")?;
    let package = core::expand_path(&options.positional[0])
        .to_string_lossy()
        .to_string();
    let assistant = options
        .assistant
        .clone()
        .ok_or_else(|| "enable 必须提供 --assistant".to_string())?;
    let project = options.project.clone();
    let mode = if project.is_some() { "symlink" } else { "copy" }.to_string();
    run_install_command(
        options,
        package,
        "local".to_string(),
        assistant,
        mode,
        project,
    )
}

fn run_install_command(
    options: CommandOptions,
    package: String,
    source: String,
    assistant: String,
    mode: String,
    project: Option<String>,
) -> Result<(), String> {
    let request = InstallPreviewOptions {
        package,
        source,
        assistant_name: assistant,
        install_mode: Some(mode),
        project_path: project,
        selected_skill_paths: (!options.selected_skills.is_empty())
            .then_some(options.selected_skills),
        preferred_skill_id: None,
    };
    match options.plan_token {
        None => print_install_preview(&core::preview_install_skill(request)?, options.json),
        Some(token) => print_install_result(
            core::try_install_skill(request.with_plan(token))?,
            options.json,
        ),
    }
}

fn run_adopt(options: CommandOptions) -> Result<(), String> {
    ensure_positional_count(&options, 1, "adopt")?;
    let assistant = options
        .assistant
        .clone()
        .ok_or_else(|| "adopt 必须提供 --assistant".to_string())?;
    let path = options.positional[0].clone();
    let Some(token) = options.plan_token else {
        let preview = core::preview_adopt_skill(path, assistant, options.project)?;
        return print_install_preview(&preview, options.json);
    };
    let result = core::adopt_skill(path, assistant, options.project, Some(token))?;
    print_install_result(result, options.json)
}

fn print_install_result(result: InstallResult, json: bool) -> Result<(), String> {
    if json {
        print_json(&result)
    } else if result.success {
        println!("{}", result.message);
        Ok(())
    } else {
        Err(format!("{}：{}", result.message, result.output))
    }
}

fn run_maintain(options: CommandOptions) -> Result<(), String> {
    ensure_positional_count(&options, 0, "maintain")?;
    let results = core::check_known_skills()?;
    if options.json {
        print_json(&results)
    } else {
        let mut updates = 0;
        let mut failures = 0;
        for (_, result) in results {
            match result {
                Ok(has_update) => updates += usize::from(has_update),
                Err(_) => failures += 1,
            }
        }
        println!("发现 {updates} 个可用更新，{failures} 个检查失败");
        Ok(())
    }
}

/// 只读健康自检：与写操作共用并发锁，但不做事务恢复、指纹迁移与
/// 安装清理等维护写；退出码 0 健康 / 1 有告警 / 2 有错误。
fn run_doctor(options: CommandOptions) -> Result<i32, String> {
    ensure_positional_count(&options, 0, "doctor")?;
    let report = core::doctor()?;
    if options.json {
        print_json(&report)?;
    } else {
        println!(
            "体检：{} 个平台、{} 个启用条目、{} 个库内 Skill；链接能力 {}；{} 个错误、{} 个告警",
            report.summary.assistants,
            report.summary.skills,
            report.summary.library_skills,
            report.summary.link_mode,
            report.summary.errors,
            report.summary.warnings,
        );
        for finding in &report.findings {
            let severity = if finding.severity == "error" {
                "错误"
            } else {
                "告警"
            };
            let where_ = if finding.path.is_empty() {
                "-".to_string()
            } else {
                finding.path.clone()
            };
            println!(
                "- [{severity}] {} {}：{} → {}",
                finding.category, where_, finding.message, finding.suggestion
            );
        }
        if report.findings.is_empty() {
            println!("未发现问题");
        }
    }
    doctor_exit_code(&report.status)
}

fn run_library(options: CommandOptions) -> Result<(), String> {
    ensure_positional_count(&options, 0, "library")?;
    let settings = if let Some(path) = options.set {
        core::set_library_root(path)?
    } else {
        core::get_library_settings()?
    };
    if options.json {
        print_json(&settings)
    } else {
        println!("{}", settings.path);
        Ok(())
    }
}

fn run_agent_skill(options: CommandOptions) -> Result<(), String> {
    ensure_positional_count(&options, 0, "agent-skill")?;
    const CONTENT: &str = include_str!("../resources/skills/skillmate/SKILL.md");
    if let Some(directory) = options.install {
        let parent = core::expand_path(&directory).join("skillmate");
        let target = parent.join("SKILL.md");
        std::fs::create_dir_all(&parent).map_err(|error| error.to_string())?;
        let mut file =
            tempfile::NamedTempFile::new_in(&parent).map_err(|error| error.to_string())?;
        file.write_all(CONTENT.as_bytes())
            .and_then(|_| file.as_file().sync_all())
            .map_err(|error| error.to_string())?;
        file.persist_noclobber(&target).map_err(|error| {
            if error.error.kind() == std::io::ErrorKind::AlreadyExists {
                format!("目标 Agent Skill 已存在，不会覆盖: {}", target.display())
            } else {
                error.to_string()
            }
        })?;
        println!("已安装 SkillMate Agent Skill：{}", target.to_string_lossy());
    } else {
        print!("{CONTENT}");
    }
    Ok(())
}

fn print_install_preview(preview: &core::InstallPreview, json: bool) -> Result<(), String> {
    if json {
        print_json(preview)
    } else {
        println!("{}", preview.message);
        for action in &preview.target_actions {
            println!(
                "- [{}] {} -> {}",
                action.action, action.source, action.target
            );
        }
        for conflict in &preview.conflicts {
            println!("- [冲突] {}: {}", conflict.target, conflict.reason);
        }
        println!("plan-token: {}", preview.plan_token);
        Ok(())
    }
}

fn run_plan(options: CommandOptions, verify_only: bool) -> Result<(), String> {
    ensure_positional_count(&options, 1, if verify_only { "verify" } else { "plan" })?;
    if options.plan_token.is_some() {
        return Err("plan 和 verify 不接受 --plan-token".to_string());
    }
    let preview = core::preview_apply_skillmate_manifest(options.positional[0].clone())?;
    if options.json {
        print_json(&preview)?;
    } else {
        print_manifest_preview(&preview);
    }
    if verify_only && !preview.can_apply {
        return Err(format!(
            "验证失败：{} 个格式问题，{} 个冲突",
            preview.validation_issues.len(),
            preview.conflicts.len()
        ));
    }
    Ok(())
}

fn run_apply(options: CommandOptions) -> Result<(), String> {
    ensure_positional_count(&options, 1, "apply")?;
    let token = options
        .plan_token
        .as_deref()
        .ok_or_else(|| "apply 必须提供 plan 命令生成的 --plan-token".to_string())?;
    let summary = core::apply_manifest_summary(&options.positional[0], Some(token))?;
    let output = ApplyOutput {
        success: true,
        installed: summary.installed,
        kept: summary.kept,
        removed: summary.removed,
        warnings: summary.warnings.clone(),
        message: summary.message("skillmate.toml"),
    };
    if options.json {
        print_json(&output)
    } else {
        println!("{}", output.message);
        Ok(())
    }
}

fn print_manifest_preview(preview: &SkillMateManifestPreview) {
    println!(
        "计划{}应用：{} 个动作，{} 个格式问题，{} 个冲突",
        if preview.can_apply {
            "可以"
        } else {
            "不能"
        },
        preview.actions.len(),
        preview.validation_issues.len(),
        preview.conflicts.len()
    );
    for action in &preview.actions {
        println!(
            "- [{}] {} / {}: {}",
            action.kind, action.assistant, action.target_name, action.message
        );
    }
    for issue in &preview.validation_issues {
        println!(
            "- [格式问题] #{} {}: {}",
            issue.index + 1,
            issue.code,
            issue.message
        );
    }
    for conflict in &preview.conflicts {
        println!(
            "- [冲突] {} / {}: {}",
            conflict.assistant, conflict.source, conflict.reason
        );
    }
    println!("plan-token: {}", preview.plan_token);
}

fn print_json(value: &impl Serialize) -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string_pretty(value).map_err(|error| error.to_string())?
    );
    Ok(())
}

fn doctor_exit_code(status: &str) -> Result<i32, String> {
    match status {
        "healthy" => Ok(0),
        "warnings" => Ok(1),
        "errors" => Ok(2),
        _ => Err(format!("未知诊断状态: {status}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doctor_codes_follow_report_status() {
        for (status, code) in [("healthy", 0), ("warnings", 1), ("errors", 2)] {
            assert_eq!(doctor_exit_code(status), Ok(code));
        }
        assert!(doctor_exit_code("unknown").is_err());
    }

    #[test]
    fn agent_skill_install_refuses_to_overwrite_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let options = || CommandOptions {
            positional: vec![],
            json: false,
            plan_token: None,
            source: None,
            assistant: None,
            project: None,
            set: None,
            install: Some(root.to_string_lossy().to_string()),
            selected_skills: vec![],
        };

        run_agent_skill(options()).unwrap();
        let error = run_agent_skill(options()).unwrap_err();

        assert!(error.contains("已存在"));
    }

    #[cfg(unix)]
    #[test]
    fn agent_skill_install_refuses_to_overwrite_a_broken_symlink() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let target = root.join("skillmate/SKILL.md");
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(root.join("missing.md"), &target).unwrap();
        let options = CommandOptions {
            positional: vec![],
            json: false,
            plan_token: None,
            source: None,
            assistant: None,
            project: None,
            set: None,
            install: Some(root.to_string_lossy().to_string()),
            selected_skills: vec![],
        };

        let error = run_agent_skill(options).unwrap_err();

        assert!(error.contains("已存在"));
        assert!(std::fs::symlink_metadata(&target)
            .unwrap()
            .file_type()
            .is_symlink());
    }
}
