use crate::app_core::{assistant_root_by_name, expand_path, project_skill_root_by_name};
use crate::install_policy::{
    evaluate_install_policy, load_install_policy, policy_failure_decision, InstallPolicyInput,
};
use crate::managed_installation::{
    find_managed_installation, record_managed_path, refresh_managed_installation,
};
use crate::operation_coordinator::run_exclusive_operation;
use crate::operation_plan::verify_operation_plan;
use crate::skill_install::{
    install_selected_local_package_at_digest, installable_content_fingerprint,
    preview_selected_local_install_source, seal_install_preview, PreparedGitInstall,
};
use crate::skill_install_source::{install_target_name, is_git_install_source};
use crate::skill_library::{
    add_deployment_to_preview, copy_origin_to_deployment, deploy_library_skill,
    is_library_skill_path, library_root, library_skill_id, register_deployment,
    register_library_skill, reuse_library_preview,
};
use crate::skill_origin::{
    save_installed_git_meta as save_git_origin_meta,
    save_installed_local_meta as save_local_origin_meta,
};
use crate::skill_reconcile::ReconcileTransaction;
use crate::{
    claude_marketplace, install_policy, install_result, managed_state, skill_install,
    skill_library, skill_origin, skill_structure, InstallPolicyConfig, InstallPreview,
    InstallResult, PackageDetection,
};
use rusqlite::Connection;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn preview_install_skill(options: InstallPreviewOptions) -> Result<InstallPreview, String> {
    crate::runtime::ensure_database()?;
    let request = InstallPreviewRequest {
        package: &options.package,
        source: &options.source,
        assistant_name: &options.assistant_name,
        mode: options.install_mode.as_deref().unwrap_or("copy"),
        project_path: options.project_path.as_deref(),
        selected_skill_paths: options.selected_skill_paths.as_deref(),
        preferred_skill_id: options.preferred_skill_id.as_deref(),
    };
    let prepared = request.prepare();
    run_exclusive_operation(|db| {
        let policy = load_install_policy(db);
        Ok(preview_prepared(
            db,
            request,
            policy.as_ref().map_err(Clone::clone),
            &prepared,
        ))
    })
}

pub(super) struct InstallPreviewRequest<'a> {
    pub(super) package: &'a str,
    pub(super) source: &'a str,
    pub(super) assistant_name: &'a str,
    pub(super) mode: &'a str,
    pub(super) project_path: Option<&'a str>,
    pub(super) selected_skill_paths: Option<&'a [String]>,
    pub(super) preferred_skill_id: Option<&'a str>,
}

// 市场来源只解析一次，预览、校验和写入使用同一次检出。网络操作在操作锁外完成。
struct PreparedSource {
    marketplace: Option<Result<(String, String), String>>,
    git: Option<Result<PreparedGitInstall, String>>,
}

impl InstallPreviewRequest<'_> {
    fn prepare(&self) -> PreparedSource {
        let marketplace = (self.source == "claude_marketplace")
            .then(|| claude_marketplace::resolve_plugin_source(self.package));
        let (package, source) = match &marketplace {
            Some(Ok((package, source))) => (package.as_str(), source.as_str()),
            _ => (self.package, self.source),
        };
        let git = is_git_install_source(source).then(|| {
            PreparedGitInstall::prepare_selected(
                package,
                self.selected_skill_paths,
                self.preferred_skill_id,
            )
        });
        PreparedSource { marketplace, git }
    }
}

#[cfg(test)]
pub(super) fn build_install_request_preview(
    db: &Connection,
    request: InstallPreviewRequest<'_>,
    policy: Result<&InstallPolicyConfig, String>,
) -> InstallPreview {
    let prepared = request.prepare();
    preview_prepared(db, request, policy, &prepared)
}

