//! 同步业务接口。需要数据库的操作首次调用时自动初始化，诊断命令始终只读。
//! 长期运行的客户端用 `AppState::open` 检查启动结果，并在后台线程执行阻塞操作。
#![deny(unnameable_types)]

mod app_core;
mod claude_marketplace;
mod database;
mod finding_review;
mod git_backup;
mod install_policy;
mod installation;
mod library_config;
mod library_manifest;
mod managed_installation;
mod managed_state;
mod market;
mod operation_coordinator;
mod operation_plan;
mod organization_commands;
mod project_inspection;
mod runtime;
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

pub use app_core::expand_path;
pub use database::{select_data_profile, DataProfile};
pub use git_backup::GitBackup;
pub use install_policy::{InstallPolicyConfig, InstallPolicyDecision, InstallPolicyFinding};
pub use library_config::LibrarySettings;
pub use library_manifest::ImportPreview;
pub use market::{MarketSearchResponse, MarketSkill};
pub use project_inspection::{ProjectAssistantInspection, ProjectInspection, ProjectSkillEntry};
pub use runtime::{ensure_database, AppState};
pub use scenario_manifest::ScenarioManifestPreview;
pub use skill_doctor::{DoctorFinding, DoctorReport, DoctorSummary};
pub use skill_drift::{DriftSyncAction, DriftSyncConflict, DriftSyncPreview};
pub use skill_install::{InstallPreview, InstallResult, PreviewAction, PreviewConflict};
pub use skill_install_source::{is_git_install_source, InstallDetection};
pub use skill_model::{
    AIAssistant, ProjectSkillTargetPreview, Skill, SkillDescriptor, SkillInventoryFields,
    SkillOriginFields, SkillScanDiagnostic, SkillStructureFields,
};
pub use skill_orchestration::ManifestApplySummary;
pub use skill_package::{DetectedSkill, PackageDetection};
pub use skill_profile::{
    SkillSetProfile, SkillSetProfileDiff, SkillSetProfileIssue, SkillSetProfilePreview,
    SkillSetProfileStore,
};
pub use skill_snapshot::SkillSnapshot;
pub use skill_structure::{
    SkillBodyMatch, SkillValidationCheck, SkillValidationReport, SuspiciousFinding,
};
pub use skill_template::SkillDraftValidation;
pub use skill_trash::TrashReceipt;
pub use skillmate_manifest::{
    SkillMateManifestAction, SkillMateManifestConflict, SkillMateManifestIssue,
    SkillMateManifestPreview,
};
pub use update_preview::{FileChange, UpdateImpact, UpdatePreview};

use app_core::{managed_skill_roots, now_ms, project_skill_root_by_name};
use runtime::lock_app_db;

use install_policy::{load_install_policy, save_install_policy};

use installation::{
    apply_policy_to_preview, finalize_library_install_registration, rollback_install_result,
};
pub use installation::{
    install_skill, preview_install_skill, try_install_skill, InstallPreviewOptions,
    InstallSkillRequest,
};
use library_manifest::{
    build_library_export, merge_imported_library, preview_imported_library, read_library_export,
    write_library_export,
};
use managed_installation::{
    cleanup_skill_metadata, find_managed_installation, is_explicitly_managed,
    list_managed_installations, verify_managed_content_unchanged,
};
use operation_coordinator::{
    check_skill_update, check_skill_updates, is_known_skill_path, run_exclusive_operation,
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
use skill_install::seal_install_preview;
use skill_install_source::detect_install_source_rules;
use skill_inventory::{collect_known_skill_paths, scan_all_assistants};
use skill_library::{resolve_library_path, scan_unassigned_library_skills};
use skill_orchestration::{
    apply_manifest_with_plan, apply_profile_with_plan, build_current_manifest,
    build_project_manifest, preview_manifest, preview_profile, rollback_profile,
    save_current_profile,
};
use skill_origin::sync_info_json;

use skill_profile::read_skill_profiles;
use skill_reconcile::ReconcileTransaction;
use skill_structure::validate_skill_structure;
use skill_structure::{read_skill_preview, search_skill_body, SkillStructureInfo};
use skillmate_manifest::{read_skillmate_manifest, write_skillmate_manifest};
use std::fs;
use std::path::{Path, PathBuf};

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
    Ok(apply_manifest_summary(&path, plan_token.as_deref())?.message("manifest"))
}

pub fn apply_manifest_summary(
    path: &str,
    plan_token: Option<&str>,
) -> Result<ManifestApplySummary, String> {
    let manifest = read_skillmate_manifest(expand_path(path.trim()))?;
    run_exclusive_operation(|db| apply_manifest_with_plan(db, &manifest, plan_token))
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

/// 在同一次操作中读取助手和未分配的库内容，避免启用过程中重复或漏项。
pub fn dashboard_inventory() -> Result<(Vec<AIAssistant>, Vec<Skill>), String> {
    run_exclusive_operation(|db| {
        Ok((
            scan_all_assistants(db)?,
            scan_unassigned_library_skills(db)?,
        ))
    })
}

/// 只读诊断，不创建目录，不执行启动维护。
pub fn doctor() -> Result<DoctorReport, String> {
    operation_coordinator::run_readonly_operation(skill_doctor::collect_doctor_report)
}

/// 每条路径是否有可用更新，检查失败时保留原因。
pub type SkillUpdateCheck = (String, Result<bool, String>);

/// 强制检查所有已知 Skill。
pub fn check_known_skills() -> Result<Vec<SkillUpdateCheck>, String> {
    let paths = run_exclusive_operation(collect_known_skill_paths)?
        .into_iter()
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    Ok(check_skill_updates(&paths, true)?
        .into_iter()
        .map(|(path, result)| (path, result.map(|info| info.has_update)))
        .collect())
}

/// 返回完整统一库，包括已经启用的 Skill。
pub fn list_library_skills() -> Result<Vec<Skill>, String> {
    run_exclusive_operation(skill_library::scan_library_skills)
}

/// 仅返回尚未分配到平台的 Skill。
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
    Ok(state.lock_trash()?.list())
}

pub fn trash_skill(state: &AppState, path: String) -> Result<TrashReceipt, String> {
    let mut trash = state.lock_trash()?;
    run_exclusive_operation(|db| trash.trash(db, &expand_path(path.trim())))
}

pub fn restore_trashed_skill(state: &AppState, token: String) -> Result<String, String> {
    let mut trash = state.lock_trash()?;
    run_exclusive_operation(|db| trash.restore(db, token.trim()))
}

pub fn purge_trashed_skill(state: &AppState, token: String) -> Result<bool, String> {
    state.lock_trash()?.purge(token.trim())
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

#[cfg(test)]
mod tests;
