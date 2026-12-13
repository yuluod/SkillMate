mod app_core;
mod claude_marketplace;
pub mod cli;
mod database;
mod finding_review;
mod git_backup;
mod install_policy;
mod library_config;
mod library_manifest;
mod managed_installation;
mod managed_state;
mod market;
mod operation_coordinator;
mod operation_plan;
mod organization_commands;
mod project_inspection;
mod scenario_manifest;
mod skill_adoption;
mod skill_doctor;
mod skill_drift;
mod skill_ignore;
mod skill_install;
mod skill_install_source;
mod skill_inventory;
mod skill_library;
mod skill_materialization;
mod skill_model;
mod skill_orchestration;
mod skill_origin;
mod skill_package;
mod skill_profile;
mod skill_reconcile;
mod skill_snapshot;
mod skill_structure;
mod skill_template;
mod skill_trash;
mod skillmate_manifest;
mod update_preview;

pub use git_backup::GitBackup;
pub use install_policy::InstallPolicyConfig;
pub use library_config::LibrarySettings;
pub use library_manifest::ImportPreview;
pub use market::MarketSearchResponse;
pub use project_inspection::ProjectInspection;
pub use scenario_manifest::ScenarioManifestPreview;
pub use skill_drift::DriftSyncPreview;
pub use skill_install::{InstallPreview, InstallResult};
pub use skill_install_source::InstallDetection;
pub use skill_model::{
    AIAssistant, ProjectSkillTargetPreview, Skill, SkillInventoryFields, SkillOriginFields,
    SkillScanDiagnostic, SkillStructureFields,
};
pub use skill_profile::{SkillSetProfilePreview, SkillSetProfileStore};
pub use skill_snapshot::SkillSnapshot;
pub use skill_structure::SkillValidationReport;
pub use skill_template::SkillDraftValidation;
pub use skill_trash::TrashReceipt;
pub use skillmate_manifest::SkillMateManifestPreview;
pub use update_preview::UpdatePreview;

use app_core::{
    assistant_root_by_name, expand_path, managed_skill_roots, now_ms, project_skill_root_by_name,
};
use database::{database_initialization_error, remember_database_initialization_error};

use install_policy::{
    evaluate_install_policy, load_install_policy, policy_failure_decision, save_install_policy,
    InstallPolicyInput,
};

use library_manifest::{
    build_library_export, merge_imported_library, preview_imported_library, read_library_export,
    write_library_export,
};
use managed_installation::{
    cleanup_skill_metadata, find_managed_installation, is_explicitly_managed,
    list_managed_installations, record_managed_path, refresh_managed_installation,
    verify_managed_content_unchanged,
};
use operation_coordinator::{
    check_skill_update, check_skill_updates, initialize_managed_database, is_known_skill_path,
    run_exclusive_operation,
};
use operation_plan::verify_operation_plan;
pub use organization_commands::{
    add_tag, create_scenario, delete_scenario, delete_tag, get_all_tags, get_scenarios,
    list_ignored_skills, set_skill_ignore, update_skill_tags, update_tag, Scenario, Tag,
};
use organization_commands::{get_all_tags_from_db, get_scenarios_from_db};
use project_inspection::inspect_project_skills;
use rusqlite::Connection;
use scenario_manifest::{
    build_scenario_manifest, merge_scenario_manifest, preview_scenario_manifest,
    read_scenario_manifest, write_scenario_manifest,
};
use serde::Serialize;
use skill_install::{
    install_selected_local_package_at_digest, installable_content_fingerprint,
    preview_selected_local_install_source, seal_install_preview, PreparedGitInstall,
};
use skill_install_source::{
    detect_install_source_rules, install_target_name, is_git_install_source,
};
use skill_inventory::{collect_known_skill_paths, scan_all_assistants};
use skill_library::{
    add_deployment_to_preview, copy_origin_to_deployment, deploy_library_skill,
    is_library_skill_path, library_root, library_skill_id, register_deployment,
    register_library_skill, resolve_library_path, reuse_library_preview,
    scan_unassigned_library_skills,
};
use skill_orchestration::{
    apply_manifest_with_plan, apply_profile_with_plan, build_current_manifest,
    build_project_manifest, preview_manifest, preview_profile, rollback_profile,
    save_current_profile,
};
use skill_origin::{
    save_installed_git_meta as save_git_origin_meta,
    save_installed_local_meta as save_local_origin_meta, sync_info_json,
};
use skill_package::PackageDetection;
use skill_profile::read_skill_profiles;
use skill_reconcile::ReconcileTransaction;
use skill_structure::validate_skill_structure;
use skill_structure::{read_skill_preview, search_skill_body, SkillBodyMatch, SkillStructureInfo};
use skillmate_manifest::{read_skillmate_manifest, write_skillmate_manifest};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
pub struct AppState {
    db: Option<Mutex<Connection>>,
    trash: Mutex<skill_trash::SkillTrash>,
}

pub(crate) fn lock_app_db<'a>(state: &'a AppState) -> Result<MutexGuard<'a, Connection>, String> {
    state
        .db
        .as_ref()
        .ok_or_else(|| {
            database_initialization_error()
                .unwrap_or("数据库不可用，请重启应用后重试")
                .to_string()
        })?
        .lock()
        .map_err(|_| "数据库连接已中毒，请重启应用后重试".to_string())
}

pub fn export_library(path: String) -> Result<String, String> {
    run_exclusive_operation(|db| {
        let export = build_library_export(
            get_all_tags_from_db(db)?,
            get_scenarios_from_db(db)?,
            scan_all_assistants(db)?,
            scan_unassigned_library_skills(db)?,
        );
        write_library_export(path, &export)
    })
}

pub fn preview_import_library(
    state: &AppState,
    path: String,
    mode: Option<String>,
) -> Result<ImportPreview, String> {
    let export = read_library_export(path)?;
    let db = lock_app_db(state)?;
    let replace_existing = matches!(mode.as_deref(), Some("replace"));
    preview_imported_library(&db, &export, replace_existing)
}

pub fn import_library(
    path: String,
    mode: Option<String>,
    plan_token: Option<String>,
) -> Result<String, String> {
    let export = read_library_export(path)?;
    let replace_existing = matches!(mode.as_deref(), Some("replace"));
    run_exclusive_operation(move |db| {
        let current_preview = preview_imported_library(db, &export, replace_existing)?;
        verify_operation_plan(&current_preview.plan_token, plan_token.as_deref())?;
        let (tag_count, scenario_count) = merge_imported_library(db, export, replace_existing)?;
        Ok(format!(
            "{}导入 {} 个标签，{} 个场景",
            if replace_existing {
                "已替换并"
            } else {
                "已"
            },
            tag_count,
            scenario_count
        ))
    })
}

