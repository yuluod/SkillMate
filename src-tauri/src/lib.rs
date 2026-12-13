#[cfg(desktop)]
mod tray;

use skillmate_core::{
    self as core_api, AppState, DriftSyncPreview, GitBackup, ImportPreview, InstallDetection,
    InstallPolicyConfig, InstallPreview, InstallResult, LibrarySettings, MarketSearchResponse,
    ProjectInspection, Scenario, ScenarioManifestPreview, SkillBodySearchResult,
    SkillDraftValidation, SkillMateManifestPreview, SkillSetProfilePreview, SkillSetProfileStore,
    SkillSnapshot, SkillValidationReport, Tag, TrashReceipt, UpdatePreview,
};
pub use skillmate_core::{
    cli, AIAssistant, ProjectSkillTargetPreview, Skill, SkillInventoryFields, SkillOriginFields,
    SkillScanDiagnostic, SkillStructureFields,
};
use std::process::Command;
use tauri::Manager;

async fn run_blocking_task<T, F>(task: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|error| format!("后台任务异常终止: {}", error))
}

#[tauri::command]
fn get_all_tags(state: tauri::State<'_, AppState>) -> Result<Vec<Tag>, String> {
    core_api::get_all_tags(&state)
}

#[tauri::command]
fn add_tag(name: String, color: String) -> Result<Tag, String> {
    core_api::add_tag(name, color)
}

#[tauri::command]
fn update_tag(tag_id: String, name: String, color: String) -> Result<Tag, String> {
    core_api::update_tag(tag_id, name, color)
}

#[tauri::command]
fn delete_tag(tag_id: String) -> Result<String, String> {
    core_api::delete_tag(tag_id)
}

#[tauri::command]
fn update_skill_tags(skill_path: String, tags: Vec<String>) -> Result<String, String> {
    core_api::update_skill_tags(skill_path, tags)
}

#[tauri::command]
fn set_skill_ignore(skill_path: String, ignored: bool) -> Result<String, String> {
    core_api::set_skill_ignore(skill_path, ignored)
}

#[tauri::command]
fn list_ignored_skills(state: tauri::State<'_, AppState>) -> Result<Vec<String>, String> {
    core_api::list_ignored_skills(&state)
}

#[tauri::command]
fn get_scenarios(state: tauri::State<'_, AppState>) -> Result<Vec<Scenario>, String> {
    core_api::get_scenarios(&state)
}

#[tauri::command]
fn create_scenario(
    name: String,
    description: String,
    skill_ids: Vec<String>,
) -> Result<Scenario, String> {
    core_api::create_scenario(name, description, skill_ids)
}

#[tauri::command]
fn delete_scenario(scenario_id: String) -> Result<String, String> {
    core_api::delete_scenario(scenario_id)
}

#[tauri::command]
async fn export_library(path: String) -> Result<String, String> {
    run_blocking_task(move || core_api::export_library(path)).await?
}

#[tauri::command]
fn preview_import_library(
    state: tauri::State<'_, AppState>,
    path: String,
    mode: Option<String>,
) -> Result<ImportPreview, String> {
    core_api::preview_import_library(&state, path, mode)
}

#[tauri::command]
fn import_library(
    path: String,
    mode: Option<String>,
    plan_token: Option<String>,
) -> Result<String, String> {
    core_api::import_library(path, mode, plan_token)
}

#[tauri::command]
fn export_scenario_manifest(path: String) -> Result<String, String> {
    core_api::export_scenario_manifest(path)
}

#[tauri::command(async)]
fn preview_import_scenario_manifest(
    state: tauri::State<'_, AppState>,
    path: String,
    mode: Option<String>,
) -> Result<ScenarioManifestPreview, String> {
    core_api::preview_import_scenario_manifest(&state, path, mode)
}

#[tauri::command(async)]
fn import_scenario_manifest(
    path: String,
    mode: Option<String>,
    plan_token: Option<String>,
) -> Result<String, String> {
    core_api::import_scenario_manifest(path, mode, plan_token)
}

#[tauri::command]
async fn export_skillmate_manifest(path: String) -> Result<String, String> {
    run_blocking_task(move || core_api::export_skillmate_manifest(path)).await?
}

#[tauri::command]
async fn export_project_skillmate_manifest(project_path: String) -> Result<String, String> {
    run_blocking_task(move || core_api::export_project_skillmate_manifest(project_path)).await?
}

#[tauri::command]
async fn preview_apply_skillmate_manifest(
    path: String,
) -> Result<SkillMateManifestPreview, String> {
    run_blocking_task(move || core_api::preview_apply_skillmate_manifest(path)).await?
}

