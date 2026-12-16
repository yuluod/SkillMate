//! NSH 原生桥接，命令签名供自动生成 TypeScript 类型。

use nsh_core::prelude::*;
use skillmate_core as sm;

fn state() -> &'static sm::AppState {
    static STATE: std::sync::OnceLock<sm::AppState> = std::sync::OnceLock::new();
    STATE.get_or_init(sm::AppState::initialize)
}

#[native_module("skillmate/native")]
fn native(registry: &mut Registry) {
    sm::select_data_profile(sm::DataProfile::Nsh).expect("NSH 必须在访问数据之前选择独立目录");
    registry.module::<Library>();
}

#[derive(JsObject)]
pub struct SkillDto {
    pub id: String,
    pub name: String,
    pub path: String,
    #[prop(rename = "skill_type")]
    pub skill_type: String,
    pub source: String,
    #[prop(rename = "source_type")]
    pub source_type: String,
    #[prop(rename = "content_source")]
    pub content_source: String,
    pub manager: String,
    #[prop(rename = "update_strategy")]
    pub update_strategy: String,
    pub size: String,
    pub modified: String,
    pub tags: Vec<String>,
    pub description: String,
    pub version: String,
    #[prop(rename = "content_hash")]
    pub content_hash: String,
    #[prop(rename = "upstream_url")]
    pub upstream_url: String,
    #[prop(rename = "has_update")]
    pub has_update: bool,
    #[prop(rename = "origin_kind")]
    pub origin_kind: String,
    #[prop(rename = "origin_locator")]
    pub origin_locator: String,
    #[prop(rename = "resolved_locator")]
    pub resolved_locator: String,
    #[prop(rename = "tracking_ref")]
    pub tracking_ref: String,
    #[prop(rename = "installed_ref")]
    pub installed_ref: String,
    #[prop(rename = "latest_ref")]
    pub latest_ref: String,
    #[prop(rename = "sync_state")]
    pub sync_state: String,
    #[prop(rename = "sync_message")]
    pub sync_message: String,
    #[prop(rename = "lag_count")]
    pub lag_count: u32,
    #[prop(rename = "managed_by_app")]
    pub managed_by_app: bool,
    #[prop(rename = "can_check")]
    pub can_check: bool,
    #[prop(rename = "can_sync")]
    pub can_sync: bool,
    #[prop(rename = "symlink_source")]
    pub symlink_source: Option<String>,
    #[prop(rename = "structure_status")]
    pub structure_status: String,
    #[prop(rename = "structure_features")]
    pub structure_features: Vec<String>,
    #[prop(rename = "structure_warnings")]
    pub structure_warnings: Vec<String>,
    #[prop(rename = "manifest_title")]
    pub manifest_title: Option<String>,
    #[prop(rename = "manifest_description")]
    pub manifest_description: Option<String>,
}

impl From<&sm::Skill> for SkillDto {
    fn from(skill: &sm::Skill) -> Self {
        SkillDto {
            id: skill.inventory.id.clone(),
            name: skill.inventory.name.clone(),
            path: skill.inventory.path.clone(),
            skill_type: skill.inventory.skill_type.clone(),
            source: skill.inventory.source.clone(),
            source_type: skill.inventory.source_type.clone(),
            content_source: skill.inventory.content_source.clone(),
            manager: skill.inventory.manager.clone(),
            update_strategy: skill.inventory.update_strategy.clone(),
            size: skill.inventory.size.clone(),
            modified: skill.inventory.modified.clone(),
            tags: skill.inventory.tags.clone(),
            description: skill.inventory.description.clone(),
            version: skill.inventory.version.clone(),
            content_hash: skill.inventory.content_hash.clone(),
            upstream_url: skill.origin.upstream_url.clone(),
            has_update: skill.origin.has_update,
            origin_kind: skill.origin.origin_kind.clone(),
            origin_locator: skill.origin.origin_locator.clone(),
            resolved_locator: skill.origin.resolved_locator.clone(),
            tracking_ref: skill.origin.tracking_ref.clone(),
            installed_ref: skill.origin.installed_ref.clone(),
            latest_ref: skill.origin.latest_ref.clone(),
            sync_state: skill.origin.sync_state.clone(),
            sync_message: skill.origin.sync_message.clone(),
            lag_count: skill.origin.lag_count,
            managed_by_app: skill.origin.managed_by_app,
            can_check: skill.origin.can_check,
            can_sync: skill.origin.can_sync,
            symlink_source: skill.origin.symlink_source.clone(),
            structure_status: skill.structure.structure_status.clone(),
            structure_features: skill.structure.structure_features.clone(),
            structure_warnings: skill.structure.structure_warnings.clone(),
            manifest_title: skill.structure.manifest_title.clone(),
            manifest_description: skill.structure.manifest_description.clone(),
        }
    }
}