pub fn export_scenario_manifest(path: String) -> Result<String, String> {
    run_exclusive_operation(move |db| {
        let manifest = build_scenario_manifest(get_scenarios_from_db(db)?);
        write_scenario_manifest(path, &manifest)
    })
}

pub fn preview_import_scenario_manifest(
    state: &AppState,
    path: String,
    mode: Option<String>,
) -> Result<ScenarioManifestPreview, String> {
    let manifest = read_scenario_manifest(path)?;
    let db = lock_app_db(state)?;
    let replace_existing = matches!(mode.as_deref(), Some("replace"));
    preview_scenario_manifest(
        &db,
        &manifest,
        replace_existing,
        &collect_known_skill_paths(&db)?,
    )
}

pub fn import_scenario_manifest(
    path: String,
    mode: Option<String>,
    plan_token: Option<String>,
) -> Result<String, String> {
    let manifest = read_scenario_manifest(path)?;
    let replace_existing = matches!(mode.as_deref(), Some("replace"));
    run_exclusive_operation(move |db| {
        let current_preview = preview_scenario_manifest(
            db,
            &manifest,
            replace_existing,
            &collect_known_skill_paths(db)?,
        )?;
        verify_operation_plan(&current_preview.plan_token, plan_token.as_deref())?;
        let scenario_count = merge_scenario_manifest(db, manifest, replace_existing)?;
        Ok(format!(
            "{}导入 {} 个场景",
            if replace_existing {
                "已替换并"
            } else {
                "已"
            },
            scenario_count
        ))
    })
}

pub fn export_skillmate_manifest(path: String) -> Result<String, String> {
    run_exclusive_operation(|db| {
        let manifest = build_current_manifest(db)?;
        write_skillmate_manifest(expand_path(path.trim()), &manifest)
    })
}

pub fn export_project_skillmate_manifest(project_path: String) -> Result<String, String> {
    run_exclusive_operation(|db| {
        let project = expand_path(project_path.trim());
        if !project.is_dir() {
            return Err("项目路径不存在或不是目录".to_string());
        }
        let manifest = build_project_manifest(db, &project)?;
        if manifest.skills.is_empty() {
            return Err("该项目没有 SkillMate 受管的 Skill".to_string());
        }
        let target = project.join("skillmate.toml");
        write_skillmate_manifest(&target, &manifest)?;
        Ok(target.to_string_lossy().to_string())
    })
}

pub fn preview_apply_skillmate_manifest(path: String) -> Result<SkillMateManifestPreview, String> {
    let manifest = read_skillmate_manifest(expand_path(path.trim()))?;
    run_exclusive_operation(|db| preview_manifest(db, &manifest))
}

pub fn apply_skillmate_manifest(
    path: String,
    plan_token: Option<String>,
) -> Result<String, String> {
    let manifest = read_skillmate_manifest(expand_path(path.trim()))?;
    run_exclusive_operation(|db| {
        Ok(apply_manifest_with_plan(db, &manifest, plan_token.as_deref())?.message("manifest"))
    })
}

pub fn get_skill_profiles() -> Result<SkillSetProfileStore, String> {
    read_skill_profiles()
}

pub fn save_current_skill_profile(
    name: String,
    description: String,
) -> Result<SkillSetProfileStore, String> {
    run_exclusive_operation(|db| save_current_profile(db, &name, &description))
}

pub fn preview_apply_skill_profile(profile_id: String) -> Result<SkillSetProfilePreview, String> {
    run_exclusive_operation(|db| preview_profile(db, &profile_id))
}

pub fn apply_skill_profile(
    profile_id: String,
    plan_token: Option<String>,
) -> Result<String, String> {
    run_exclusive_operation(|db| apply_profile_with_plan(db, &profile_id, plan_token.as_deref()))
}

pub fn rollback_skill_profile() -> Result<String, String> {
    run_exclusive_operation(rollback_profile)
}

pub fn get_all_assistants() -> Result<Vec<AIAssistant>, String> {
    run_exclusive_operation(scan_all_assistants)
}

pub fn get_library_skills() -> Result<Vec<Skill>, String> {
    run_exclusive_operation(scan_unassigned_library_skills)
}

pub fn get_library_settings() -> Result<LibrarySettings, String> {
    library_config::get_library_settings()
}

pub fn set_library_root(path: String) -> Result<LibrarySettings, String> {
    run_exclusive_operation(|db| library_config::set_library_root(db, &path))
}

pub fn inspect_project(project_path: String) -> Result<ProjectInspection, String> {
    let project = expand_path(project_path.trim());
    run_exclusive_operation(|db| inspect_project_skills(db, &project))
}

pub fn preview_adopt_skill(
    path: String,
    assistant_name: String,
    project_path: Option<String>,
) -> Result<InstallPreview, String> {
    run_exclusive_operation(|db| {
        Ok(skill_adoption::preview_adopt_skill(
            db,
            &path,
            &assistant_name,
            project_path.as_deref(),
        ))
    })
}

pub fn adopt_skill(
    path: String,
    assistant_name: String,
    project_path: Option<String>,
    plan_token: Option<String>,
) -> Result<InstallResult, String> {
    run_exclusive_operation(|db| {
        Ok(skill_adoption::adopt_skill(
            db,
            path,
            assistant_name,
            project_path,
            plan_token,
        ))
    })
}

pub fn preview_materialize_skill(
    path: String,
    assistant_name: String,
    project_path: String,
) -> Result<InstallPreview, String> {
    run_exclusive_operation(|db| {
        skill_materialization::preview_materialize_skill(db, &path, &assistant_name, &project_path)
    })
}

pub fn materialize_skill(
    path: String,
    assistant_name: String,
    project_path: String,
    plan_token: Option<String>,
) -> Result<InstallResult, String> {
    run_exclusive_operation(|db| {
        Ok(skill_materialization::materialize_skill(
            db,
            &path,
            &assistant_name,
            &project_path,
            plan_token.as_deref(),
        ))
    })
}

pub fn get_git_backup(state: &AppState) -> Result<GitBackup, String> {
    let db = lock_app_db(state)?;
    git_backup::load(&db)
}

pub fn setup_git_backup(
    repo_path: String,
    remote_url: String,
    branch: String,
) -> Result<String, String> {
    run_exclusive_operation(move |db| {
        git_backup::configure(db, &repo_path, &remote_url, &branch)?;
        Ok("已配置".to_string())
    })
}

pub fn get_install_policy(state: &AppState) -> Result<InstallPolicyConfig, String> {
    let db = lock_app_db(state)?;
    load_install_policy(&db)
}

pub fn set_install_policy(config: InstallPolicyConfig) -> Result<InstallPolicyConfig, String> {
    run_exclusive_operation(move |db| save_install_policy(db, config))
}

