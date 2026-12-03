use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};
use toml::Value as TomlValue;

#[derive(Debug, Clone, Copy)]
pub struct AssistantDefinition {
    pub name: &'static str,
    pub ai_type: &'static str,
    pub icon: &'static str,
    global_install_path: &'static str,
    global_discovery_paths: &'static [&'static str],
    project_install_path: Option<&'static str>,
    project_discovery_paths: &'static [&'static str],
    recursive_discovery_depth: usize,
}

impl AssistantDefinition {
    pub fn global_install_root(self) -> PathBuf {
        expand_path(self.global_install_path)
    }

    pub fn global_discovery_roots(self) -> impl Iterator<Item = PathBuf> {
        self.global_discovery_paths
            .iter()
            .map(|path| expand_path(path))
    }

    pub(crate) fn global_discovery_roots_in(
        self,
        home: &Path,
    ) -> impl Iterator<Item = PathBuf> + '_ {
        self.global_discovery_paths
            .iter()
            .map(move |path| expand_path_with_home(path, Some(home)))
    }

    pub fn project_install_root(self, project_path: &Path) -> Option<PathBuf> {
        self.project_install_path
            .map(|path| project_path.join(path))
    }

    pub fn project_discovery_roots(
        self,
        project_path: &Path,
    ) -> impl Iterator<Item = PathBuf> + '_ {
        self.project_discovery_paths
            .iter()
            .map(move |path| project_path.join(path))
    }

    pub fn supports_project_skills(self) -> bool {
        self.project_install_path.is_some()
    }

    pub fn recursive_discovery_depth(self) -> usize {
        self.recursive_discovery_depth
    }
}

pub fn generate_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    static ID_SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let sequence = ID_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("{:x}-{:x}-{:x}", timestamp, std::process::id(), sequence)
}

pub fn expand_path(path: &str) -> PathBuf {
    expand_path_with_home(path, dirs::home_dir().as_deref())
}

fn expand_path_with_home(path: &str, home: Option<&Path>) -> PathBuf {
    // 只展开 `~` 与 `~/…`（含 Windows 的 `~\…`）；`~other/x` 这类其他用户的写法
    // 本就无法解析，按原样保留，避免错误地拼到当前用户家目录下。
    let rest = match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') || rest.starts_with('\\') => rest,
        _ => return PathBuf::from(path),
    };
    match home {
        Some(home) => home.join(rest.trim_start_matches(['/', '\\'])),
        // 家目录不可用时保留原始写法，避免拼出随进程工作目录漂移的相对路径。
        None => PathBuf::from(path),
    }
}

pub fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.1} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn atomic_write(path: &Path, content: &[u8]) -> Result<(), String> {
    static WRITE_SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let parent = path
        .parent()
        .ok_or_else(|| "目标文件缺少父目录".to_string())?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let name = path
        .file_name()
        .map(|value| value.to_string_lossy())
        .unwrap_or_else(|| "state".into());
    let sequence = WRITE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temp = parent.join(format!(
        ".{}.skillmate-tmp-{}-{}",
        name,
        std::process::id(),
        sequence
    ));
    let mut file = fs::File::create(&temp).map_err(|error| error.to_string())?;
    if let Err(error) = file.write_all(content).and_then(|_| file.sync_all()) {
        let _ = fs::remove_file(&temp);
        return Err(error.to_string());
    }
    drop(file);

    #[cfg(not(target_os = "windows"))]
    {
        fs::rename(&temp, path).map_err(|error| {
            let _ = fs::remove_file(&temp);
            error.to_string()
        })?;
    }
    #[cfg(target_os = "windows")]
    {
        let backup = parent.join(format!(".{}.skillmate-old-{}", name, sequence));
        let had_target = path.exists();
        if had_target {
            fs::rename(path, &backup).map_err(|error| {
                let _ = fs::remove_file(&temp);
                error.to_string()
            })?;
        }
        if let Err(error) = fs::rename(&temp, path) {
            if had_target {
                let _ = fs::rename(&backup, path);
            }
            let _ = fs::remove_file(&temp);
            return Err(error.to_string());
        }
        if had_target {
            // 写入已成功，清理备份失败不应把整个写入报告为失败。
            let _ = fs::remove_file(&backup);
        }
    }
    Ok(())
}

