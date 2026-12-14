pub(super) const USAGE: &str = "SkillMate CLI\n\n用法:\n  smcli scan [--json]\n  smcli list [--json]\n  smcli project <项目目录> [--json]\n  smcli doctor [--json]\n  smcli add <来源> [--source git|local|claude_marketplace] [--skill <相对路径>]... [--plan-token <令牌>] [--json]\n  smcli enable <统一库Skill目录> --assistant <Agent> [--project <项目目录>] [--plan-token <令牌>] [--json]\n  smcli adopt <Skill目录> --assistant <Agent> [--project <项目目录>] [--plan-token <令牌>] [--json]\n  smcli maintain [--json]\n  smcli library [--set <绝对路径>] [--json]\n  smcli agent-skill [--install <目录>]\n  smcli plan <skillmate.toml> [--json]\n  smcli verify <skillmate.toml> [--json]\n  smcli apply <skillmate.toml> --plan-token <令牌> [--json]\n\nadd、enable、adopt 和 apply 不带 --plan-token 时只输出计划。确认后使用计划令牌重新执行。\ndoctor 只读自检：退出码 0 健康、1 有告警、2 有错误。";

#[derive(Debug)]
pub(super) struct CommandOptions {
    pub(super) positional: Vec<String>,
    pub(super) json: bool,
    pub(super) plan_token: Option<String>,
    pub(super) source: Option<String>,
    pub(super) assistant: Option<String>,
    pub(super) project: Option<String>,
    pub(super) set: Option<String>,
    pub(super) install: Option<String>,
    pub(super) selected_skills: Vec<String>,
}

pub(super) fn parse_options(args: &[String]) -> Result<CommandOptions, String> {
    let mut positional = Vec::new();
    let mut json = false;
    let mut plan_token = None;
    let mut source = None;
    let mut assistant = None;
    let mut project = None;
    let mut set = None;
    let mut install = None;
    let mut selected_skills = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => json = true,
            "--plan-token" => {
                index += 1;
                let value = args
                    .get(index)
                    .map(|value| value.trim())
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| "--plan-token 缺少令牌值".to_string())?;
                plan_token = Some(value.to_string());
            }
            "--source" => source = Some(option_value(args, &mut index, "--source")?),
            "--assistant" => assistant = Some(option_value(args, &mut index, "--assistant")?),
            "--project" => project = Some(option_value(args, &mut index, "--project")?),
            "--set" => set = Some(option_value(args, &mut index, "--set")?),
            "--install" => install = Some(option_value(args, &mut index, "--install")?),
            "--skill" => selected_skills.push(option_value(args, &mut index, "--skill")?),
            option if option.starts_with('-') => return Err(format!("不支持的参数: {option}")),
            value => positional.push(value.to_string()),
        }
        index += 1;
    }
    Ok(CommandOptions {
        positional,
        json,
        plan_token,
        source,
        assistant,
        project,
        set,
        install,
        selected_skills,
    })
}

fn option_value(args: &[String], index: &mut usize, name: &str) -> Result<String, String> {
    *index += 1;
    args.get(*index)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .ok_or_else(|| format!("{name} 缺少参数值"))
}

pub(super) fn ensure_positional_count(
    options: &CommandOptions,
    expected: usize,
    command: &str,
) -> Result<(), String> {
    if options.positional.len() == expected {
        Ok(())
    } else {
        Err(format!("{command} 命令参数数量不正确\n\n{USAGE}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_json_and_plan_token_in_any_order() {
        let options = parse_options(&[
            "manifest.toml".to_string(),
            "--json".to_string(),
            "--plan-token".to_string(),
            "token".to_string(),
        ])
        .unwrap();
        assert!(options.json);
        assert_eq!(options.positional, vec!["manifest.toml"]);
        assert_eq!(options.plan_token.as_deref(), Some("token"));
    }

    #[test]
    fn rejects_unknown_option() {
        assert!(parse_options(&["--force".to_string()]).is_err());
    }

    #[test]
    fn parses_extended_command_options() {
        let options = parse_options(&[
            "writer@official".to_string(),
            "--source".to_string(),
            "claude_marketplace".to_string(),
            "--assistant".to_string(),
            "Claude Code".to_string(),
            "--project".to_string(),
            "/tmp/project".to_string(),
        ])
        .unwrap();

        assert_eq!(options.positional, vec!["writer@official"]);
        assert_eq!(options.source.as_deref(), Some("claude_marketplace"));
        assert_eq!(options.assistant.as_deref(), Some("Claude Code"));
        assert_eq!(options.project.as_deref(), Some("/tmp/project"));
    }

    #[test]
    fn parses_repeated_skill_selection() {
        let options = parse_options(&[
            "example/skills".to_string(),
            "--skill".to_string(),
            "skills/writer".to_string(),
            "--skill".to_string(),
            "skills/reviewer".to_string(),
        ])
        .unwrap();

        assert_eq!(
            options.selected_skills,
            vec!["skills/writer", "skills/reviewer"]
        );
    }
}