pub fn sync_to_git(message: String) -> Result<String, String> {
    run_exclusive_operation(|db| git_backup::sync(db, &message))
}

pub(crate) fn install_result(
    success: bool,
    message: impl Into<String>,
    output: impl Into<String>,
    structure: Option<SkillStructureInfo>,
) -> InstallResult {
    let structure = structure.unwrap_or_default();
    InstallResult {
        success,
        message: message.into(),
        output: output.into(),
        structure_status: structure.structure_status,
        structure_features: structure.structure_features,
        structure_warnings: structure.structure_warnings,
        manifest_title: structure.manifest_title,
        manifest_description: structure.manifest_description,
    }
}

pub fn review_suspicious_finding(
    kind: String,
    file: String,
    line: usize,
    excerpt: String,
    fingerprint: String,
) -> Result<(), String> {
    run_exclusive_operation(|db| {
        crate::finding_review::mark_finding_reviewed(
            db,
            &crate::skill_structure::SuspiciousFinding {
                kind,
                file,
                line,
                excerpt,
                fingerprint,
                reviewed: true,
            },
        )
    })
}

pub fn preview_install_skill(options: InstallPreviewOptions) -> Result<InstallPreview, String> {
    let InstallPreviewOptions {
        package,
        source,
        assistant_name,
        install_mode,
        project_path,
        selected_skill_paths,
        preferred_skill_id,
    } = options;
    // git 源的克隆与内容检测不访问数据库，先在跨进程操作锁外完成；
    // 慢网络下的预览不再长期持有操作锁阻塞其他窗口与 CLI。
    // 市场来源只解析一次：解析结果同时决定预取并传入构建器复用，
    // 避免 marketplace.json 在两次解析之间变化导致预取克隆与预览包不一致。
    let resolved_marketplace = if source == "claude_marketplace" {
        Some(claude_marketplace::resolve_plugin_source(&package))
    } else {
        None
    };
    let prepare_source = match &resolved_marketplace {
        Some(Ok((_, resolved))) => resolved.clone(),
        Some(Err(_)) | None => source.clone(),
    };
    let task_prepared_git = if is_git_install_source(&prepare_source) {
        let prepare_package = match &resolved_marketplace {
            Some(Ok((resolved_package, _))) => resolved_package.clone(),
            _ => package.clone(),
        };

        Some(PreparedGitInstall::prepare_selected(
            &prepare_package,
            selected_skill_paths.as_deref(),
            preferred_skill_id.as_deref(),
        ))
    } else {
        None
    };
    let mode = install_mode.as_deref().unwrap_or("copy");
    run_exclusive_operation(|db| {
        let policy = load_install_policy(db);
        Ok(build_install_request_preview_with_prepared(
            db,
            InstallPreviewRequest {
                package: &package,
                source: &source,
                assistant_name: &assistant_name,
                mode,
                project_path: project_path.as_deref(),
                selected_skill_paths: selected_skill_paths.as_deref(),
                preferred_skill_id: preferred_skill_id.as_deref(),
            },
            policy.as_ref().map_err(Clone::clone),
            task_prepared_git,
            resolved_marketplace,
        ))
    })
}

struct InstallPreviewRequest<'a> {
    package: &'a str,
    source: &'a str,
    assistant_name: &'a str,
    mode: &'a str,
    project_path: Option<&'a str>,
    selected_skill_paths: Option<&'a [String]>,
    preferred_skill_id: Option<&'a str>,
}

fn build_install_request_preview(
    db: &Connection,
    request: InstallPreviewRequest<'_>,
    policy: Result<&InstallPolicyConfig, String>,
) -> InstallPreview {
    build_install_request_preview_with_prepared(db, request, policy, None, None)
}

/// `prepared_git` 允许调用方在操作锁外提前完成 git 克隆与检测，
/// `resolved_marketplace` 允许调用方复用锁外的市场来源解析；
/// 传 `None` 时在锁内自行准备（CLI 与测试沿用原路径）。
#[allow(clippy::too_many_arguments)]
fn build_install_request_preview_with_prepared(
    db: &Connection,
    request: InstallPreviewRequest<'_>,
    policy: Result<&InstallPolicyConfig, String>,
    prepared_git: Option<Result<PreparedGitInstall, String>>,
    resolved_marketplace: Option<Result<(String, String), String>>,
) -> InstallPreview {
    let InstallPreviewRequest {
        package,
        source,
        assistant_name,
        mode,
        project_path,
        selected_skill_paths,
        preferred_skill_id,
    } = request;
    let resolved_package;
    let resolved_source;
    let (package, source) = if source == "claude_marketplace" {
        match resolved_marketplace
            .unwrap_or_else(|| claude_marketplace::resolve_plugin_source(package))
        {
            Ok((package_value, source_value)) => {
                resolved_package = package_value;
                resolved_source = source_value;
                (resolved_package.as_str(), resolved_source.as_str())
            }
            Err(error) => {
                return finalize_install_request_preview(
                    mark_reviewed_findings(
                        db,
                        install_preview_error(error, source.to_string(), String::new()),
                    ),
                    package,
                    source,
                    assistant_name,
                    mode,
                    project_path,
                    policy,
                );
            }
        }
    } else {
        (package, source)
    };
    let deployment_root = if mode == "library" {
        None
    } else {
        match install_target_root(assistant_name, mode, project_path) {
            Ok(path) => Some(path),
            Err(err) => {
                return finalize_install_request_preview(
                    mark_reviewed_findings(
                        db,
                        install_preview_error(err, source.to_string(), String::new()),
                    ),
                    package,
                    source,
                    assistant_name,
                    mode,
                    project_path,
                    policy,
                );
            }
        }
    };
    let library_root = match library_root() {
        Ok(path) => path,
        Err(error) => {
            return finalize_install_request_preview(
                mark_reviewed_findings(
                    db,
                    install_preview_error(error, source.to_string(), String::new()),
                ),
                package,
                source,
                assistant_name,
                mode,
                project_path,
                policy,
            );
        }
    };
    let preview = if is_git_install_source(source) {
        let skill_name = install_target_name(package, source).unwrap_or_default();
        let prepared = match prepared_git {
            Some(result) => result,
            None => PreparedGitInstall::prepare_selected(
                package,
                selected_skill_paths,
                preferred_skill_id,
            ),
        };
        match prepared {
            Ok(prepared) => prepared.preview(&library_root, &skill_name),
            Err(error) => {
                let mut preview = install_preview_error(
                    error,
                    "git".to_string(),
                    library_root.join(&skill_name).to_string_lossy().to_string(),
                );
                preview.target_name = skill_name;
                preview
            }
        }
    } else {
        let preview =
            preview_selected_local_install_source(package, &library_root, selected_skill_paths);
        if source == "local" && is_library_skill_path(&expand_path(package.trim())) {
            reuse_library_preview(db, preview)
        } else {
            preview
        }
    };
    let preview = if let Some(deployment_root) = deployment_root.as_deref() {
        let scope = if mode == "symlink" {
            "project"
        } else {
            "global"
        };
        add_deployment_to_preview(db, preview, deployment_root, assistant_name, scope, false)
    } else {
        library_only_preview(preview)
    };
    finalize_install_request_preview(
        mark_reviewed_findings(db, preview),
        package,
        source,
        assistant_name,
        mode,
        project_path,
        policy,
    )
}