#[derive(JsObject)]
pub struct DiagnosticDto {
    pub path: String,
    pub code: String,
    pub message: String,
}

#[derive(JsObject)]
pub struct AssistantDto {
    pub name: String,
    pub path: String,
    #[prop(rename = "ai_type")]
    pub ai_type: String,
    pub icon: String,
    pub exists: bool,
    #[prop(rename = "supports_project_skills")]
    pub supports_project_skills: bool,
    pub skills: Vec<SkillDto>,
    pub diagnostics: Vec<DiagnosticDto>,
}

impl From<&sm::AIAssistant> for AssistantDto {
    fn from(assistant: &sm::AIAssistant) -> Self {
        AssistantDto {
            name: assistant.name.clone(),
            path: assistant.path.clone(),
            ai_type: assistant.ai_type.clone(),
            icon: assistant.icon.clone(),
            exists: assistant.exists,
            supports_project_skills: assistant.supports_project_skills,
            skills: assistant.skills.iter().map(SkillDto::from).collect(),
            diagnostics: assistant
                .diagnostics
                .iter()
                .map(|item| DiagnosticDto {
                    path: item.path.clone(),
                    code: item.code.clone(),
                    message: item.message.clone(),
                })
                .collect(),
        }
    }
}

#[derive(JsObject)]
pub struct DashboardDto {
    pub assistants: Vec<AssistantDto>,
    #[prop(rename = "library_skills")]
    pub library_skills: Vec<SkillDto>,
}

#[derive(JsObject)]
pub struct TagDto {
    pub id: String,
    pub name: String,
    pub color: String,
}

impl From<&sm::Tag> for TagDto {
    fn from(tag: &sm::Tag) -> Self {
        TagDto {
            id: tag.id.clone(),
            name: tag.name.clone(),
            color: tag.color.clone(),
        }
    }
}

#[derive(JsObject)]
pub struct ScenarioDto {
    pub id: String,
    pub name: String,
    pub description: String,
    #[prop(rename = "skill_ids")]
    pub skill_ids: Vec<String>,
    #[prop(rename = "created_at")]
    pub created_at: String,
}

impl From<&sm::Scenario> for ScenarioDto {
    fn from(scenario: &sm::Scenario) -> Self {
        ScenarioDto {
            id: scenario.id.clone(),
            name: scenario.name.clone(),
            description: scenario.description.clone(),
            skill_ids: scenario.skill_ids.clone(),
            created_at: scenario.created_at.clone(),
        }
    }
}

fn json_string<T: serde::Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string(value).map_err(|error| error.to_string())
}

/// SkillMate 浏览数据:扫描助手目录与统一库。
#[module]
pub struct Library;

// 方法名沿用 Tauri 版命令的 camelCase,作为 TSX 侧的稳定 API 面。
#[allow(non_snake_case)]
#[module]
impl Library {
    /// 扫描全部助手目录与统一库,返回概览所需清单(含诊断信息)。
    pub async fn loadDashboard() -> Result<DashboardDto, String> {
        let (assistants, library_skills) = sm::dashboard_inventory()?;
        Ok(DashboardDto {
            assistants: assistants.iter().map(AssistantDto::from).collect(),
            library_skills: library_skills.iter().map(SkillDto::from).collect(),
        })
    }