/// Windows 目录重解析点（junction / mount point）在 std 中表现为普通目录
///（file_type().is_symlink() 为 false），必须结合 FILE_ATTRIBUTE_REPARSE_POINT
/// 识别为链接，否则遍历会进入链接目标、删除会递归清空目标内容。
#[cfg(windows)]
pub fn metadata_is_directory_link(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;

    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    metadata.file_type().is_symlink()
        || (metadata.is_dir() && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
}

#[cfg(not(windows))]
pub fn metadata_is_directory_link(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

pub fn path_is_directory_link(path: &Path) -> std::io::Result<bool> {
    fs::symlink_metadata(path).map(|metadata| metadata_is_directory_link(&metadata))
}

pub fn remove_path(path: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if metadata_is_directory_link(&metadata) {
        #[cfg(windows)]
        {
            use std::os::windows::fs::FileTypeExt;

            // 目录符号链接与 junction 都只删除链接本身，不进入目标。
            if metadata.file_type().is_symlink_dir() || metadata.is_dir() {
                return fs::remove_dir(path).map_err(|error| error.to_string());
            }
        }
        fs::remove_file(path).map_err(|error| error.to_string())
    } else if metadata.is_dir() {
        fs::remove_dir_all(path).map_err(|error| error.to_string())
    } else {
        fs::remove_file(path).map_err(|error| error.to_string())
    }
}

#[cfg(all(test, unix))]
pub(crate) fn create_test_directory_symlink(source: &Path, target: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(source, target)
}

#[cfg(all(test, windows))]
pub(crate) fn create_test_directory_symlink(source: &Path, target: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_dir(source, target)
}

#[cfg(test)]
pub(crate) fn create_test_directory_symlink_or_skip(source: &Path, target: &Path) -> bool {
    match create_test_directory_symlink(source, target) {
        Ok(()) => true,
        Err(error)
            if cfg!(windows)
                && (error.kind() == std::io::ErrorKind::PermissionDenied
                    || error.raw_os_error() == Some(1314)) =>
        {
            if std::env::var_os("GITHUB_ACTIONS").is_some() {
                panic!("Windows GitHub Actions 缺少目录软链接权限: {error}");
            }
            eprintln!("跳过目录软链接测试：当前 Windows 环境未开启开发者模式");
            false
        }
        Err(error) => panic!("创建测试目录链接失败: {error}"),
    }
}

pub fn assistant_definitions() -> &'static [AssistantDefinition] {
    &[
        AssistantDefinition {
            name: "Claude Code",
            ai_type: "skill",
            icon: "claude",
            global_install_path: "~/.claude/skills",
            global_discovery_paths: &["~/.claude/skills"],
            project_install_path: Some(".claude/skills"),
            project_discovery_paths: &[".claude/skills"],
            recursive_discovery_depth: 2,
        },
        AssistantDefinition {
            name: "Codex",
            ai_type: "skill",
            icon: "codex",
            global_install_path: "~/.agents/skills",
            global_discovery_paths: &["~/.agents/skills", "~/.codex/skills"],
            project_install_path: Some(".agents/skills"),
            project_discovery_paths: &[".agents/skills"],
            recursive_discovery_depth: 6,
        },
        AssistantDefinition {
            name: "OpenClaw",
            ai_type: "skill",
            icon: "openclaw",
            global_install_path: "~/.openclaw/skills",
            global_discovery_paths: &["~/.openclaw/skills", "~/.agents/skills"],
            project_install_path: Some("skills"),
            project_discovery_paths: &["skills"],
            recursive_discovery_depth: 6,
        },
        AssistantDefinition {
            name: "Gemini CLI",
            ai_type: "skill",
            icon: "gemini",
            global_install_path: "~/.gemini/skills",
            // Gemini 在同一层级中优先采用共享别名，再回退原生目录。
            global_discovery_paths: &["~/.agents/skills", "~/.gemini/skills"],
            project_install_path: Some(".gemini/skills"),
            project_discovery_paths: &[".agents/skills", ".gemini/skills"],
            recursive_discovery_depth: 2,
        },
        AssistantDefinition {
            name: "Cursor",
            ai_type: "skill",
            icon: "cursor",
            global_install_path: "~/.cursor/skills",
            global_discovery_paths: &["~/.cursor/skills"],
            project_install_path: Some(".cursor/skills"),
            project_discovery_paths: &[".agents/skills", ".cursor/skills"],
            recursive_discovery_depth: 2,
        },
        AssistantDefinition {
            name: "OpenCode",
            ai_type: "skill",
            icon: "opencode",
            global_install_path: "~/.config/opencode/skills",
            global_discovery_paths: &["~/.config/opencode/skills"],
            project_install_path: Some(".opencode/skills"),
            project_discovery_paths: &[".agents/skills", ".opencode/skills"],
            recursive_discovery_depth: 2,
        },
        AssistantDefinition {
            name: "GitHub Copilot",
            ai_type: "skill",
            icon: "copilot",
            global_install_path: "~/.copilot/skills",
            global_discovery_paths: &["~/.copilot/skills"],
            project_install_path: Some(".github/skills"),
            project_discovery_paths: &[".agents/skills", ".github/skills"],
            recursive_discovery_depth: 2,
        },
        AssistantDefinition {
            name: "Devin",
            ai_type: "skill",
            icon: "devin",
            global_install_path: "~/.config/devin/skills",
            // Devin 原生目录优先，同时兼容 Windsurf 通道目录与 ~/.agents/skills。
            global_discovery_paths: &[
                "~/.config/devin/skills",
                "~/.codeium/windsurf/skills",
                "~/.codeium/windsurf-next/skills",
                "~/.codeium/windsurf-insiders/skills",
                "~/.agents/skills",
            ],
            project_install_path: Some(".devin/skills"),
            project_discovery_paths: &[".devin/skills"],
            recursive_discovery_depth: 2,
        },
        AssistantDefinition {
            name: "DeepSeek Harness",
            ai_type: "skill",
            icon: "deepseek",
            global_install_path: "~/.dsh/skills",
            // DeepSeek Harness 原生目录优先，再回退共享的 ~/.agents/skills。
            global_discovery_paths: &["~/.dsh/skills", "~/.agents/skills"],
            project_install_path: Some(".dsh/skills"),
            project_discovery_paths: &[".dsh/skills"],
            recursive_discovery_depth: 2,
        },
        AssistantDefinition {
            name: "ZCode",
            ai_type: "skill",
            icon: "zcode",
            global_install_path: "~/.zcode/skills",
            global_discovery_paths: &["~/.zcode/skills", "~/.agents/skills"],
            project_install_path: Some(".zcode/skills"),
            project_discovery_paths: &[".zcode/skills"],
            recursive_discovery_depth: 2,
        },
        AssistantDefinition {
            name: "Kimi Code",
            ai_type: "skill",
            icon: "kimi",
            global_install_path: "~/.kimi-code/skills",
            // 启用固定走默认根 ~/.kimi-code/skills（与其他平台一致，不解析
            // KIMI_CODE_HOME 等环境变量），另读跨工具共享的 ~/.agents/skills。
            global_discovery_paths: &["~/.kimi-code/skills", "~/.agents/skills"],
            project_install_path: Some(".kimi-code/skills"),
            project_discovery_paths: &[".agents/skills", ".kimi-code/skills"],
            recursive_discovery_depth: 2,
        },
        AssistantDefinition {
            name: "Grok Build",
            ai_type: "skill",
            icon: "grok",
            global_install_path: "~/.grok/skills",
            global_discovery_paths: &["~/.grok/skills"],
            project_install_path: Some(".grok/skills"),
            project_discovery_paths: &[".grok/skills"],
            recursive_discovery_depth: 2,
        },
        AssistantDefinition {
            name: "Pi",
            ai_type: "skill",
            icon: "pi",
            global_install_path: "~/.pi/agent/skills",
            // Pi 原生目录优先，另读跨工具共享的 ~/.agents/skills（官方文档）。
            global_discovery_paths: &["~/.pi/agent/skills", "~/.agents/skills"],
            // Pi 的项目级技能目录就是共享的 .agents/skills（与 Codex 同一约定）。
            project_install_path: Some(".agents/skills"),
            project_discovery_paths: &[".agents/skills"],
            recursive_discovery_depth: 2,
        },
        AssistantDefinition {
            name: "Oh My Pi",
            ai_type: "skill",
            icon: "omp",
            global_install_path: "~/.omp/agent/skills",
            // omp 是 Pi 的 fork：agent 目录 ~/.omp/agent 由官方 dirs.ts 确认，
            // skills 元数据库也在该层。项目核验与物化要求所有平台都提供项目
            // 目录，故项目级沿用 fork 来源 Pi 的 .agents/skills 约定。
            global_discovery_paths: &["~/.omp/agent/skills", "~/.agents/skills"],
            project_install_path: Some(".agents/skills"),
            project_discovery_paths: &[".agents/skills"],
            recursive_discovery_depth: 2,
        },
        AssistantDefinition {
            name: "Hermes Agent",
            ai_type: "skill",
            icon: "hermes",
            global_install_path: "~/.hermes/skills",
            // Hermes 官方：~/.hermes/skills 是全局主目录；项目级读原生
            // .hermes/skills 与共享的 .agents/skills（项目根为最近的 .git 祖先）。
            global_discovery_paths: &["~/.hermes/skills"],
            project_install_path: Some(".hermes/skills"),
            project_discovery_paths: &[".agents/skills", ".hermes/skills"],
            recursive_discovery_depth: 2,
        },
        AssistantDefinition {
            name: "CodeBuddy",
            ai_type: "skill",
            icon: "codebuddy",
            global_install_path: "~/.codebuddy/skills",
            // 腾讯 CodeBuddy 与 WorkBuddy Code 共用的技能目录约定。
            global_discovery_paths: &["~/.codebuddy/skills"],
            project_install_path: Some(".codebuddy/skills"),
            project_discovery_paths: &[".codebuddy/skills"],
            recursive_discovery_depth: 2,
        },
        AssistantDefinition {
            name: "Antigravity",
            ai_type: "skill",
            icon: "antigravity",
            // Antigravity 的全局目录按发行版分化（IDE / CLI / config），其中
            // config 是三种发行版通用的唯一路径；项目级与 Codex 共用 .agents/skills。
            global_install_path: "~/.gemini/config/skills",
            global_discovery_paths: &[
                "~/.gemini/config/skills",
                "~/.gemini/antigravity/skills",
                "~/.gemini/antigravity-cli/skills",
            ],
            project_install_path: Some(".agents/skills"),
            project_discovery_paths: &[".agents/skills"],
            recursive_discovery_depth: 2,
        },
    ]
}

pub fn assistant_root_by_name(name: &str) -> Result<PathBuf, String> {
    assistant_definitions()
        .iter()
        .find(|assistant| assistant.name == name)
        .map(|assistant| assistant.global_install_root())
        .ok_or_else(|| format!("不支持的助手: {}", name))
}

pub fn project_skill_root_by_name(name: &str, project_path: &Path) -> Result<PathBuf, String> {
    assistant_definitions()
        .iter()
        .find(|assistant| assistant.name == name)
        .ok_or_else(|| format!("不支持的助手: {}", name))?
        .project_install_root(project_path)
        .ok_or_else(|| format!("{} 目前仅支持全局 Skills", name))
}

pub fn managed_skill_roots() -> Vec<PathBuf> {
    assistant_definitions()
        .iter()
        .flat_map(|assistant| assistant.global_discovery_roots())
        .collect()
}

pub fn is_managed_skill_path(path: &Path, roots: &[PathBuf]) -> bool {
    let Ok(canonical_path) = path.canonicalize() else {
        return false;
    };

    roots.iter().any(|root| {
        root.canonicalize()
            .map(|canonical_root| {
                canonical_path.starts_with(&canonical_root) && canonical_path != canonical_root
            })
            .unwrap_or(false)
    })
}

pub fn is_managed_link_entry_path(path: &Path, roots: &[PathBuf]) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    if path.file_name().is_none() {
        return false;
    }
    let Ok(canonical_parent) = parent.canonicalize() else {
        return false;
    };

    roots.iter().any(|root| {
        root.canonicalize()
            .map(|canonical_root| canonical_parent.starts_with(&canonical_root))
            .unwrap_or(false)
    })
}