fn library_only_preview(mut preview: InstallPreview) -> InstallPreview {
    if preview.can_apply {
        preview.message = format!(
            "将 {} 个 Skill 添加到 SkillMate 库",
            preview.package_detection.detected_skills.len()
        );
    }
    preview
}

/// 「已审阅」是展示态：逐条标记 findings，全部审阅后摘除提醒代码，
/// 减少重复打扰。findings 本身不进计划令牌（见 seal_install_preview）。
fn mark_reviewed_findings(db: &Connection, mut preview: InstallPreview) -> InstallPreview {
    for skill in &mut preview.package_detection.detected_skills {
        let _ = crate::finding_review::apply_review_state(db, &mut skill.suspicious_instructions);
    }
    if crate::finding_review::apply_review_state(db, &mut preview.suspicious_instructions)
        .map(|pending| !pending)
        .unwrap_or(false)
    {
        preview
            .structure_warnings
            .retain(|code| code != "suspicious_instructions");
    }
    preview
}

fn finalize_install_request_preview(
    mut preview: InstallPreview,
    package: &str,
    source: &str,
    assistant_name: &str,
    mode: &str,
    project_path: Option<&str>,
    policy: Result<&InstallPolicyConfig, String>,
) -> InstallPreview {
    apply_policy_to_preview(&mut preview, package, source, policy);
    seal_install_preview(preview, package, assistant_name, mode, project_path)
}

pub(crate) fn apply_policy_to_preview(
    preview: &mut InstallPreview,
    package: &str,
    source: &str,
    policy: Result<&InstallPolicyConfig, String>,
) {
    let mut warnings = preview.structure_warnings.clone();
    warnings.extend(preview.package_detection.warnings.iter().cloned());
    for skill in &preview.package_detection.detected_skills {
        warnings.extend(skill.warnings.iter().cloned());
    }
    warnings.sort();
    warnings.dedup();
    let decision = match policy {
        Ok(policy) => evaluate_install_policy(
            policy,
            InstallPolicyInput {
                source_kind: source,
                source: package.trim(),
                structure_status: &preview.structure_status,
                warnings: &warnings,
            },
        ),
        Err(error) => policy_failure_decision(format!("无法读取安装策略: {error}")),
    };
    if !decision.allowed {
        preview.can_install = false;
        preview.can_apply = false;
        preview.message = decision.message.clone();
        if !preview
            .conflicts
            .iter()
            .any(|conflict| conflict.reason == "install_policy_blocked")
        {
            preview.conflicts.push(skill_install::PreviewConflict {
                target: preview.target_path.clone(),
                reason: "install_policy_blocked".to_string(),
            });
        }
    }
    preview.install_policy = decision;
}

#[derive(Clone)]
pub struct InstallPreviewOptions {
    pub package: String,
    pub source: String,
    pub assistant_name: String,
    pub install_mode: Option<String>,
    pub project_path: Option<String>,
    pub selected_skill_paths: Option<Vec<String>>,
    pub preferred_skill_id: Option<String>,
}

impl InstallPreviewOptions {
    pub fn failed_preview(&self, error: String) -> InstallPreview {
        finalize_install_request_preview(
            install_preview_error(
                format!("无法生成安装预览: {error}"),
                self.source.clone(),
                String::new(),
            ),
            &self.package,
            &self.source,
            &self.assistant_name,
            self.install_mode.as_deref().unwrap_or("copy"),
            self.project_path.as_deref(),
            Err(format!("安装预览后台任务失败: {error}")),
        )
    }
}

pub struct InstallSkillRequest {
    pub package: String,
    pub source: String,
    pub assistant_name: String,
    pub install_mode: Option<String>,
    pub project_path: Option<String>,
    pub selected_skill_paths: Option<Vec<String>>,
    pub preferred_skill_id: Option<String>,
    pub plan_token: Option<String>,
}

pub fn install_skill(request: InstallSkillRequest) -> InstallResult {
    match run_exclusive_operation(move |db| Ok(install_skill_exclusive(db, request))) {
        Ok(result) => result,
        Err(error) => install_result(false, error, "", None),
    }
}