    /// 读取指定 Skill 的入口文档预览(仅已发现或受管路径)。
    pub async fn getSkillReadme(path: String) -> Result<String, String> {
        sm::get_skill_readme(state(), path)
    }

    /// 结构校验报告(JSON,仅已发现或受管路径)。
    pub async fn inspectSkillValidation(path: String) -> Result<String, String> {
        json_string(&sm::inspect_skill_validation(state(), path)?)
    }

    /// 已知路径正文搜索;超过上限时置 truncated(JSON)。
    pub async fn searchSkillBodies(paths: Vec<String>, query: String) -> Result<String, String> {
        json_string(&sm::search_skill_bodies(state(), paths, query)?)
    }

    /// 统一库设置(JSON)。
    pub async fn getLibrarySettings() -> Result<String, String> {
        json_string(&sm::get_library_settings()?)
    }

    /// 安装策略(JSON)。
    pub async fn getInstallPolicy() -> Result<String, String> {
        json_string(&sm::get_install_policy(state())?)
    }

    /// 全部标签。
    pub async fn getAllTags() -> Result<Vec<TagDto>, String> {
        Ok(sm::get_all_tags(state())?
            .iter()
            .map(TagDto::from)
            .collect())
    }

    /// 全部场景。
    pub async fn getScenarios() -> Result<Vec<ScenarioDto>, String> {
        Ok(sm::get_scenarios(state())?
            .iter()
            .map(ScenarioDto::from)
            .collect())
    }

    /// 启动维护:数据库迁移/事务恢复 + 撤销暂存区恢复。
    pub async fn initialize() -> Result<bool, String> {
        state().check_ready()?;
        Ok(true)
    }

    /// 安装预览(添加/启用共用;JSON InstallPreview)。
    pub async fn previewInstallSkill(
        package_value: String,
        source: String,
        assistant_name: String,
        install_mode: Option<String>,
        project_path: Option<String>,
        selected_skill_paths: Option<Vec<String>>,
        preferred_skill_id: Option<String>,
    ) -> Result<String, String> {
        json_string(&sm::preview_install_skill(sm::InstallPreviewOptions {
            package: package_value,
            source,
            assistant_name,
            install_mode,
            project_path,
            selected_skill_paths,
            preferred_skill_id,
        })?)
    }

    /// 执行安装/启用(plan_token 两段式;JSON InstallResult)。
    #[allow(clippy::too_many_arguments, reason = "保持 NSH 已生成的位置参数接口")]
    pub async fn installSkill(
        package_value: String,
        source: String,
        assistant_name: String,
        install_mode: Option<String>,
        project_path: Option<String>,
        selected_skill_paths: Option<Vec<String>>,
        preferred_skill_id: Option<String>,
        plan_token: Option<String>,
    ) -> Result<String, String> {
        json_string(&sm::install_skill(sm::InstallSkillRequest {
            package: package_value,
            source,
            assistant_name,
            install_mode,
            project_path,
            selected_skill_paths,
            preferred_skill_id,
            plan_token,
        }))
    }

    /// 接管预览(JSON InstallPreview)。
    pub async fn previewAdoptSkill(
        path: String,
        assistant_name: String,
        project_path: Option<String>,
    ) -> Result<String, String> {
        json_string(&sm::preview_adopt_skill(
            path,
            assistant_name,
            project_path,
        )?)
    }

    /// 执行接管(JSON InstallResult)。
    pub async fn adoptSkill(
        path: String,
        assistant_name: String,
        project_path: Option<String>,
        plan_token: Option<String>,
    ) -> Result<String, String> {
        json_string(&sm::adopt_skill(
            path,
            assistant_name,
            project_path,
            plan_token,
        )?)
    }

    /// 停用(解除受管启用连接)。
    pub async fn unlinkSymlinkSkill(path: String) -> Result<String, String> {
        sm::unlink_symlink_skill(path)
    }

    /// 删除受管 Skill。
    pub async fn deleteSkill(path: String) -> Result<String, String> {
        sm::delete_skill(path)
    }

    /// 可撤销删除(JSON TrashReceipt)。
    pub async fn trashSkill(path: String) -> Result<String, String> {
        json_string(&sm::trash_skill(state(), path)?)
    }