pub fn git_base_dir(path: &Path) -> &Path {
    if path.is_file() {
        path.parent().unwrap_or(path)
    } else {
        path
    }
}

pub fn background_command(program: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut command = Command::new(program);
        command.creation_flags(CREATE_NO_WINDOW);
        command
    }
    #[cfg(not(windows))]
    {
        Command::new(program)
    }
}

pub fn git_output(path: &Path, args: &[&str]) -> Option<String> {
    let base = git_base_dir(path);
    let out = background_command("git")
        .args(args)
        .current_dir(base)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn find_git_repo_root(path: &Path) -> Option<PathBuf> {
    let base = git_base_dir(path);
    for ancestor in base.ancestors() {
        let git_entry = ancestor.join(".git");
        if git_entry.is_dir() || git_entry.is_file() {
            return Some(ancestor.to_path_buf());
        }
    }
    None
}

pub fn get_git_remote_url(path: &Path) -> Option<String> {
    let remote = git_output(path, &["config", "--get", "remote.origin.url"])?;
    if remote.is_empty() {
        None
    } else {
        Some(remote)
    }
}

pub fn has_git_upstream(path: &Path) -> bool {
    git_output(
        path,
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
    )
    .is_some()
}

pub fn git_count(path: &Path, spec: &str) -> u32 {
    git_output(path, &["rev-list", "--count", spec])
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0)
}