fn install_skill_exclusive(db: &Connection, request: InstallSkillRequest) -> InstallResult {
    let InstallSkillRequest {
        mut package,
        mut source,
        assistant_name,
        install_mode,
        project_path,
        selected_skill_paths,
        preferred_skill_id,
        plan_token,
    } = request;
    if source == "claude_marketplace" {
        match claude_marketplace::resolve_plugin_source(&package) {
            Ok((resolved_package, resolved_source)) => {
                package = resolved_package;
                source = resolved_source;
            }
            Err(error) => return install_result(false, error, "", None),
        }
    }
    let mode = install_mode.unwrap_or_else(|| "copy".to_string());
    let library_only = mode == "library";
    let reuse_existing_library =
        source == "local" && is_library_skill_path(&expand_path(package.trim()));
    let policy = load_install_policy(db);
    let deployment_root = if library_only {
        None
    } else {
        match install_target_root(&assistant_name, &mode, project_path.as_deref()) {
            Ok(path) => Some(path),
            Err(err) => return install_result(false, err, "", None),
        }
    };
    let library_root = match library_root() {
        Ok(path) => path,
        Err(error) => return install_result(false, error, "", None),
    };
    let skill_name = match install_target_name(&package, &source) {
        Ok(name) => name,
        Err(err) => return install_result(false, err, "", None),
    };
    let (prepared_git, current_preview) = if is_git_install_source(&source) {
        match PreparedGitInstall::prepare_selected(
            &package,
            selected_skill_paths.as_deref(),
            preferred_skill_id.as_deref(),
        ) {
            Ok(prepared) => {
                let preview = if let Some(deployment_root) = deployment_root.as_deref() {
                    add_deployment_to_preview(
                        db,
                        prepared.preview(&library_root, &skill_name),
                        deployment_root,
                        &assistant_name,
                        if mode == "symlink" {
                            "project"
                        } else {
                            "global"
                        },
                        false,
                    )
                } else {
                    library_only_preview(prepared.preview(&library_root, &skill_name))
                };
                (
                    Some(prepared),
                    finalize_install_request_preview(
                        mark_reviewed_findings(db, preview),
                        &package,
                        &source,
                        &assistant_name,
                        &mode,
                        project_path.as_deref(),
                        policy.as_ref().map_err(Clone::clone),
                    ),
                )
            }
            Err(error) => {
                let mut preview = install_preview_error(
                    error,
                    "git".to_string(),
                    library_root.join(&skill_name).to_string_lossy().to_string(),
                );
                preview.target_name = skill_name.clone();
                (
                    None,
                    finalize_install_request_preview(
                        mark_reviewed_findings(db, preview),
                        &package,
                        &source,
                        &assistant_name,
                        &mode,
                        project_path.as_deref(),
                        policy.as_ref().map_err(Clone::clone),
                    ),
                )
            }
        }
    } else {
        (
            None,
            build_install_request_preview(
                db,
                InstallPreviewRequest {
                    package: &package,
                    source: &source,
                    assistant_name: &assistant_name,
                    mode: &mode,
                    project_path: project_path.as_deref(),
                    selected_skill_paths: selected_skill_paths.as_deref(),
                    preferred_skill_id: preferred_skill_id.as_deref(),
                },
                policy.as_ref().map_err(Clone::clone),
            ),
        )
    };
    if let Err(error) = verify_operation_plan(&current_preview.plan_token, plan_token.as_deref()) {
        return install_result(false, error, "", None);
    }
    if !current_preview.can_apply {
        return install_result(false, current_preview.message, "", None);
    }
    for root in std::iter::once(&library_root).chain(deployment_root.iter()) {
        if let Err(err) = fs::create_dir_all(root) {
            return install_result(false, format!("无法创建目标目录: {}", err), "", None);
        }
    }

    let scope = if library_only {
        "library"
    } else if mode == "symlink" {
        "project"
    } else {
        "global"
    };
    let planned_targets = current_preview
        .target_actions
        .iter()
        .filter(|action| matches!(action.action.as_str(), "copy" | "keep" | "symlink"))
        .map(|action| PathBuf::from(&action.target))
        .collect::<Vec<_>>();
    if planned_targets.is_empty() {
        return install_result(false, "安装计划没有可执行目标", "", None);
    }
    let mut transaction = match ReconcileTransaction::prepare_managed(db, &[], &planned_targets) {
        Ok(transaction) => transaction,
        Err(error) => return install_result(false, "无法建立安装事务", error, None),
    };

    let operation = match source.as_str() {
        source_kind if is_git_install_source(source_kind) => prepared_git
            .ok_or_else(|| "Git 安装来源尚未准备完成".to_string())
            .and_then(|prepared| {
                prepared.apply(
                    &library_root,
                    &skill_name,
                    "SkillMate",
                    Some(&current_preview.resolved_ref),
                    |target_path, spec, outcome| {
                        save_git_origin_meta(db, target_path, spec, outcome)
                    },
                )
            })
            .map(|outcome| outcome.structure),
        "local" if reuse_existing_library => {
            let source_path = expand_path(package.trim());
            installable_content_fingerprint(&source_path).and_then(|digest| {
                if digest != current_preview.source_digest {
                    return Err("SkillMate 库内容在预览后发生变化，请重新检查结构".to_string());
                }
                let structure = skill_structure::analyze_skill_structure(&source_path);
                if structure.structure_status == "complete" {
                    Ok(structure)
                } else {
                    Err("SkillMate 库中的 Skill 结构不再有效".to_string())
                }
            })
        }
        "local" => {
            let source_path = expand_path(package.trim());
            install_selected_local_package_at_digest(
                &source_path,
                &library_root,
                &skill_name,
                "SkillMate",
                Some(&current_preview.source_digest),
                selected_skill_paths.as_deref(),
            )
        }
        _ => Err("当前版本仅支持 Git 仓库和本地目录安装".to_string()),
    };

    let structure = match operation {
        Ok(result) => result,
        Err(error) => return rollback_install_result(&mut transaction, "安装失败", error),
    };
    let library_paths = current_preview
        .target_actions
        .iter()
        .filter(|action| {
            matches!(action.action.as_str(), "copy" | "keep")
                && Path::new(&action.target).parent() == Some(library_root.as_path())
        })
        .map(|action| PathBuf::from(&action.target))
        .collect::<Vec<_>>();
    let deployment_paths = current_preview
        .target_actions
        .iter()
        .filter(|action| {
            action.action == "symlink"
                || (action.action == "keep"
                    && deployment_root.as_deref() == Path::new(&action.target).parent())
        })
        .map(|action| PathBuf::from(&action.target))
        .collect::<Vec<_>>();
    if (!library_only && library_paths.len() != deployment_paths.len())
        || (library_only && !deployment_paths.is_empty())
    {
        return rollback_install_result(
            &mut transaction,
            "安装失败",
            "SkillMate 库与启用计划不一致".to_string(),
        );
    }
    let registration = finalize_library_install_registration(
        db,
        &package,
        &source,
        &assistant_name,
        scope,
        project_path.as_deref(),
        &library_root,
        deployment_root.as_deref(),
        &library_paths,
        &deployment_paths,
        current_preview.resolved_ref.as_str(),
        reuse_existing_library,
    );
    if let Err(error) = registration {
        return rollback_install_result(&mut transaction, "记录受管状态失败", error);
    }
    let message = if library_only {
        "已添加到 SkillMate 库".to_string()
    } else if reuse_existing_library {
        format!(
            "已在 {} 中启用",
            if scope == "project" {
                "当前项目"
            } else {
                &assistant_name
            }
        )
    } else {
        format!(
            "已添加到 SkillMate，并在 {} 中启用",
            if scope == "project" {
                "当前项目"
            } else {
                &assistant_name
            }
        )
    };
    match transaction.commit() {
        Ok(None) => install_result(true, message, "", Some(structure)),
        Ok(Some(warning)) => install_result(true, message, warning, Some(structure)),
        Err(error) => install_result(false, "提交安装事务失败", error, None),
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn finalize_library_install_registration(
    db: &Connection,
    package: &str,
    source: &str,
    assistant_name: &str,
    scope: &str,
    project_path: Option<&str>,
    library_root: &Path,
    deployment_root: Option<&Path>,
    library_paths: &[PathBuf],
    deployment_paths: &[PathBuf],
    resolved_ref: &str,
    reuse_existing_library: bool,
) -> Result<(), String> {
    let mut skill_ids = Vec::with_capacity(library_paths.len());
    for library_path in library_paths {
        if !reuse_existing_library {
            record_managed_path(db, library_root, library_path, "library", None)?;
        }
        let skill_id = if reuse_existing_library {
            library_skill_id(db, library_path)?
        } else {
            let skill_id = register_library_skill(
                db,
                library_path,
                package,
                source,
                (!resolved_ref.trim().is_empty()).then_some(resolved_ref),
            )?;
            if source == "local"
                && skill_origin::load_origin_meta(db, &library_path.to_string_lossy())?.is_none()
            {
                let source = find_managed_installation(db, library_path)?
                    .map(|installation| installation.skill.source)
                    .unwrap_or_else(|| package.trim().to_string());
                let source_path = expand_path(&source);
                let source_path = if source_path.is_absolute() {
                    source_path
                } else {
                    std::env::current_dir()
                        .map_err(|error| format!("无法记录本地来源: {error}"))?
                        .join(source_path)
                };
                save_local_origin_meta(db, library_path, &source_path)?;
            }
            skill_id
        };
        skill_ids.push(skill_id);
    }
    if deployment_paths.is_empty() {
        return Ok(());
    }
    let deployment_root = deployment_root.ok_or_else(|| "启用计划缺少目标目录".to_string())?;
    for ((library_path, skill_id), deployment_path) in
        library_paths.iter().zip(skill_ids).zip(deployment_paths)
    {
        if skill_library::connected_managed_deployment(
            db,
            library_path,
            deployment_path,
            assistant_name,
            scope,
        )? {
            continue;
        }
        let deploy_mode = deploy_library_skill(library_path, deployment_path)?;
        managed_state::mark_managed_skill(
            deployment_root,
            assistant_name,
            deployment_path,
            &format!("symlink:{}", library_path.to_string_lossy()),
        )?;
        record_managed_path(db, deployment_root, deployment_path, scope, project_path)?;
        register_deployment(
            db,
            &skill_id,
            library_path,
            deployment_path,
            assistant_name,
            scope,
            project_path,
            &deploy_mode,
        )?;
        copy_origin_to_deployment(db, library_path, deployment_path)?;
        if !refresh_managed_installation(db, deployment_path, None)? {
            return Err(format!(
                "未能刷新启用记录: {}",
                deployment_path.to_string_lossy()
            ));
        }
    }
    Ok(())
}

pub(crate) fn rollback_install_result(
    transaction: &mut ReconcileTransaction<'_>,
    message: &str,
    error: String,
) -> InstallResult {
    match rollback_install_attempt(transaction) {
        Ok(()) => install_result(false, message, format!("{}；已回滚安装变更", error), None),
        Err(rollback_error) => install_result(
            false,
            format!("{}，且回滚不完整", message),
            format!("{}；回滚失败: {}", error, rollback_error),
            None,
        ),
    }
}

fn rollback_install_attempt(transaction: &mut ReconcileTransaction<'_>) -> Result<(), String> {
    transaction.rollback()
}

fn install_target_root(
    assistant_name: &str,
    install_mode: &str,
    project_path: Option<&str>,
) -> Result<PathBuf, String> {
    if install_mode == "symlink" {
        let raw_project = project_path
            .map(str::trim)
            .filter(|path| !path.is_empty())
            .ok_or_else(|| "项目软连接安装需要填写项目路径".to_string())?;
        let project = expand_path(raw_project);
        return project_skill_root_by_name(assistant_name, &project);
    }
    assistant_root_by_name(assistant_name)
}

fn install_preview_error(
    message: impl Into<String>,
    source_kind: String,
    target_path: String,
) -> InstallPreview {
    InstallPreview {
        can_install: false,
        can_apply: false,
        message: message.into(),
        target_name: String::new(),
        target_path,
        source_kind,
        package_detection: PackageDetection {
            package_kind: "unknown".to_string(),
            detected_skills: vec![],
            warnings: vec!["unrecognized_input".to_string()],
            needs_model: false,
        },
        target_actions: vec![],
        conflicts: vec![],
        structure_status: "nonstandard".to_string(),
        structure_features: vec![],
        structure_warnings: vec!["unrecognized_input".to_string()],
        manifest_title: None,
        manifest_description: None,
        install_policy: install_policy::InstallPolicyDecision::default(),
        plan_token: String::new(),
        source_digest: String::new(),
        resolved_ref: String::new(),
        available_skills: vec![],
        selection_required: false,
        suspicious_instructions: vec![],
    }
}

pub fn delete_skill(path: String) -> Result<String, String> {
    run_exclusive_operation(|db| {
        let p = PathBuf::from(&path);
        if !p.exists() {
            return Err("路径不存在".to_string());
        }
        let registry_managed = find_managed_installation(db, &p)?;
        if !app_core::is_managed_skill_path(&p, &managed_skill_roots())
            && registry_managed.is_none()
        {
            return Err("不允许删除".to_string());
        }
        if !is_explicitly_managed(db, &p)? {
            return Err("只允许删除 SkillMate 管理的 Skill".to_string());
        }
        verify_managed_content_unchanged(db, &p)?;
        let mut transaction =
            ReconcileTransaction::prepare_managed(db, std::slice::from_ref(&p), &[])?;
        if let Err(error) = cleanup_skill_metadata(db, &p) {
            return match transaction.rollback() {
                Ok(()) => Err(error),
                Err(rollback_error) => Err(format!(
                    "{}；恢复 Skill 文件失败: {}",
                    error, rollback_error
                )),
            };
        }
        match transaction.commit() {
            Ok(None) => Ok("已删除".to_string()),
            Ok(Some(warning)) => Ok(format!("已删除；{}", warning)),
            Err(error) => Err(error),
        }
    })
}

pub fn list_trashed_skills(state: &AppState) -> Result<Vec<TrashReceipt>, String> {
    let mut trash = state
        .trash
        .lock()
        .map_err(|_| "撤销暂存区已锁定，请重启应用后重试".to_string())?;
    Ok(trash.list())
}

pub fn trash_skill(state: &AppState, path: String) -> Result<TrashReceipt, String> {
    let mut trash = state
        .trash
        .lock()
        .map_err(|_| "撤销暂存区已锁定，请重启应用后重试".to_string())?;
    run_exclusive_operation(|db| trash.trash(db, &expand_path(path.trim())))
}

pub fn restore_trashed_skill(state: &AppState, token: String) -> Result<String, String> {
    let mut trash = state
        .trash
        .lock()
        .map_err(|_| "撤销暂存区已锁定，请重启应用后重试".to_string())?;
    run_exclusive_operation(|db| trash.restore(db, token.trim()))
}

pub fn purge_trashed_skill(state: &AppState, token: String) -> Result<bool, String> {
    state
        .trash
        .lock()
        .map_err(|_| "撤销暂存区已锁定，请重启应用后重试".to_string())?
        .purge(token.trim())
}

pub fn search_market(source: String, query: String) -> Result<MarketSearchResponse, String> {
    market::search_market(source.trim(), query.trim())
}

pub fn preview_sync_skill_copies(
    source_path: String,
    target_paths: Vec<String>,
) -> Result<DriftSyncPreview, String> {
    run_exclusive_operation(|db| {
        skill_drift::preview_sync_skill_copies(
            db,
            &expand_path(source_path.trim()),
            &target_paths
                .iter()
                .map(|path| expand_path(path.trim()))
                .collect::<Vec<_>>(),
        )
    })
}

pub fn sync_skill_copies(
    source_path: String,
    target_paths: Vec<String>,
    plan_token: Option<String>,
) -> Result<String, String> {
    run_exclusive_operation(|db| {
        skill_drift::apply_sync_skill_copies(
            db,
            &expand_path(source_path.trim()),
            &target_paths
                .iter()
                .map(|path| expand_path(path.trim()))
                .collect::<Vec<_>>(),
            plan_token.as_deref(),
        )
    })
}

pub fn unlink_symlink_skill(path: String) -> Result<String, String> {
    run_exclusive_operation(|db| {
        let p = PathBuf::from(&path);
        if !p.exists() && fs::symlink_metadata(&p).is_err() {
            return Err("路径不存在".to_string());
        }
        let metadata = fs::symlink_metadata(&p).map_err(|e| e.to_string())?;
        if !crate::app_core::metadata_is_directory_link(&metadata) {
            return Err("当前启用位置不是可解除的连接".to_string());
        }
        let registry_managed = find_managed_installation(db, &p)?
            .filter(|installation| installation.skill.install_mode.as_deref() == Some("symlink"));
        if !app_core::is_managed_link_entry_path(&p, &managed_skill_roots())
            && registry_managed.is_none()
        {
            return Err("不允许解除非受管路径".to_string());
        }
        if !is_explicitly_managed(db, &p)? {
            return Err("只允许停用 SkillMate 创建的启用位置".to_string());
        }
        verify_managed_content_unchanged(db, &p)?;
        let mut transaction =
            ReconcileTransaction::prepare_managed(db, std::slice::from_ref(&p), &[])?;
        if let Err(error) = cleanup_skill_metadata(db, &p) {
            return match transaction.rollback() {
                Ok(()) => Err(error),
                Err(rollback_error) => {
                    Err(format!("{}；恢复软连接失败: {}", error, rollback_error))
                }
            };
        }
        match transaction.commit() {
            Ok(None) => Ok("已停用".to_string()),
            Ok(Some(warning)) => Ok(format!("已停用；{}", warning)),
            Err(error) => Err(error),
        }
    })
}

pub fn get_skill_readme(state: &AppState, path: String) -> Result<String, String> {
    let target = expand_path(path.trim());
    let db = lock_app_db(state)?;
    if !is_known_skill_path(&db, &target)? {
        return Err("只允许预览已发现或受管的 Skill".to_string());
    }
    Ok(read_skill_preview(&target))
}

const MAX_BODY_SEARCH_PATHS: usize = 2000;

/// 库搜索的正文匹配：只对已发现或受管路径开放，实时读取入口文档，
/// 与 get_skill_readme 同一访问边界；扫描路径数有界，命中结果完整返回，
/// 被路径上限截断时显式置 truncated，避免把未扫描误判为未命中。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillBodySearchResult {
    pub matches: Vec<SkillBodyMatch>,
    pub truncated: bool,
}

pub fn search_skill_bodies(
    state: &AppState,
    paths: Vec<String>,
    query: String,
) -> Result<SkillBodySearchResult, String> {
    let db = lock_app_db(state)?;
    let truncated = paths.len() > MAX_BODY_SEARCH_PATHS;
    let mut matches = Vec::new();
    for path in paths.into_iter().take(MAX_BODY_SEARCH_PATHS) {
        let target = expand_path(path.trim());
        if !is_known_skill_path(&db, &target)? {
            continue;
        }
        if let Some(found) = search_skill_body(&target, &query) {
            matches.push(SkillBodyMatch {
                path: path.trim().to_string(),
                ..found
            });
        }
    }
    Ok(SkillBodySearchResult { matches, truncated })
}

pub fn inspect_skill_validation(
    state: &AppState,
    path: String,
) -> Result<SkillValidationReport, String> {
    let target = expand_path(path.trim());
    let db = lock_app_db(state)?;
    if !is_known_skill_path(&db, &target)? {
        return Err("只允许检查已发现或受管的 Skill".to_string());
    }
    Ok(validate_skill_structure(&target))
}

pub fn detect_install_source(input: String) -> InstallDetection {
    detect_install_source_rules(&input)
}

pub fn validate_skill_draft(
    state: &AppState,
    name: String,
    description: String,
) -> Result<SkillDraftValidation, String> {
    let db = lock_app_db(state)?;
    Ok(skill_template::validate_skill_draft(
        &db,
        &name,
        &description,
    ))
}

pub fn create_library_skill(
    name: String,
    description: String,
    locale: Option<String>,
) -> Result<String, String> {
    run_exclusive_operation(move |db| {
        let path = skill_template::create_library_skill(
            db,
            &name,
            &description,
            locale.as_deref().unwrap_or("zh-CN"),
        )?;
        Ok(path.to_string_lossy().to_string())
    })
}

pub fn preview_project_skill_targets(
    project_path: String,
) -> Result<Vec<ProjectSkillTargetPreview>, String> {
    let project = expand_path(project_path.trim());
    if project_path.trim().is_empty() {
        return Err("项目路径不能为空".to_string());
    }
    let mut previews = Vec::new();
    let mut any_exists = false;
    for assistant in app_core::assistant_definitions() {
        let target = project_skill_root_by_name(assistant.name, &project)?;
        let exists = target.exists();
        any_exists = any_exists || exists;
        previews.push(ProjectSkillTargetPreview {
            assistant: assistant.name.to_string(),
            target_path: target.to_string_lossy().to_string(),
            exists,
            recommended: false,
        });
    }
    if any_exists {
        for preview in &mut previews {
            preview.recommended = preview.exists;
        }
    } else if let Some(first) = previews.first_mut() {
        first.recommended = true;
    }
    Ok(previews)
}

pub fn check_update(path: String, force: Option<bool>) -> serde_json::Value {
    let target = expand_path(path.trim());
    match check_skill_update(&target, force.unwrap_or(false)) {
        Ok(info) => sync_info_json(&info),
        Err(err) => failed_sync_info(&format!("检查失败: {}", err)),
    }
}

pub fn check_updates(
    paths: Vec<String>,
    force: Option<bool>,
) -> Result<Vec<serde_json::Value>, String> {
    let paths = paths
        .into_iter()
        .map(|path| expand_path(path.trim()))
        .collect::<Vec<_>>();
    Ok(check_skill_updates(&paths, force.unwrap_or(false))?
        .into_iter()
        .map(|(path, result)| {
            let mut value = match result {
                Ok(info) => sync_info_json(&info),
                Err(error) => failed_sync_info(&format!("检查失败: {}", error)),
            };
            if let Some(object) = value.as_object_mut() {
                object.insert("path".to_string(), serde_json::Value::String(path));
            }
            value
        })
        .collect())
}

pub fn failed_sync_info(message: &str) -> serde_json::Value {
    serde_json::json!({
        "originKind": "unknown",
        "originLocator": "",
        "resolvedLocator": "",
        "trackingRef": "",
        "installedRef": "",
        "latestRef": "",
        "syncState": "failed",
        "message": message,
        "lagCount": 0,
        "lastProbeAt": now_ms(),
        "lastSyncAt": null,
        "managedByApp": false,
        "canCheck": false,
        "canSync": false,
        "hasUpdate": false,
        "behindCount": 0,
        "remoteUrl": ""
    })
}

pub fn preview_skill_update(path: String) -> Result<UpdatePreview, String> {
    run_exclusive_operation(|db| update_preview::preview_update(db, &expand_path(path.trim())))
}

pub fn update_from_upstream(path: String, plan_token: Option<String>) -> Result<String, String> {
    run_exclusive_operation(|db| {
        let p = expand_path(path.trim());
        let library_path = resolve_library_path(db, &p)?;
        if !is_known_skill_path(db, &p)? && !is_known_skill_path(db, &library_path)? {
            return Err("只允许更新已发现或受管的 Skill".to_string());
        }
        if !is_explicitly_managed(db, &library_path)? {
            return Err("只允许更新 SkillMate 管理的 Git 快照".to_string());
        }
        update_preview::apply_update(db, &p, plan_token.as_deref())
    })
}

pub fn list_skill_snapshots(path: String) -> Result<Vec<SkillSnapshot>, String> {
    run_exclusive_operation(|db| {
        let library_path = resolve_library_path(db, &expand_path(path.trim()))?;
        skill_snapshot::list_snapshots(db, &library_path)
    })
}

pub fn preview_skill_rollback(path: String) -> Result<UpdatePreview, String> {
    run_exclusive_operation(|db| {
        update_preview::preview_skill_rollback(db, &expand_path(path.trim()))
    })
}

pub fn apply_skill_rollback(path: String, plan_token: Option<String>) -> Result<String, String> {
    run_exclusive_operation(|db| {
        let p = expand_path(path.trim());
        let library_path = resolve_library_path(db, &p)?;
        if !is_known_skill_path(db, &p)? && !is_known_skill_path(db, &library_path)? {
            return Err("只允许回滚已发现或受管的 Skill".to_string());
        }
        update_preview::apply_skill_rollback(db, &p, plan_token.as_deref())
    })
}

pub fn failed_install(message: &str, error: String) -> InstallResult {
    install_result(false, message, error, None)
}

pub fn failed_adoption_preview(
    path: &str,
    assistant: &str,
    project: Option<&str>,
    error: String,
) -> InstallPreview {
    seal_install_preview(
        skill_adoption::preview_adopt_skill_fallback(path, error),
        path,
        assistant,
        "adopt",
        project,
    )
}

impl AppState {
    pub fn initialize() -> Self {
        let (db, trash) = initialize_database_state();
        Self {
            db: db.map(Mutex::new),
            trash: Mutex::new(trash),
        }
    }
}

pub fn openable_folder(state: &AppState, path: &str) -> Result<PathBuf, String> {
    let target = expand_path(path.trim());
    let is_openable = {
        let db = lock_app_db(state)?;
        is_openable_managed_folder(&db, &target)?
    };
    if !is_openable {
        return Err("只允许打开受管助手 Skills 目录".to_string());
    }
    Ok(target)
}

fn is_openable_managed_folder(db: &Connection, path: &Path) -> Result<bool, String> {
    if is_openable_managed_folder_with_roots(path, &managed_skill_roots()) {
        return Ok(true);
    }
    let managed_paths = list_managed_installations(db)?
        .into_iter()
        .map(|installation| installation.path)
        .collect::<Vec<_>>();
    Ok(is_openable_registered_folder(path, &managed_paths))
}

fn is_openable_managed_folder_with_roots(path: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|root| is_same_or_child_path(path, root))
}

