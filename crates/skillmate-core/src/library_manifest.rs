use crate::app_core::{atomic_write, expand_path};
use crate::database::{database_path_key, PathColumn};
use crate::operation_coordinator::run_exclusive_operation;
use crate::operation_plan::{operation_plan_token, verify_operation_plan};
use crate::organization_commands::{get_all_tags_from_db, get_scenarios_from_db};
use crate::runtime::{lock_app_db, AppState};
use crate::skill_inventory::scan_all_assistants;
use crate::skill_library::scan_unassigned_library_skills;
use crate::{AIAssistant, Scenario, Skill, Tag};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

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

#[derive(Debug, Serialize, Deserialize)]
pub struct LibraryExport {
    pub version: u32,
    pub exported_at: String,
    pub tags: Vec<Tag>,
    pub scenarios: Vec<Scenario>,
    pub skills: Vec<LibrarySkillRecord>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LibrarySkillRecord {
    pub name: String,
    pub path: String,
    pub assistant: String,
    pub source_type: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ImportPreview {
    pub replace_existing: bool,
    pub tags_to_add: usize,
    pub tags_to_replace: usize,
    pub scenarios_to_add: usize,
    pub scenarios_to_replace: usize,
    pub skill_tag_writes: usize,
    pub existing_tags_to_remove: usize,
    pub existing_scenarios_to_remove: usize,
    pub existing_skill_tag_mappings_to_remove: usize,
    pub plan_token: String,
}

pub fn build_library_export(
    tags: Vec<Tag>,
    scenarios: Vec<Scenario>,
    assistants: Vec<AIAssistant>,
    library_skills: Vec<Skill>,
) -> LibraryExport {
    let mut skills = Vec::new();
    let mut exported_paths = HashSet::new();
    for assistant in assistants {
        for skill in assistant.skills {
            let path = if skill.inventory.source_type == "deployment" {
                skill
                    .origin
                    .symlink_source
                    .clone()
                    .unwrap_or_else(|| skill.inventory.path.clone())
            } else {
                skill.inventory.path.clone()
            };
            if !exported_paths.insert(path.clone()) {
                continue;
            }
            skills.push(LibrarySkillRecord {
                name: skill.inventory.name,
                path,
                assistant: assistant.name.clone(),
                source_type: skill.inventory.source_type,
                tags: skill.inventory.tags,
            });
        }
    }
    for skill in library_skills {
        if !exported_paths.insert(skill.inventory.path.clone()) {
            continue;
        }
        skills.push(LibrarySkillRecord {
            name: skill.inventory.name,
            path: skill.inventory.path,
            assistant: "SkillMate".to_string(),
            source_type: skill.inventory.source_type,
            tags: skill.inventory.tags,
        });
    }

    LibraryExport {
        version: 1,
        exported_at: chrono::Utc::now().to_rfc3339(),
        tags,
        scenarios,
        skills,
    }
}

pub fn merge_imported_library(
    db: &Connection,
    export: LibraryExport,
    replace_existing: bool,
) -> Result<(usize, usize), String> {
    let transaction = db
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    let mut tag_count = 0usize;
    let mut scenario_count = 0usize;

    if replace_existing {
        transaction
            .execute("DELETE FROM skill_tags", [])
            .map_err(|e| e.to_string())?;
        transaction
            .execute("DELETE FROM scenarios", [])
            .map_err(|e| e.to_string())?;
        transaction
            .execute("DELETE FROM tags", [])
            .map_err(|e| e.to_string())?;
    }

    for tag in export.tags {
        transaction
            .execute(
                "INSERT OR REPLACE INTO tags (id, name, color) VALUES (?, ?, ?)",
                params![tag.id, tag.name, tag.color],
            )
            .map_err(|e| e.to_string())?;
        tag_count += 1;
    }

    for scenario in export.scenarios {
        let skill_ids_json =
            serde_json::to_string(&scenario.skill_ids).map_err(|error| error.to_string())?;
        transaction.execute(
            "INSERT OR REPLACE INTO scenarios (id, name, description, skill_ids, skill_ids_json, created_at) VALUES (?, ?, ?, '', ?, ?)",
            params![scenario.id, scenario.name, scenario.description, skill_ids_json, scenario.created_at],
        )
        .map_err(|e| e.to_string())?;
        scenario_count += 1;
    }

    for skill in export.skills {
        if !skill.tags.is_empty() {
            let tags_json =
                serde_json::to_string(&skill.tags).map_err(|error| error.to_string())?;
            let skill_path =
                database_path_key(&transaction, PathColumn::SkillTags, Path::new(&skill.path))?;
            transaction.execute(
                "INSERT OR REPLACE INTO skill_tags (skill_path, tags, tags_json) VALUES (?, '', ?)",
                params![skill_path, tags_json],
            )
            .map_err(|e| e.to_string())?;
        }
    }

    transaction.commit().map_err(|error| error.to_string())?;
    Ok((tag_count, scenario_count))
}

pub fn preview_imported_library(
    db: &Connection,
    export: &LibraryExport,
    replace_existing: bool,
) -> Result<ImportPreview, String> {
    let mut tags_to_add = 0usize;
    let mut tags_to_replace = 0usize;
    let mut scenarios_to_add = 0usize;
    let mut scenarios_to_replace = 0usize;

    for tag in &export.tags {
        let exists = db
            .query_row(
                "SELECT 1 FROM tags WHERE id = ? LIMIT 1",
                params![tag.id],
                |_| Ok(()),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .is_some();
        if exists {
            tags_to_replace += 1;
        } else {
            tags_to_add += 1;
        }
    }

    for scenario in &export.scenarios {
        let exists = db
            .query_row(
                "SELECT 1 FROM scenarios WHERE id = ? LIMIT 1",
                params![scenario.id],
                |_| Ok(()),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .is_some();
        if exists {
            scenarios_to_replace += 1;
        } else {
            scenarios_to_add += 1;
        }
    }

    let mut preview = ImportPreview {
        replace_existing,
        tags_to_add,
        tags_to_replace,
        scenarios_to_add,
        scenarios_to_replace,
        skill_tag_writes: export
            .skills
            .iter()
            .filter(|skill| !skill.tags.is_empty())
            .count(),
        existing_tags_to_remove: if replace_existing {
            count_rows(db, "tags")?
        } else {
            0
        },
        existing_scenarios_to_remove: if replace_existing {
            count_rows(db, "scenarios")?
        } else {
            0
        },
        existing_skill_tag_mappings_to_remove: if replace_existing {
            count_rows(db, "skill_tags")?
        } else {
            0
        },
        plan_token: String::new(),
    };
    preview.plan_token = operation_plan_token("library-import", &(export, &preview))?;
    Ok(preview)
}

pub fn read_library_export(path: String) -> Result<LibraryExport, String> {
    let source_path = expand_path(path.trim());
    if !source_path.exists() {
        return Err("导入文件不存在".to_string());
    }
    let content = fs::read_to_string(&source_path).map_err(|e| e.to_string())?;
    let export: LibraryExport =
        serde_json::from_str(&content).map_err(|e| format!("导入文件格式错误: {}", e))?;
    if export.version != 1 {
        return Err(format!("不支持的导入版本: {}", export.version));
    }
    Ok(export)
}

pub fn count_rows(db: &Connection, table: &str) -> Result<usize, String> {
    let count = db
        .query_row(&format!("SELECT COUNT(*) FROM {}", table), [], |row| {
            row.get::<_, i64>(0)
        })
        .map_err(|e| e.to_string())?;
    row_count_to_usize(count)
}

fn row_count_to_usize(count: i64) -> Result<usize, String> {
    usize::try_from(count).map_err(|_| format!("数据库返回了无效的行数: {}", count))
}

pub fn write_library_export(path: String, export: &LibraryExport) -> Result<String, String> {
    let target_path = expand_path(path.trim());
    if target_path.to_string_lossy().trim().is_empty() {
        return Err("导出文件路径不能为空".to_string());
    }
    let payload = serde_json::to_string_pretty(export).map_err(|e| e.to_string())?;
    atomic_write(&target_path, payload.as_bytes())?;
    Ok(format!("已导出到 {}", target_path.to_string_lossy()))
}

#[cfg(test)]
mod tests {
    use super::{count_rows, row_count_to_usize};
    use rusqlite::Connection;

    #[test]
    fn count_rows_uses_a_checked_platform_size_conversion() {
        let db = Connection::open_in_memory().expect("应当创建内存数据库");
        db.execute("CREATE TABLE entries (id INTEGER PRIMARY KEY)", [])
            .expect("应当创建测试表");
        db.execute("INSERT INTO entries DEFAULT VALUES", [])
            .expect("应当写入测试数据");

        assert_eq!(count_rows(&db, "entries"), Ok(1));
        assert_eq!(
            row_count_to_usize(-1),
            Err("数据库返回了无效的行数: -1".to_string())
        );
    }
}