pub fn manifest_base_dir(path: &Path) -> &Path {
    if path.is_dir() {
        path
    } else {
        path.parent().unwrap_or(path)
    }
}

pub fn read_json_name_version(path: &Path) -> Option<(String, String)> {
    let content = fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&content).ok()?;
    let name = value.get("name")?.as_str()?.trim().to_string();
    let version = value
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if name.is_empty() {
        None
    } else {
        Some((name, version))
    }
}

pub fn read_pyproject_name_version(path: &Path) -> Option<(String, String)> {
    let content = fs::read_to_string(path).ok()?;
    let value: TomlValue = content.parse().ok()?;
    let project = value.get("project")?;
    let name = project.get("name")?.as_str()?.trim().to_string();
    let version = project
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if name.is_empty() {
        None
    } else {
        Some((name, version))
    }
}

pub fn detect_npm_package(path: &Path) -> Option<(String, String)> {
    read_json_name_version(&manifest_base_dir(path).join("package.json"))
}

pub fn detect_pip_package(path: &Path) -> Option<(String, String)> {
    read_pyproject_name_version(&manifest_base_dir(path).join("pyproject.toml"))
}

pub fn command_exists(cmd: &str) -> bool {
    let check = if cfg!(windows) {
        background_command("where").arg(cmd).output()
    } else {
        background_command("which").arg(cmd).output()
    };
    check.map(|o| o.status.success()).unwrap_or(false)
}