fn is_same_or_child_path(path: &Path, root: &Path) -> bool {
    let Ok(canonical_path) = path.canonicalize() else {
        return false;
    };
    let Ok(canonical_root) = root.canonicalize() else {
        return false;
    };
    canonical_path == canonical_root || canonical_path.starts_with(canonical_root)
}

fn is_openable_registered_folder(path: &Path, managed_paths: &[PathBuf]) -> bool {
    managed_paths.iter().any(|managed_path| {
        let parent_matches = managed_path
            .parent()
            .map(|parent| is_same_path(path, parent))
            .unwrap_or(false);
        if parent_matches {
            return true;
        }
        let is_link = fs::symlink_metadata(managed_path)
            .map(|metadata| crate::app_core::metadata_is_directory_link(&metadata))
            .unwrap_or(false);
        !is_link && is_same_path(path, managed_path)
    })
}

fn is_same_path(left: &Path, right: &Path) -> bool {
    match (left.canonicalize(), right.canonicalize()) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

fn initialize_database_state() -> (Option<Connection>, skill_trash::SkillTrash) {
    let (db, report) = match initialize_managed_database() {
        Ok(result) => result,
        Err(error) => {
            let message = remember_database_initialization_error(&error);
            eprintln!("{}", message);
            return (None, skill_trash::SkillTrash::default());
        }
    };
    let mut restored_trash = skill_trash::SkillTrash::default();
    if let Err(error) = run_exclusive_operation(|db| {
        let (trash, removed) = skill_trash::restore_or_purge_abandoned_trash(db)?;
        restored_trash = trash;
        // 更新快照的启动兜底清理：崩溃残留与超限快照在此收敛。
        if let Err(error) = skill_snapshot::sweep_orphans(db) {
            eprintln!("清理更新快照失败: {}", error);
        }
        Ok(removed)
    }) {
        eprintln!("恢复可撤销暂存区失败: {}", error);
    }
    if report.recovered_transactions > 0 {
        eprintln!(
            "已恢复 {} 个未完成的文件事务",
            report.recovered_transactions
        );
    }
    for warning in report.warnings {
        eprintln!("{}", warning);
    }
    (Some(db), restored_trash)
}

#[cfg(test)]
mod tests;