    /// 撤销暂存清单(JSON Vec<TrashReceipt>)。
    pub async fn listTrashedSkills() -> Result<String, String> {
        json_string(&sm::list_trashed_skills(state())?)
    }

    /// 撤销删除。
    pub async fn restoreTrashedSkill(token: String) -> Result<String, String> {
        sm::restore_trashed_skill(state(), token)
    }

    /// 清除撤销条目。
    pub async fn purgeTrashedSkill(token: String) -> Result<bool, String> {
        sm::purge_trashed_skill(state(), token)
    }

    /// 单个来源检查(JSON 同步信息,camelCase)。
    pub async fn checkUpdate(path: String, force: Option<bool>) -> Result<String, String> {
        json_string(&sm::check_update(path, force))
    }

    /// 批量来源检查(JSON 数组)。
    pub async fn checkUpdates(paths: Vec<String>, force: Option<bool>) -> Result<String, String> {
        json_string(&sm::check_updates(paths, force)?)
    }

    /// 更新预览(JSON UpdatePreview)。
    pub async fn previewSkillUpdate(path: String) -> Result<String, String> {
        json_string(&sm::preview_skill_update(path)?)
    }

    /// 执行更新(plan_token 两段式)。
    pub async fn updateFromUpstream(
        path: String,
        plan_token: Option<String>,
    ) -> Result<String, String> {
        sm::update_from_upstream(path, plan_token)
    }

    /// 标记可疑指令已审阅。
    pub async fn reviewSuspiciousFinding(
        kind: String,
        file: String,
        line: usize,
        excerpt: String,
        fingerprint: String,
    ) -> Result<(), String> {
        sm::review_suspicious_finding(kind, file, line, excerpt, fingerprint)
    }

    // ---- 模板创建 / 忽略标记 / 更新快照回滚 ----
    /// 校验模板草稿(JSON SkillDraftValidation)。
    pub async fn validateSkillDraft(name: String, description: String) -> Result<String, String> {
        json_string(&sm::validate_skill_draft(state(), name, description)?)
    }

    /// 从模板创建新 Skill 并入库(返回路径)。
    pub async fn createLibrarySkill(
        name: String,
        description: String,
        locale: Option<String>,
    ) -> Result<String, String> {
        sm::create_library_skill(name, description, locale)
    }

    /// 标记/取消忽略外部条目。
    pub async fn setSkillIgnore(skill_path: String, ignored: bool) -> Result<String, String> {
        sm::set_skill_ignore(skill_path, ignored)
    }

    /// 已忽略路径清单。
    pub async fn listIgnoredSkills() -> Result<Vec<String>, String> {
        sm::list_ignored_skills(state())
    }

    /// 更新快照清单(JSON Vec<SkillSnapshot>)。
    pub async fn listSkillSnapshots(path: String) -> Result<String, String> {
        json_string(&sm::list_skill_snapshots(path)?)
    }

    /// 回滚预览(JSON UpdatePreview,camelCase)。
    pub async fn previewSkillRollback(path: String) -> Result<String, String> {
        json_string(&sm::preview_skill_rollback(path)?)
    }

    /// 执行回滚(plan_token 两段式)。
    pub async fn applySkillRollback(
        path: String,
        plan_token: Option<String>,
    ) -> Result<String, String> {
        sm::apply_skill_rollback(path, plan_token)
    }

    // ---- 组织:标签/场景 ----
    /// 新增标签。
    pub async fn addTag(name: String, color: String) -> Result<String, String> {
        json_string(&sm::add_tag(name, color)?)
    }

    /// 更新标签名称与颜色。
    pub async fn updateTag(tag_id: String, name: String, color: String) -> Result<String, String> {
        json_string(&sm::update_tag(tag_id, name, color)?)
    }

    /// 删除标签(级联清理映射)。
    pub async fn deleteTag(tag_id: String) -> Result<String, String> {
        sm::delete_tag(tag_id)
    }

    /// 覆盖写入某 Skill 的标签集合。
    pub async fn updateSkillTags(skill_path: String, tags: Vec<String>) -> Result<String, String> {
        sm::update_skill_tags(skill_path, tags)
    }