fn preview_prepared(
    db: &Connection,
    request: InstallPreviewRequest<'_>,
    policy: Result<&InstallPolicyConfig, String>,
    prepared: &PreparedSource,
) -> InstallPreview {
    let InstallPreviewRequest {
        package,
        source,
        assistant_name,
        mode,
        project_path,
        ..
    } = request;
    let (package, source) = match &prepared.marketplace {
        Some(Ok((package, source))) => (package.as_str(), source.as_str()),
        Some(Err(error)) => {
            return finalize_install_request_preview(
                mark_reviewed_findings(
                    db,
                    install_preview_error(error.clone(), source.to_string(), String::new()),
                ),
                package,
                source,
                assistant_name,
                mode,
                project_path,
                policy,
            )
        }
        None => (package, source),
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
    preview_at_roots(
        db,
        InstallPreviewRequest {
            package,
            source,
            ..request
        },
        policy,
        prepared,
        &library_root,
        deployment_root.as_deref(),
    )
}

fn preview_at_roots(
    db: &Connection,
    request: InstallPreviewRequest<'_>,
    policy: Result<&InstallPolicyConfig, String>,
    prepared: &PreparedSource,
    library_root: &Path,
    deployment_root: Option<&Path>,
) -> InstallPreview {
    let InstallPreviewRequest {
        package,
        source,
        assistant_name,
        mode,
        project_path,
        selected_skill_paths,
        ..
    } = request;
    let preview = if let Some(git) = &prepared.git {
        let skill_name = install_target_name(package, source).unwrap_or_default();
        match git {
            Ok(git) => git.preview(library_root, &skill_name),
            Err(error) => {
                let mut preview = install_preview_error(
                    error.clone(),
                    "git".to_string(),
                    library_root.join(&skill_name).to_string_lossy().to_string(),
                );
                preview.target_name = skill_name;
                preview
            }
        }
    } else {
        let preview =
            preview_selected_local_install_source(package, library_root, selected_skill_paths);
        if source == "local" && is_library_skill_path(&expand_path(package.trim())) {
            reuse_library_preview(db, preview)
        } else {
            preview
        }
    };
    let preview = if let Some(deployment_root) = deployment_root {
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
    pub fn with_plan(self, token: String) -> InstallSkillRequest {
        InstallSkillRequest {
            package: self.package,
            source: self.source,
            assistant_name: self.assistant_name,
            install_mode: self.install_mode,
            project_path: self.project_path,
            selected_skill_paths: self.selected_skill_paths,
            preferred_skill_id: self.preferred_skill_id,
            plan_token: Some(token),
        }
    }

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
    try_install_skill(request).unwrap_or_else(|error| install_result(false, error, "", None))
}

/// 保留协调层错误，供需要区分执行失败和业务拒绝的调用方使用。
pub fn try_install_skill(request: InstallSkillRequest) -> Result<InstallResult, String> {
    crate::runtime::ensure_database()?;
    let prepared = request.preview_request().prepare();
    run_exclusive_operation(move |db| Ok(apply_prepared_install(db, request, prepared)))
}

impl InstallSkillRequest {
    fn preview_request(&self) -> InstallPreviewRequest<'_> {
        InstallPreviewRequest {
            package: &self.package,
            source: &self.source,
            assistant_name: &self.assistant_name,
            mode: self.install_mode.as_deref().unwrap_or("copy"),
            project_path: self.project_path.as_deref(),
            selected_skill_paths: self.selected_skill_paths.as_deref(),
            preferred_skill_id: self.preferred_skill_id.as_deref(),
        }
    }
}

#[cfg(test)]
pub(super) fn install_skill_exclusive(
    db: &Connection,
    request: InstallSkillRequest,
) -> InstallResult {
    let prepared = request.preview_request().prepare();
    apply_prepared_install(db, request, prepared)
}

fn apply_prepared_install(
    db: &Connection,
    mut request: InstallSkillRequest,
    mut prepared: PreparedSource,
) -> InstallResult {
    match prepared.marketplace.take() {
        Some(Ok((package, source))) => {
            request.package = package;
            request.source = source;
        }
        Some(Err(error)) => return install_result(false, error, "", None),
        None => {}
    }
    let preview_request = request.preview_request();
    let library_only = preview_request.mode == "library";
    let deployment_root = if library_only {
        None
    } else {
        match install_target_root(
            preview_request.assistant_name,
            preview_request.mode,
            preview_request.project_path,
        ) {
            Ok(path) => Some(path),
            Err(error) => return install_result(false, error, "", None),
        }
    };
    let library_root = match library_root() {
        Ok(path) => path,
        Err(error) => return install_result(false, error, "", None),
    };
    let skill_name = match install_target_name(&request.package, &request.source) {
        Ok(name) => name,
        Err(error) => return install_result(false, error, "", None),
    };
    let policy = load_install_policy(db);
    let current_preview = preview_at_roots(
        db,
        preview_request,
        policy.as_ref().map_err(Clone::clone),
        &prepared,
        &library_root,
        deployment_root.as_deref(),
    );
    let InstallSkillRequest {
        package,
        source,
        assistant_name,
        install_mode,
        project_path,
        selected_skill_paths,
        plan_token,
        ..
    } = request;
    let mode = install_mode.unwrap_or_else(|| "copy".to_string());
    let reuse_existing_library =
        source == "local" && is_library_skill_path(&expand_path(package.trim()));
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
        source_kind if is_git_install_source(source_kind) => prepared
            .git
            .unwrap_or_else(|| Err("Git 安装来源尚未准备完成".to_string()))
            .and_then(|git| {
                git.apply(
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

pub(super) fn rollback_install_attempt(
    transaction: &mut ReconcileTransaction<'_>,
) -> Result<(), String> {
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

pub(super) fn install_preview_error(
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