#[tauri::command]
async fn apply_skillmate_manifest(
    path: String,
    plan_token: Option<String>,
) -> Result<String, String> {
    run_blocking_task(move || core_api::apply_skillmate_manifest(path, plan_token)).await?
}

#[tauri::command]
fn get_skill_profiles() -> Result<SkillSetProfileStore, String> {
    core_api::get_skill_profiles()
}

#[tauri::command]
async fn save_current_skill_profile(
    name: String,
    description: String,
) -> Result<SkillSetProfileStore, String> {
    run_blocking_task(move || core_api::save_current_skill_profile(name, description)).await?
}

#[tauri::command]
async fn preview_apply_skill_profile(profile_id: String) -> Result<SkillSetProfilePreview, String> {
    run_blocking_task(move || core_api::preview_apply_skill_profile(profile_id)).await?
}

#[tauri::command]
async fn apply_skill_profile(
    profile_id: String,
    plan_token: Option<String>,
) -> Result<String, String> {
    run_blocking_task(move || core_api::apply_skill_profile(profile_id, plan_token)).await?
}

#[tauri::command]
async fn rollback_skill_profile() -> Result<String, String> {
    run_blocking_task(core_api::rollback_skill_profile).await?
}

#[tauri::command]
async fn get_all_assistants() -> Result<Vec<AIAssistant>, String> {
    run_blocking_task(core_api::get_all_assistants).await?
}

#[tauri::command]
async fn get_library_skills() -> Result<Vec<Skill>, String> {
    run_blocking_task(core_api::get_library_skills).await?
}

#[tauri::command]
fn get_library_settings() -> Result<LibrarySettings, String> {
    core_api::get_library_settings()
}

#[tauri::command]
async fn set_library_root(path: String) -> Result<LibrarySettings, String> {
    run_blocking_task(move || core_api::set_library_root(path)).await?
}

#[tauri::command]
async fn inspect_project(project_path: String) -> Result<ProjectInspection, String> {
    run_blocking_task(move || core_api::inspect_project(project_path)).await?
}

#[tauri::command]
async fn preview_adopt_skill(
    path: String,
    assistant_name: String,
    project_path: Option<String>,
) -> InstallPreview {
    let fallback_path = path.clone();
    let fallback_assistant = assistant_name.clone();
    let fallback_project = project_path.clone();
    match run_blocking_task(move || {
        core_api::preview_adopt_skill(path, assistant_name, project_path)
    })
    .await
    {
        Ok(Ok(preview)) => preview,
        Ok(Err(error)) | Err(error) => core_api::failed_adoption_preview(
            &fallback_path,
            &fallback_assistant,
            fallback_project.as_deref(),
            error,
        ),
    }
}

#[tauri::command]
async fn adopt_skill(
    path: String,
    assistant_name: String,
    project_path: Option<String>,
    plan_token: Option<String>,
) -> InstallResult {
    match run_blocking_task(move || {
        core_api::adopt_skill(path, assistant_name, project_path, plan_token)
    })
    .await
    {
        Ok(Ok(result)) => result,
        Ok(Err(error)) | Err(error) => core_api::failed_install("接管任务异常终止", error),
    }
}

#[tauri::command]
async fn preview_materialize_skill(
    path: String,
    assistant_name: String,
    project_path: String,
) -> Result<InstallPreview, String> {
    run_blocking_task(move || {
        core_api::preview_materialize_skill(path, assistant_name, project_path)
    })
    .await?
}

#[tauri::command]
async fn materialize_skill(
    path: String,
    assistant_name: String,
    project_path: String,
    plan_token: Option<String>,
) -> InstallResult {
    match run_blocking_task(move || {
        core_api::materialize_skill(path, assistant_name, project_path, plan_token)
    })
    .await
    {
        Ok(Ok(result)) => result,
        Ok(Err(error)) | Err(error) => core_api::failed_install("项目副本任务异常终止", error),
    }
}

#[tauri::command]
fn get_git_backup(state: tauri::State<'_, AppState>) -> Result<GitBackup, String> {
    core_api::get_git_backup(&state)
}

#[tauri::command]
fn setup_git_backup(
    repo_path: String,
    remote_url: String,
    branch: String,
) -> Result<String, String> {
    core_api::setup_git_backup(repo_path, remote_url, branch)
}

#[tauri::command]
fn get_install_policy(state: tauri::State<'_, AppState>) -> Result<InstallPolicyConfig, String> {
    core_api::get_install_policy(&state)
}

#[tauri::command]
fn set_install_policy(config: InstallPolicyConfig) -> Result<InstallPolicyConfig, String> {
    core_api::set_install_policy(config)
}

#[tauri::command]
async fn sync_to_git(message: String) -> Result<String, String> {
    run_blocking_task(move || core_api::sync_to_git(message)).await?
}