    /// 新建场景。
    pub async fn createScenario(
        name: String,
        description: String,
        skill_ids: Vec<String>,
    ) -> Result<String, String> {
        json_string(&sm::create_scenario(name, description, skill_ids)?)
    }

    /// 删除场景。
    pub async fn deleteScenario(scenario_id: String) -> Result<String, String> {
        sm::delete_scenario(scenario_id)
    }

    // ---- 漂移同步 / 物化 ----
    /// 多副本漂移同步预览(JSON)。
    pub async fn previewSyncSkillCopies(
        source_path: String,
        target_paths: Vec<String>,
    ) -> Result<String, String> {
        json_string(&sm::preview_sync_skill_copies(source_path, target_paths)?)
    }

    /// 执行漂移同步(plan_token 两段式)。
    pub async fn syncSkillCopies(
        source_path: String,
        target_paths: Vec<String>,
        plan_token: Option<String>,
    ) -> Result<String, String> {
        sm::sync_skill_copies(source_path, target_paths, plan_token)
    }

    /// 项目软链转独立副本预览(JSON InstallPreview)。
    pub async fn previewMaterializeSkill(
        path: String,
        assistant_name: String,
        project_path: String,
    ) -> Result<String, String> {
        json_string(&sm::preview_materialize_skill(
            path,
            assistant_name,
            project_path,
        )?)
    }

    /// 执行物化(JSON InstallResult)。
    pub async fn materializeSkill(
        path: String,
        assistant_name: String,
        project_path: String,
        plan_token: Option<String>,
    ) -> Result<String, String> {
        json_string(&sm::materialize_skill(
            path,
            assistant_name,
            project_path,
            plan_token,
        )?)
    }

    // ---- 项目核验 / 来源识别 ----
    /// 项目级 Skill 生效检查(JSON ProjectInspection)。
    pub async fn inspectProject(project_path: String) -> Result<String, String> {
        json_string(&sm::inspect_project(project_path)?)
    }

    /// 各助手项目级目标目录预览(JSON)。
    pub async fn previewProjectSkillTargets(project_path: String) -> Result<String, String> {
        json_string(&sm::preview_project_skill_targets(project_path)?)
    }

    /// 输入来源识别(JSON InstallDetection)。
    pub fn detectInstallSource(input: String) -> Result<String, String> {
        json_string(&sm::detect_install_source(input))
    }

    // ---- 市场 / 打开 ----
    /// 市场搜索(JSON MarketSearchResponse)。
    pub async fn searchMarket(source: String, query: String) -> Result<String, String> {
        json_string(&sm::search_market(source, query)?)
    }