pub fn run_command_with_timeout(
    cmd: &str,
    args: &[&str],
    current_dir: Option<&Path>,
    timeout: Duration,
    envs: &[(&str, &str)],
) -> Result<Output, String> {
    run_command_with_options(
        cmd,
        args,
        current_dir,
        timeout,
        CommandOptions {
            envs,
            ..CommandOptions::default()
        },
    )
}

#[derive(Default)]
pub struct CommandOptions<'a> {
    pub envs: &'a [(&'a str, &'a str)],
    pub removed_envs: &'a [&'a str],
    pub removed_env_prefixes: &'a [&'a str],
    pub stdin: Option<&'a [u8]>,
}

pub fn run_command_with_options(
    cmd: &str,
    args: &[&str],
    current_dir: Option<&Path>,
    timeout: Duration,
    options: CommandOptions<'_>,
) -> Result<Output, String> {
    static CAPTURE_SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let capture_id = CAPTURE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let capture_root = std::env::temp_dir().join(format!(
        "skillmate-command-{}-{}-{}",
        std::process::id(),
        now_ms(),
        capture_id
    ));
    fs::create_dir_all(&capture_root).map_err(|error| error.to_string())?;
    let stdout_path = capture_root.join("stdout");
    let stderr_path = capture_root.join("stderr");
    let stdout_file = fs::File::create(&stdout_path).map_err(|error| error.to_string())?;
    let stderr_file = fs::File::create(&stderr_path).map_err(|error| error.to_string())?;
    let stdin_file = match options.stdin {
        Some(input) => {
            let path = capture_root.join("stdin");
            fs::write(&path, input).map_err(|error| error.to_string())?;
            Some(fs::File::open(path).map_err(|error| error.to_string())?)
        }
        None => None,
    };
    let mut command = background_command(cmd);
    command
        .args(args)
        .stdout(Stdio::from(stdout_file))
        .stderr(Stdio::from(stderr_file));
    if let Some(stdin_file) = stdin_file {
        command.stdin(Stdio::from(stdin_file));
    }
    if let Some(dir) = current_dir {
        command.current_dir(dir);
    }
    for key in options.removed_envs {
        command.env_remove(key);
    }
    for (key, _) in std::env::vars_os() {
        if options
            .removed_env_prefixes
            .iter()
            .any(|prefix| key.to_string_lossy().starts_with(prefix))
        {
            command.env_remove(key);
        }
    }
    for (key, value) in options.envs {
        command.env(key, value);
    }

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            let _ = fs::remove_dir_all(&capture_root);
            return Err(error.to_string());
        }
    };
    let start = Instant::now();
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) => break status,
            None if start.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = fs::remove_dir_all(&capture_root);
                return Err(format!("命令执行超时（{} 秒）", timeout.as_secs()));
            }
            None => sleep(Duration::from_millis(100)),
        }
    };
    let stdout = fs::read(&stdout_path).unwrap_or_default();
    let stderr = fs::read(&stderr_path).unwrap_or_default();
    let _ = fs::remove_dir_all(&capture_root);
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_path_unlinks_directory_symlink_without_deleting_target() {
        let root = std::env::temp_dir().join(format!("skillmate-remove-link-{}", generate_id()));
        let source = root.join("source");
        let link = root.join("link");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("SKILL.md"), "writer").unwrap();
        if !create_test_directory_symlink_or_skip(&source, &link) {
            let _ = fs::remove_dir_all(root);
            return;
        }

        remove_path(&link).unwrap();

        assert!(fs::symlink_metadata(&link).is_err());
        assert!(source.join("SKILL.md").is_file());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn gemini_uses_agent_skills_directories() {
        let project = Path::new("/tmp/example-project");
        let global = assistant_root_by_name("Gemini CLI").unwrap();
        let project_root = project_skill_root_by_name("Gemini CLI", project).unwrap();

        assert!(global.ends_with(".gemini/skills"));
        assert_eq!(project_root, project.join(".gemini/skills"));
    }

    #[test]
    fn gemini_discovers_shared_agents_directory() {
        let gemini = assistant_definitions()
            .iter()
            .find(|assistant| assistant.name == "Gemini CLI")
            .copied()
            .unwrap();
        let roots = gemini.global_discovery_roots().collect::<Vec<_>>();

        assert!(roots.iter().any(|root| root.ends_with(".gemini/skills")));
        assert!(roots.iter().any(|root| root.ends_with(".agents/skills")));
    }

    #[test]
    fn gemini_discovery_order_matches_upstream_precedence() {
        let gemini = assistant_definitions()
            .iter()
            .find(|assistant| assistant.name == "Gemini CLI")
            .unwrap();
        let roots = gemini.global_discovery_roots().collect::<Vec<_>>();

        assert!(roots[0].ends_with(".agents/skills"));
        assert!(roots[1].ends_with(".gemini/skills"));
    }

    #[test]
    fn pi_reads_the_shared_agents_directory() {
        let pi = assistant_definitions()
            .iter()
            .find(|assistant| assistant.name == "Pi")
            .copied()
            .unwrap();
        let roots = pi.global_discovery_roots().collect::<Vec<_>>();

        assert!(roots.iter().any(|root| root.ends_with(".pi/agent/skills")));
        assert!(roots.iter().any(|root| root.ends_with(".agents/skills")));
        // Pi 的项目级技能目录就是共享的 .agents/skills（官方文档）。
        let project = Path::new("/tmp/example-project");
        assert_eq!(
            pi.project_install_root(project).unwrap(),
            project.join(".agents/skills")
        );
    }

    #[test]
    fn antigravity_discovery_covers_every_flavour() {
        let antigravity = assistant_definitions()
            .iter()
            .find(|assistant| assistant.name == "Antigravity")
            .copied()
            .unwrap();
        let roots = antigravity.global_discovery_roots().collect::<Vec<_>>();

        assert!(roots
            .iter()
            .any(|root| root.ends_with(".gemini/config/skills")));
        assert!(roots
            .iter()
            .any(|root| root.ends_with(".gemini/antigravity/skills")));
        assert!(roots
            .iter()
            .any(|root| root.ends_with(".gemini/antigravity-cli/skills")));
        // 项目级三发行版通用：工作区根的 .agents/skills。
        let project = Path::new("/tmp/example-project");
        assert_eq!(
            antigravity.project_install_root(project).unwrap(),
            project.join(".agents/skills")
        );
    }

    #[test]
    fn hermes_reads_native_and_shared_project_directories() {
        let hermes = assistant_definitions()
            .iter()
            .find(|assistant| assistant.name == "Hermes Agent")
            .copied()
            .unwrap();

        assert!(hermes.global_install_root().ends_with(".hermes/skills"));
        let project = Path::new("/tmp/example-project");
        let project_roots = hermes.project_discovery_roots(project).collect::<Vec<_>>();

        assert!(project_roots
            .iter()
            .any(|root| root.ends_with(".hermes/skills")));
        assert!(project_roots
            .iter()
            .any(|root| root.ends_with(".agents/skills")));
    }

    #[test]
    fn oh_my_pi_installs_to_the_shared_agents_directory() {
        let omp = assistant_definitions()
            .iter()
            .find(|assistant| assistant.name == "Oh My Pi")
            .copied()
            .unwrap();

        assert!(omp.global_install_root().ends_with(".omp/agent/skills"));
        // 项目核验与物化要求所有平台都有项目目录：omp 沿用 fork 来源 Pi 的
        // .agents/skills 约定。
        let project = Path::new("/tmp/example-project");
        assert_eq!(
            omp.project_install_root(project).unwrap(),
            project.join(".agents/skills")
        );
        let project_roots = omp.project_discovery_roots(project).collect::<Vec<_>>();
        assert!(project_roots
            .iter()
            .any(|root| root.ends_with(".agents/skills")));
    }

    #[test]
    fn assistant_path_matrix_matches_upstream_conventions() {
        struct ExpectedPaths {
            name: &'static str,
            icon: &'static str,
            global_install: &'static str,
            global_discovery: &'static [&'static str],
            project_install: Option<&'static str>,
            project_discovery: &'static [&'static str],
        }

        let project = Path::new("/tmp/example-project");
        let expected = [
            ExpectedPaths {
                name: "Claude Code",
                icon: "claude",
                global_install: ".claude/skills",
                global_discovery: &[".claude/skills"],
                project_install: Some(".claude/skills"),
                project_discovery: &[".claude/skills"],
            },
            ExpectedPaths {
                name: "Codex",
                icon: "codex",
                global_install: ".agents/skills",
                global_discovery: &[".agents/skills", ".codex/skills"],
                project_install: Some(".agents/skills"),
                project_discovery: &[".agents/skills"],
            },
            ExpectedPaths {
                name: "OpenClaw",
                icon: "openclaw",
                global_install: ".openclaw/skills",
                global_discovery: &[".openclaw/skills", ".agents/skills"],
                project_install: Some("skills"),
                project_discovery: &["skills"],
            },
            ExpectedPaths {
                name: "Gemini CLI",
                icon: "gemini",
                global_install: ".gemini/skills",
                global_discovery: &[".gemini/skills", ".agents/skills"],
                project_install: Some(".gemini/skills"),
                project_discovery: &[".agents/skills", ".gemini/skills"],
            },
            ExpectedPaths {
                name: "Cursor",
                icon: "cursor",
                global_install: ".cursor/skills",
                global_discovery: &[".cursor/skills"],
                project_install: Some(".cursor/skills"),
                project_discovery: &[".agents/skills", ".cursor/skills"],
            },
            ExpectedPaths {
                name: "OpenCode",
                icon: "opencode",
                global_install: ".config/opencode/skills",
                global_discovery: &[".config/opencode/skills"],
                project_install: Some(".opencode/skills"),
                project_discovery: &[".agents/skills", ".opencode/skills"],
            },
            ExpectedPaths {
                name: "GitHub Copilot",
                icon: "copilot",
                global_install: ".copilot/skills",
                global_discovery: &[".copilot/skills"],
                project_install: Some(".github/skills"),
                project_discovery: &[".agents/skills", ".github/skills"],
            },
            ExpectedPaths {
                name: "Devin",
                icon: "devin",
                global_install: ".config/devin/skills",
                global_discovery: &[
                    ".config/devin/skills",
                    ".codeium/windsurf/skills",
                    ".codeium/windsurf-next/skills",
                    ".codeium/windsurf-insiders/skills",
                    ".agents/skills",
                ],
                project_install: Some(".devin/skills"),
                project_discovery: &[".devin/skills"],
            },
            ExpectedPaths {
                name: "DeepSeek Harness",
                icon: "deepseek",
                global_install: ".dsh/skills",
                global_discovery: &[".dsh/skills", ".agents/skills"],
                project_install: Some(".dsh/skills"),
                project_discovery: &[".dsh/skills"],
            },
            ExpectedPaths {
                name: "ZCode",
                icon: "zcode",
                global_install: ".zcode/skills",
                global_discovery: &[".zcode/skills", ".agents/skills"],
                project_install: Some(".zcode/skills"),
                project_discovery: &[".zcode/skills"],
            },
            ExpectedPaths {
                name: "Kimi Code",
                icon: "kimi",
                global_install: ".kimi-code/skills",
                global_discovery: &[".kimi-code/skills", ".agents/skills"],
                project_install: Some(".kimi-code/skills"),
                project_discovery: &[".agents/skills", ".kimi-code/skills"],
            },
            ExpectedPaths {
                name: "Grok Build",
                icon: "grok",
                global_install: ".grok/skills",
                global_discovery: &[".grok/skills"],
                project_install: Some(".grok/skills"),
                project_discovery: &[".grok/skills"],
            },
            ExpectedPaths {
                name: "Pi",
                icon: "pi",
                global_install: ".pi/agent/skills",
                global_discovery: &[".pi/agent/skills", ".agents/skills"],
                project_install: Some(".agents/skills"),
                project_discovery: &[".agents/skills"],
            },
            ExpectedPaths {
                name: "Oh My Pi",
                icon: "omp",
                global_install: ".omp/agent/skills",
                global_discovery: &[".omp/agent/skills", ".agents/skills"],
                project_install: Some(".agents/skills"),
                project_discovery: &[".agents/skills"],
            },
            ExpectedPaths {
                name: "Hermes Agent",
                icon: "hermes",
                global_install: ".hermes/skills",
                global_discovery: &[".hermes/skills"],
                project_install: Some(".hermes/skills"),
                project_discovery: &[".agents/skills", ".hermes/skills"],
            },
            ExpectedPaths {
                name: "CodeBuddy",
                icon: "codebuddy",
                global_install: ".codebuddy/skills",
                global_discovery: &[".codebuddy/skills"],
                project_install: Some(".codebuddy/skills"),
                project_discovery: &[".codebuddy/skills"],
            },
            ExpectedPaths {
                name: "Antigravity",
                icon: "antigravity",
                global_install: ".gemini/config/skills",
                global_discovery: &[
                    ".gemini/config/skills",
                    ".gemini/antigravity/skills",
                    ".gemini/antigravity-cli/skills",
                ],
                project_install: Some(".agents/skills"),
                project_discovery: &[".agents/skills"],
            },
        ];

        assert_eq!(assistant_definitions().len(), expected.len());

        for expected in expected {
            let assistant = assistant_definitions()
                .iter()
                .find(|assistant| assistant.name == expected.name)
                .copied()
                .unwrap();
            assert_eq!(assistant.icon, expected.icon);
            assert!(assistant
                .global_install_root()
                .ends_with(expected.global_install));
            let discovery = assistant.global_discovery_roots().collect::<Vec<_>>();
            assert_eq!(discovery.len(), expected.global_discovery.len());
            for path in expected.global_discovery {
                assert!(discovery.iter().any(|root| root.ends_with(path)));
            }
            assert_eq!(
                assistant.project_install_root(project),
                expected.project_install.map(|path| project.join(path))
            );
            let project_discovery = assistant
                .project_discovery_roots(project)
                .collect::<Vec<_>>();
            assert_eq!(project_discovery.len(), expected.project_discovery.len());
            for path in expected.project_discovery {
                assert!(project_discovery.iter().any(|root| root.ends_with(path)));
            }
        }
    }

    #[test]
    #[cfg(unix)]
    fn command_timeout_capture_handles_output_larger_than_pipe_buffer() {
        let output = run_command_with_timeout(
            "sh",
            &[
                "-c",
                "i=0; while [ $i -lt 20000 ]; do echo 1234567890; i=$((i+1)); done",
            ],
            None,
            Duration::from_secs(5),
            &[],
        )
        .unwrap();

        assert!(output.status.success());
        assert!(output.stdout.len() > 100_000);
    }

    #[test]
    fn git_root_is_found_from_filesystem_without_invoking_repository_children() {
        let root = std::env::temp_dir().join(format!("skillmate-git-root-{}", generate_id()));
        let skill = root.join("skills/writer");
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::create_dir_all(&skill).unwrap();

        assert_eq!(find_git_repo_root(&skill).as_deref(), Some(root.as_path()));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn generated_ids_remain_unique_during_burst_writes() {
        let ids = (0..1_000)
            .map(|_| generate_id())
            .collect::<std::collections::HashSet<_>>();

        assert_eq!(ids.len(), 1_000);
    }
}