#[tauri::command]
async fn review_suspicious_finding(
    kind: String,
    file: String,
    line: usize,
    excerpt: String,
    fingerprint: String,
) -> Result<(), String> {
    run_blocking_task(move || {
        core_api::review_suspicious_finding(kind, file, line, excerpt, fingerprint)
    })
    .await?
}

#[tauri::command]
async fn preview_install_skill(
    package: String,
    source: String,
    assistant_name: String,
    install_mode: Option<String>,
    project_path: Option<String>,
    selected_skill_paths: Option<Vec<String>>,
    preferred_skill_id: Option<String>,
) -> InstallPreview {
    let task = core_api::InstallPreviewOptions {
        package,
        source,
        assistant_name,
        install_mode,
        project_path,
        selected_skill_paths,
        preferred_skill_id,
    };
    let fallback = task.clone();
    match run_blocking_task(move || core_api::preview_install_skill(task)).await {
        Ok(Ok(preview)) => preview,
        Ok(Err(error)) | Err(error) => fallback.failed_preview(error),
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn install_skill(
    package: String,
    source: String,
    assistant_name: String,
    install_mode: Option<String>,
    project_path: Option<String>,
    selected_skill_paths: Option<Vec<String>>,
    preferred_skill_id: Option<String>,
    plan_token: Option<String>,
) -> InstallResult {
    let request = core_api::InstallSkillRequest {
        package,
        source,
        assistant_name,
        install_mode,
        project_path,
        selected_skill_paths,
        preferred_skill_id,
        plan_token,
    };
    match run_blocking_task(move || core_api::install_skill(request)).await {
        Ok(result) => result,
        Err(error) => core_api::failed_install("安装任务异常终止", error),
    }
}

#[tauri::command]
async fn delete_skill(path: String) -> Result<String, String> {
    run_blocking_task(move || core_api::delete_skill(path)).await?
}

#[tauri::command]
fn list_trashed_skills(state: tauri::State<'_, AppState>) -> Result<Vec<TrashReceipt>, String> {
    core_api::list_trashed_skills(&state)
}

#[tauri::command]
fn trash_skill(state: tauri::State<'_, AppState>, path: String) -> Result<TrashReceipt, String> {
    core_api::trash_skill(&state, path)
}

#[tauri::command]
fn restore_trashed_skill(
    state: tauri::State<'_, AppState>,
    token: String,
) -> Result<String, String> {
    core_api::restore_trashed_skill(&state, token)
}

#[tauri::command]
fn purge_trashed_skill(state: tauri::State<'_, AppState>, token: String) -> Result<bool, String> {
    core_api::purge_trashed_skill(&state, token)
}

#[tauri::command]
async fn search_market(source: String, query: String) -> Result<MarketSearchResponse, String> {
    run_blocking_task(move || core_api::search_market(source, query)).await?
}

#[tauri::command]
async fn preview_sync_skill_copies(
    source_path: String,
    target_paths: Vec<String>,
) -> Result<DriftSyncPreview, String> {
    run_blocking_task(move || core_api::preview_sync_skill_copies(source_path, target_paths))
        .await?
}

#[tauri::command]
async fn sync_skill_copies(
    source_path: String,
    target_paths: Vec<String>,
    plan_token: Option<String>,
) -> Result<String, String> {
    run_blocking_task(move || core_api::sync_skill_copies(source_path, target_paths, plan_token))
        .await?
}

#[tauri::command]
async fn unlink_symlink_skill(path: String) -> Result<String, String> {
    run_blocking_task(move || core_api::unlink_symlink_skill(path)).await?
}

#[tauri::command]
fn get_skill_readme(state: tauri::State<'_, AppState>, path: String) -> Result<String, String> {
    core_api::get_skill_readme(&state, path)
}

#[tauri::command]
fn search_skill_bodies(
    state: tauri::State<'_, AppState>,
    paths: Vec<String>,
    query: String,
) -> Result<SkillBodySearchResult, String> {
    core_api::search_skill_bodies(&state, paths, query)
}

#[tauri::command(async)]
fn inspect_skill_validation(
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<SkillValidationReport, String> {
    core_api::inspect_skill_validation(&state, path)
}

#[tauri::command]
fn detect_install_source(input: String) -> InstallDetection {
    core_api::detect_install_source(input)
}

#[tauri::command]
fn validate_skill_draft(
    state: tauri::State<'_, AppState>,
    name: String,
    description: String,
) -> Result<SkillDraftValidation, String> {
    core_api::validate_skill_draft(&state, name, description)
}

#[tauri::command]
fn create_library_skill(
    name: String,
    description: String,
    locale: Option<String>,
) -> Result<String, String> {
    core_api::create_library_skill(name, description, locale)
}

#[tauri::command]
fn preview_project_skill_targets(
    project_path: String,
) -> Result<Vec<ProjectSkillTargetPreview>, String> {
    core_api::preview_project_skill_targets(project_path)
}

#[tauri::command]
async fn check_update(path: String, force: Option<bool>) -> serde_json::Value {
    match run_blocking_task(move || core_api::check_update(path, force)).await {
        Ok(result) => result,
        Err(error) => core_api::failed_sync_info(&format!("检查任务异常终止: {}", error)),
    }
}

#[tauri::command]
async fn check_updates(
    paths: Vec<String>,
    force: Option<bool>,
) -> Result<Vec<serde_json::Value>, String> {
    run_blocking_task(move || core_api::check_updates(paths, force)).await?
}

#[tauri::command]
async fn preview_skill_update(path: String) -> Result<UpdatePreview, String> {
    run_blocking_task(move || core_api::preview_skill_update(path)).await?
}

#[tauri::command]
async fn update_from_upstream(path: String, plan_token: Option<String>) -> Result<String, String> {
    run_blocking_task(move || core_api::update_from_upstream(path, plan_token)).await?
}

#[tauri::command]
async fn list_skill_snapshots(path: String) -> Result<Vec<SkillSnapshot>, String> {
    run_blocking_task(move || core_api::list_skill_snapshots(path)).await?
}

#[tauri::command]
async fn preview_skill_rollback(path: String) -> Result<UpdatePreview, String> {
    run_blocking_task(move || core_api::preview_skill_rollback(path)).await?
}

#[tauri::command]
async fn apply_skill_rollback(path: String, plan_token: Option<String>) -> Result<String, String> {
    run_blocking_task(move || core_api::apply_skill_rollback(path, plan_token)).await?
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let url = url.trim();
    if !(url.starts_with("https://github.com/") || url.starts_with("https://skills.sh/")) {
        return Err("只允许打开受支持的 Skill 来源".to_string());
    }
    #[cfg(target_os = "windows")]
    Command::new("explorer")
        .arg(url)
        .spawn()
        .map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    Command::new("open")
        .arg(url)
        .spawn()
        .map_err(|e| e.to_string())?;
    #[cfg(target_os = "linux")]
    Command::new("xdg-open")
        .arg(url)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn open_folder(state: tauri::State<'_, AppState>, path: String) -> Result<(), String> {
    let target = core_api::openable_folder(&state, &path)?;
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(&target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(&target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            app.manage(AppState::initialize());
            #[cfg(desktop)]
            tray::setup(app)?;
            Ok(())
        })
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            get_all_assistants,
            get_library_skills,
            get_library_settings,
            set_library_root,
            inspect_project,
            preview_adopt_skill,
            adopt_skill,
            preview_materialize_skill,
            materialize_skill,
            get_all_tags,
            add_tag,
            update_tag,
            delete_tag,
            update_skill_tags,
            validate_skill_draft,
            create_library_skill,
            set_skill_ignore,
            list_ignored_skills,
            get_scenarios,
            create_scenario,
            delete_scenario,
            get_git_backup,
            setup_git_backup,
            get_install_policy,
            set_install_policy,
            sync_to_git,
            preview_install_skill,
            install_skill,
            delete_skill,
            list_trashed_skills,
            trash_skill,
            restore_trashed_skill,
            purge_trashed_skill,
            unlink_symlink_skill,
            get_skill_readme,
            search_skill_bodies,
            inspect_skill_validation,
            detect_install_source,
            preview_project_skill_targets,
            check_update,
            check_updates,
            update_from_upstream,
            preview_skill_update,
            list_skill_snapshots,
            preview_skill_rollback,
            apply_skill_rollback,
            search_market,
            preview_sync_skill_copies,
            sync_skill_copies,
            export_library,
            preview_import_library,
            import_library,
            export_scenario_manifest,
            preview_import_scenario_manifest,
            import_scenario_manifest,
            export_skillmate_manifest,
            export_project_skillmate_manifest,
            preview_apply_skillmate_manifest,
            apply_skillmate_manifest,
            get_skill_profiles,
            save_current_skill_profile,
            preview_apply_skill_profile,
            apply_skill_profile,
            rollback_skill_profile,
            open_external_url,
            open_folder,
            review_suspicious_finding
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::run_blocking_task;
    #[test]
    fn blocking_task_runs_on_dedicated_thread() {
        let caller = std::thread::current().id();
        let worker =
            tauri::async_runtime::block_on(run_blocking_task(|| std::thread::current().id()))
                .unwrap();

        assert_ne!(worker, caller);
    }
}