    /// 打开受支持的外部链接。
    pub fn openExternalUrl(url: String) -> Result<(), String> {
        let url = url.trim();
        if !(url.starts_with("https://github.com/") || url.starts_with("https://skills.sh/")) {
            return Err("只允许打开受支持的 Skill 来源".to_string());
        }
        #[cfg(target_os = "windows")]
        {
            std::process::Command::new("explorer")
                .arg(url)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open")
                .arg(url)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        #[cfg(target_os = "linux")]
        {
            std::process::Command::new("xdg-open")
                .arg(url)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// 打开受管目录。
    pub async fn openFolder(path: String) -> Result<(), String> {
        let target = sm::openable_folder(state(), &path)?;
        #[cfg(target_os = "windows")]
        {
            std::process::Command::new("explorer")
                .arg(&target)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open")
                .arg(&target)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        #[cfg(target_os = "linux")]
        {
            std::process::Command::new("xdg-open")
                .arg(&target)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    // ---- 导入导出 ----
    /// 导出完整库(JSON 文件)。
    pub async fn exportLibrary(path: String) -> Result<String, String> {
        sm::export_library(path)
    }

    /// 导入库预览(JSON ImportPreview)。
    pub async fn previewImportLibrary(
        path: String,
        mode: Option<String>,
    ) -> Result<String, String> {
        json_string(&sm::preview_import_library(state(), path, mode)?)
    }

    /// 执行导入(plan_token 两段式)。
    pub async fn importLibrary(
        path: String,
        mode: Option<String>,
        plan_token: Option<String>,
    ) -> Result<String, String> {
        sm::import_library(path, mode, plan_token)
    }

    /// 导出场景清单(JSON 文件)。
    pub async fn exportScenarioManifest(path: String) -> Result<String, String> {
        sm::export_scenario_manifest(path)
    }

    /// 场景清单导入预览(JSON ScenarioManifestPreview)。
    pub async fn previewImportScenarioManifest(
        path: String,
        mode: Option<String>,
    ) -> Result<String, String> {
        json_string(&sm::preview_import_scenario_manifest(state(), path, mode)?)
    }

    /// 执行场景清单导入(plan_token 两段式)。
    pub async fn importScenarioManifest(
        path: String,
        mode: Option<String>,
        plan_token: Option<String>,
    ) -> Result<String, String> {
        sm::import_scenario_manifest(path, mode, plan_token)
    }

    /// 导出全局环境清单(skillmate.toml)。
    pub async fn exportSkillmateManifest(path: String) -> Result<String, String> {
        sm::export_skillmate_manifest(path)
    }

    /// 导出项目环境清单。
    pub async fn exportProjectSkillmateManifest(project_path: String) -> Result<String, String> {
        sm::export_project_skillmate_manifest(project_path)
    }

    /// 环境清单应用预览(JSON SkillMateManifestPreview)。
    pub async fn previewApplySkillmateManifest(path: String) -> Result<String, String> {
        json_string(&sm::preview_apply_skillmate_manifest(path)?)
    }

    /// 执行环境清单(plan_token 两段式)。
    pub async fn applySkillmateManifest(
        path: String,
        plan_token: Option<String>,
    ) -> Result<String, String> {
        sm::apply_skillmate_manifest(path, plan_token)
    }

    // ---- 技能集 Profile ----
    /// 全部技能集(JSON SkillSetProfileStore)。
    pub fn getSkillProfiles() -> Result<String, String> {
        json_string(&sm::get_skill_profiles()?)
    }

    /// 保存当前选择为技能集(JSON SkillSetProfileStore)。
    pub async fn saveCurrentSkillProfile(
        name: String,
        description: String,
    ) -> Result<String, String> {
        json_string(&sm::save_current_skill_profile(name, description)?)
    }

    /// 技能集应用预览(JSON SkillSetProfilePreview)。
    pub async fn previewApplySkillProfile(profile_id: String) -> Result<String, String> {
        json_string(&sm::preview_apply_skill_profile(profile_id)?)
    }

    /// 执行技能集应用(plan_token 两段式)。
    pub async fn applySkillProfile(
        profile_id: String,
        plan_token: Option<String>,
    ) -> Result<String, String> {
        sm::apply_skill_profile(profile_id, plan_token)
    }

    /// 回滚技能集。
    pub async fn rollbackSkillProfile() -> Result<String, String> {
        sm::rollback_skill_profile()
    }

    // ---- 设置写 ----
    /// 更新统一库位置。
    pub async fn setLibraryRoot(path: String) -> Result<String, String> {
        json_string(&sm::set_library_root(path)?)
    }

    /// 保存安装策略(JSON InstallPolicyConfig)。
    pub fn setInstallPolicy(config_json: String) -> Result<String, String> {
        json_string(&sm::set_install_policy(
            serde_json::from_str(&config_json).map_err(|error| error.to_string())?,
        )?)
    }

    /// Git 备份配置(JSON GitBackup)。
    pub async fn getGitBackup() -> Result<String, String> {
        json_string(&sm::get_git_backup(state())?)
    }

    /// 配置 Git 备份。
    pub async fn setupGitBackup(
        repo_path: String,
        remote_url: String,
        branch: String,
    ) -> Result<String, String> {
        sm::setup_git_backup(repo_path, remote_url, branch)
    }

    /// 立即同步到 Git 备份。
    pub async fn syncToGit(message: String) -> Result<String, String> {
        sm::sync_to_git(message)
    }
}
