use crate::managed_installation::list_managed_installations;
use crate::skill_inventory::scan_all_assistants_readonly;
use crate::skill_library::{directory_link_mode, read_library_skills, DirectoryLinkMode};
use crate::{AIAssistant, Skill};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

/// `doctor` 的分类与 GUI 概览的「需处理事项」同源：同一批 scan 数据按
/// 类别重新归纳，只读、不写文件也不改数据库。
#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DoctorFinding {
    pub severity: String,
    pub category: String,
    pub code: String,
    pub path: String,
    pub message: String,
    pub suggestion: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DoctorSummary {
    pub assistants: usize,
    pub skills: usize,
    pub library_skills: usize,
    pub errors: usize,
    pub warnings: usize,
    pub link_mode: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DoctorReport {
    pub status: String,
    pub summary: DoctorSummary,
    pub findings: Vec<DoctorFinding>,
}

pub fn collect_doctor_report(db: &Connection) -> Result<DoctorReport, String> {
    // 与 GUI 概览同一批只读扫描结果，保证 doctor 与桌面诊断口径一致。
    let assistants = scan_all_assistants_readonly(db)?;
    let library_skills = read_library_skills(db)?;
    let missing_targets = missing_registered_targets(db)?;
    let link_mode = directory_link_mode();
    Ok(build_doctor_report(
        &assistants,
        &library_skills,
        &missing_targets,
        link_mode,
    ))
}

/// 登记在册但磁盘上彻底消失的目标路径：扫描按 exists/symlink 过滤，
/// 这类路径不会进入扫描结果，必须按登记单独核验。
fn missing_registered_targets(db: &Connection) -> Result<Vec<PathBuf>, String> {
    let mut registered = BTreeSet::new();
    for installation in list_managed_installations(db)? {
        registered.insert(installation.path);
    }
    let mut statement = db
        .prepare("SELECT target_path FROM skill_deployments")
        .map_err(|error| error.to_string())?;
    let targets = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    drop(statement);
    registered.extend(targets.into_iter().map(PathBuf::from));
    Ok(registered
        .into_iter()
        .filter(|path| !path.exists() && fs::symlink_metadata(path).is_err())
        .collect())
}

fn build_doctor_report(
    assistants: &[AIAssistant],
    library_skills: &[Skill],
    missing_targets: &[PathBuf],
    link_mode: DirectoryLinkMode,
) -> DoctorReport {
    let mut findings = Vec::new();
    let mut seen = BTreeSet::new();
    let mut push = |finding: DoctorFinding| {
        if seen.insert((
            finding.category.clone(),
            finding.path.clone(),
            finding.code.clone(),
        )) {
            findings.push(finding);
        }
    };

    for assistant in assistants {
        for diagnostic in &assistant.diagnostics {
            push(DoctorFinding {
                severity: "warning".into(),
                category: "scan".into(),
                code: diagnostic.code.clone(),
                path: diagnostic.path.clone(),
                message: diagnostic.message.clone(),
                suggestion: "修复目录权限或移除残留项后用 smcli scan 复查".into(),
            });
        }
        for skill in &assistant.skills {
            collect_skill_findings(skill, false, &mut push);
        }
    }
    for skill in library_skills {
        collect_skill_findings(skill, true, &mut push);
    }
    for path in missing_targets {
        push(DoctorFinding {
            severity: "error".into(),
            category: "broken_deployment".into(),
            code: "path_missing".into(),
            path: path.to_string_lossy().into_owned(),
            message: "登记的启用位置已不存在".into(),
            suggestion: "用 smcli enable 重新启用，或在应用中停用该位置".into(),
        });
    }

    if let DirectoryLinkMode::Unavailable = link_mode {
        push(DoctorFinding {
            severity: "warning".into(),
            category: "link_capability".into(),
            code: "directory_link_unavailable".into(),
            path: String::new(),
            message: "目录符号链接与 NTFS junction 均不可用，连接启用将被阻断".into(),
            suggestion: "开启系统开发者模式或以具备创建链接权限的账户运行".into(),
        });
    }

    let errors = findings
        .iter()
        .filter(|finding| finding.severity == "error")
        .count();
    let warnings = findings.len() - errors;
    let status = if errors > 0 {
        "errors"
    } else if warnings > 0 {
        "warnings"
    } else {
        "healthy"
    };
    DoctorReport {
        status: status.into(),
        summary: DoctorSummary {
            assistants: assistants.len(),
            skills: assistants.iter().map(|item| item.skills.len()).sum(),
            library_skills: library_skills.len(),
            errors,
            warnings,
            link_mode: format!("{link_mode:?}").to_lowercase(),
        },
        findings,
    }
}

fn collect_skill_findings(skill: &Skill, in_library: bool, push: &mut impl FnMut(DoctorFinding)) {
    let warnings = &skill.structure.structure_warnings;
    let path = skill.inventory.path.clone();
    if warnings.iter().any(|code| code == "path_missing") {
        push(DoctorFinding {
            severity: "error".into(),
            category: "broken_deployment".into(),
            code: "path_missing".into(),
            path: path.clone(),
            message: if in_library {
                "库主副本路径缺失".into()
            } else {
                "启用位置路径缺失，连接或内容已断链".into()
            },
            suggestion: "用 smcli enable 重新启用，或在应用中停用该位置".into(),
        });
    }
    match skill.origin.sync_state.as_str() {
        "source_missing" => push(DoctorFinding {
            severity: "error".into(),
            category: "missing_origin".into(),
            code: "source_missing".into(),
            path: path.clone(),
            message: "登记的来源已失联".into(),
            suggestion: "确认来源路径后用 smcli add 重新添加".into(),
        }),
        "failed" => push(DoctorFinding {
            severity: "warning".into(),
            category: "missing_origin".into(),
            code: "probe_failed".into(),
            path: path.clone(),
            message: "来源检查失败，可能是暂时性问题".into(),
            suggestion: "用 smcli maintain 重新检查".into(),
        }),
        _ => {}
    }
    if skill.structure.structure_status != "complete" {
        push(DoctorFinding {
            severity: "warning".into(),
            category: "structure".into(),
            code: skill.structure.structure_status.clone(),
            path: path.clone(),
            message: format!(
                "结构状态为 {}，不符合完整 Skill 规范",
                skill.structure.structure_status
            ),
            suggestion: "修复入口文档后用 smcli scan 复查".into(),
        });
    }
    if warnings
        .iter()
        .any(|code| code == "managed_content_changed")
    {
        push(DoctorFinding {
            severity: "warning".into(),
            category: "drift".into(),
            code: "managed_content_changed".into(),
            path: path.clone(),
            message: "本地内容与受管登记状态不一致".into(),
            suggestion: "在应用更新预览中确认差异，或用 smcli verify 复核清单".into(),
        });
    }
    if warnings
        .iter()
        .any(|code| code == "suspicious_instructions")
    {
        push(DoctorFinding {
            severity: "warning".into(),
            category: "suspicious".into(),
            code: "suspicious_instructions".into(),
            path: path.clone(),
            message: "SKILL.md 正文疑似包含诱导 Agent 的指令".into(),
            suggestion: "在应用安装或更新预览中逐条审阅后决定是否标记".into(),
        });
    }
    if !skill.origin.managed_by_app {
        push(DoctorFinding {
            severity: "warning".into(),
            category: "external".into(),
            code: "externally_managed".into(),
            path,
            message: "由外部工具或手工管理，SkillMate 不跟踪其更新".into(),
            suggestion: "需要受管时用 smcli adopt 显式接管".into(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        SkillInventoryFields, SkillOriginFields, SkillScanDiagnostic, SkillStructureFields,
    };

    fn skill(path: &str) -> Skill {
        Skill {
            inventory: SkillInventoryFields {
                id: path.into(),
                name: "writer".into(),
                path: path.into(),
                skill_type: "skill".into(),
                source: "test".into(),
                source_type: "local".into(),
                content_source: "local".into(),
                manager: "skillmate".into(),
                update_strategy: "manual".into(),
                size: "1 KB".into(),
                modified: "0".into(),
                tags: vec![],
                description: String::new(),
                readme: String::new(),
                version: String::new(),
                content_hash: String::new(),
            },
            origin: SkillOriginFields {
                upstream_url: String::new(),
                has_update: false,
                origin_kind: String::new(),
                origin_locator: String::new(),
                resolved_locator: String::new(),
                tracking_ref: String::new(),
                installed_ref: String::new(),
                latest_ref: String::new(),
                sync_state: "ok".into(),
                sync_message: String::new(),
                lag_count: 0,
                last_probe_at: None,
                last_sync_at: None,
                managed_by_app: true,
                can_check: true,
                can_sync: true,
                symlink_source: None,
            },
            structure: SkillStructureFields {
                structure_status: "complete".into(),
                structure_features: vec![],
                structure_warnings: vec![],
                manifest_title: None,
                manifest_description: None,
            },
        }
    }

    fn assistant(skills: Vec<Skill>) -> AIAssistant {
        AIAssistant {
            name: "Codex".into(),
            path: "/codex".into(),
            paths: vec!["/codex".into()],
            ai_type: "codex".into(),
            icon: "codex".into(),
            skills,
            diagnostics: vec![],
            exists: true,
            supports_project_skills: true,
        }
    }

    #[test]
    fn healthy_library_reports_healthy_status() {
        let report = build_doctor_report(
            &[assistant(vec![skill("/lib/writer")])],
            &[skill("/lib/writer")],
            &[],
            DirectoryLinkMode::Symlink,
        );
        // 受管且结构完整的条目不产生任何 finding
        assert_eq!(report.status, "healthy");
    }

    #[test]
    fn broken_deployment_and_missing_origin_are_errors() {
        let mut broken = skill("/claude/writer");
        broken.structure.structure_warnings = vec!["path_missing".into()];
        let mut lost = skill("/lib/lost");
        lost.origin.sync_state = "source_missing".into();
        let report = build_doctor_report(
            &[assistant(vec![broken, lost])],
            &[],
            &[PathBuf::from("/gone/deployed-writer")],
            DirectoryLinkMode::Symlink,
        );
        assert_eq!(report.status, "errors");
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.category == "broken_deployment"
                && finding.path == "/gone/deployed-writer"));
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.category == "missing_origin"));
    }

    #[test]
    fn structure_drift_external_and_scan_issues_are_warnings() {
        let mut rough = skill("/claude/rough");
        rough.structure.structure_status = "needs_fix".into();
        rough.structure.structure_warnings = vec![
            "managed_content_changed".into(),
            "suspicious_instructions".into(),
        ];
        let mut external = skill("/claude/vendor");
        external.origin.managed_by_app = false;
        let mut host = assistant(vec![rough, external.clone()]);
        host.diagnostics.push(SkillScanDiagnostic {
            path: "/claude/blocked".into(),
            code: "unreadable".into(),
            message: "目录不可读".into(),
        });
        let report = build_doctor_report(&[host], &[external], &[], DirectoryLinkMode::Unavailable);
        assert_eq!(report.status, "warnings");
        for category in [
            "structure",
            "drift",
            "suspicious",
            "external",
            "scan",
            "link_capability",
        ] {
            assert!(
                report
                    .findings
                    .iter()
                    .any(|finding| finding.category == category),
                "缺少 {category} 类 finding"
            );
        }
        assert!(report
            .findings
            .iter()
            .all(|finding| finding.severity == "warning"));
    }

    struct DoctorFixture {
        root: PathBuf,
        deployment_root: PathBuf,
        library_path: PathBuf,
        deployment_path: PathBuf,
        db_file: PathBuf,
    }

    /// 登记完好的库 + 部署链接，删掉任意一边后即 doctor 要诊断的原始坏态。
    fn doctor_readonly_fixture() -> Option<DoctorFixture> {
        use crate::managed_installation::record_managed_root;
        use crate::managed_state::{mark_managed_skill, LIBRARY_OWNER_NAME};

        let root = std::env::temp_dir().join(format!(
            "skillmate-doctor-readonly-{}-{}",
            std::process::id(),
            crate::app_core::generate_id()
        ));
        let library_root = root.join("a-library");
        let deployment_root = root.join("z-deployments");
        let library_path = library_root.join("writer");
        let deployment_path = deployment_root.join("writer");
        let db_file = root.join("data.db");
        std::fs::create_dir_all(&library_path).unwrap();
        std::fs::create_dir_all(&deployment_root).unwrap();
        std::fs::write(library_path.join("SKILL.md"), "writer").unwrap();
        if !crate::app_core::create_test_directory_symlink_or_skip(&library_path, &deployment_path)
        {
            let _ = std::fs::remove_dir_all(root);
            return None;
        }
        {
            let db = rusqlite::Connection::open(&db_file).unwrap();
            db.execute_batch(
                "CREATE TABLE managed_installations (
                    skill_path TEXT PRIMARY KEY, assistant TEXT NOT NULL, source TEXT NOT NULL,
                    source_kind TEXT NOT NULL, target_name TEXT NOT NULL, scope TEXT NOT NULL,
                    install_mode TEXT NOT NULL, project_path TEXT, tracking_ref TEXT, subdir TEXT,
                    resolved_ref TEXT, content_hash TEXT, installed_at TEXT NOT NULL
                );
                CREATE TABLE skill_origin_meta (
                    skill_path TEXT PRIMARY KEY, origin_kind TEXT NOT NULL, origin_locator TEXT NOT NULL,
                    resolved_locator TEXT NOT NULL, tracking_ref TEXT NOT NULL, installed_ref TEXT NOT NULL,
                    latest_ref TEXT NOT NULL, sync_state TEXT NOT NULL, sync_message TEXT NOT NULL,
                    lag_count INTEGER NOT NULL, last_probe_at INTEGER, last_sync_at INTEGER,
                    managed_by_app INTEGER NOT NULL
                );
                CREATE TABLE skill_tags (
                    skill_path TEXT PRIMARY KEY, tags TEXT, tags_json TEXT NOT NULL DEFAULT '[]'
                );
                CREATE TABLE managed_roots (
                    root_path TEXT PRIMARY KEY, scope TEXT NOT NULL,
                    project_path TEXT, updated_at TEXT NOT NULL
                );
                CREATE TABLE library_skills (
                    id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE, library_path TEXT NOT NULL UNIQUE,
                    source TEXT NOT NULL, source_kind TEXT NOT NULL, resolved_ref TEXT,
                    content_hash TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL
                );
                CREATE TABLE skill_deployments (
                    target_path TEXT PRIMARY KEY, skill_id TEXT NOT NULL, library_path TEXT NOT NULL,
                    assistant TEXT NOT NULL, scope TEXT NOT NULL, project_path TEXT,
                    deploy_mode TEXT NOT NULL, deployed_at TEXT NOT NULL,
                    FOREIGN KEY(skill_id) REFERENCES library_skills(id) ON DELETE RESTRICT
                );",
            )
            .unwrap();
            mark_managed_skill(
                &library_root,
                LIBRARY_OWNER_NAME,
                &library_path,
                "local:/tmp/writer",
            )
            .unwrap();
            mark_managed_skill(
                &deployment_root,
                "Codex",
                &deployment_path,
                &format!("symlink:{}", library_path.to_string_lossy()),
            )
            .unwrap();
            record_managed_root(&db, &library_root, "library", None).unwrap();
            record_managed_root(&db, &deployment_root, "global", None).unwrap();
            db.execute(
                "INSERT INTO library_skills VALUES (?, 'writer', ?, 'local:/tmp/writer', 'local',
                 NULL, 'hash', 'now', 'now')",
                rusqlite::params!["skill-1", library_path.to_string_lossy().to_string()],
            )
            .unwrap();
            db.execute(
                "INSERT INTO skill_deployments VALUES (?, 'skill-1', ?, 'Codex', 'global', NULL,
                 'symlink', 'now')",
                rusqlite::params![
                    deployment_path.to_string_lossy().to_string(),
                    library_path.to_string_lossy().to_string()
                ],
            )
            .unwrap();
        }
        Some(DoctorFixture {
            root,
            deployment_root,
            library_path,
            deployment_path,
            db_file,
        })
    }

    fn run_doctor_collecting(db_file: &std::path::Path) -> Vec<(String, String)> {
        let report = crate::operation_coordinator::run_readonly_operation_with(
            || Ok(()),
            || crate::database::open_readonly_db_connection_at(db_file),
            crate::skill_doctor::collect_doctor_report,
        )
        .unwrap();
        assert_eq!(report.status, "errors");
        report
            .findings
            .into_iter()
            .map(|finding| (finding.category, finding.path))
            .collect()
    }

    /// 数据库文件字节、登记表行数与 sidecar 全部原样：doctor 不做恢复、迁移与清理。
    fn assert_doctor_left_no_trace(fixture: &DoctorFixture, db_bytes_before: &[u8]) {
        use crate::managed_installation::list_managed_installations;
        use crate::managed_state::read_managed_state;

        assert_eq!(
            std::fs::read(&fixture.db_file).unwrap(),
            db_bytes_before,
            "data.db 内容被改动"
        );
        let verify = rusqlite::Connection::open(&fixture.db_file).unwrap();
        assert_eq!(list_managed_installations(&verify).unwrap().len(), 2);
        for (table, expected) in [("library_skills", 1i64), ("skill_deployments", 1)] {
            assert_eq!(
                verify
                    .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row
                        .get::<_, i64>(0))
                    .unwrap(),
                expected
            );
        }
        assert_eq!(
            read_managed_state(&fixture.deployment_root)
                .unwrap()
                .managed_skills
                .len(),
            1
        );
    }

    #[test]
    fn doctor_reports_broken_state_without_mutating_registration_or_files() {
        let Some(fixture) = doctor_readonly_fixture() else {
            return;
        };
        // 用户删掉库主副本后：部署链接悬挂、登记保持原样——正是 doctor 要报告的状态。
        std::fs::remove_dir_all(&fixture.library_path).unwrap();
        let db_bytes_before = std::fs::read(&fixture.db_file).unwrap();

        let findings = run_doctor_collecting(&fixture.db_file);

        for broken in [&fixture.deployment_path, &fixture.library_path] {
            assert!(
                findings.iter().any(|(category, path)| {
                    category == "broken_deployment" && path == &broken.to_string_lossy()
                }),
                "缺少 {} 的断链 finding",
                broken.to_string_lossy()
            );
        }
        assert_eq!(
            std::fs::read_link(&fixture.deployment_path).unwrap(),
            fixture.library_path
        );
        assert_doctor_left_no_trace(&fixture, &db_bytes_before);
        let _ = std::fs::remove_dir_all(fixture.root);
    }

    #[test]
    fn doctor_reports_removed_deployment_target() {
        let Some(fixture) = doctor_readonly_fixture() else {
            return;
        };
        // 只删启用链接、主副本完好：路径整个消失，扫描按 exists/symlink 过滤收不到它，
        // 必须靠原始登记核验出来。Windows 上目录链接须用 remove_dir，走跨平台删除工具。
        crate::app_core::remove_path(&fixture.deployment_path).unwrap();
        let db_bytes_before = std::fs::read(&fixture.db_file).unwrap();

        let findings = run_doctor_collecting(&fixture.db_file);

        assert!(findings.iter().any(|(category, path)| {
            category == "broken_deployment" && path == &fixture.deployment_path.to_string_lossy()
        }));
        assert!(!findings.iter().any(|(category, path)| {
            category == "broken_deployment" && path == &fixture.library_path.to_string_lossy()
        }));
        assert!(fixture.library_path.join("SKILL.md").is_file());
        assert_doctor_left_no_trace(&fixture, &db_bytes_before);
        let _ = std::fs::remove_dir_all(fixture.root);
    }

    #[test]
    fn readonly_entry_points_leave_no_files_on_first_run() {
        let root = std::env::temp_dir().join(format!(
            "skillmate-doctor-first-run-{}-{}",
            std::process::id(),
            crate::app_core::generate_id()
        ));
        let lock =
            crate::operation_coordinator::acquire_readonly_lock_at(&root.join("operations.lock"))
                .unwrap();
        assert!(lock.is_none());
        let db = crate::database::open_readonly_db_connection_at(&root.join("data.db")).unwrap();
        db.query_row("SELECT COUNT(*) FROM managed_installations", [], |row| {
            row.get::<_, i64>(0)
        })
        .unwrap();
        drop(db);
        assert!(!root.exists(), "首次运行不应在磁盘留下任何文件");
    }
}
