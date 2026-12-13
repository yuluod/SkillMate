use serde::{Deserialize, Serialize};

/// 受管 Skill 的领域描述:归属助手、来源、目标与固定引用。
///
/// 该类型是 manifest、profile 与受管注册表共用的货币类型。
/// 字段名即 TOML/JSON 持久化格式,变更需保持向后兼容。
#[derive(Debug, Serialize, Deserialize, Clone, Default, PartialEq, Eq)]
pub struct SkillDescriptor {
    pub assistant: String,
    pub source: String,
    pub source_kind: String,
    pub target_name: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub install_mode: Option<String>,
    #[serde(default)]
    pub project_path: Option<String>,
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub subdir: Option<String>,
    #[serde(default)]
    pub resolved_ref: Option<String>,
    #[serde(default)]
    pub content_hash: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SkillInventoryFields {
    pub id: String,
    pub name: String,
    pub path: String,
    pub skill_type: String,
    pub source: String,
    pub source_type: String,
    pub content_source: String,
    pub manager: String,
    pub update_strategy: String,
    pub size: String,
    pub modified: String,
    pub tags: Vec<String>,
    pub description: String,
    pub readme: String,
    pub version: String,
    pub content_hash: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SkillOriginFields {
    pub upstream_url: String,
    pub has_update: bool,
    pub origin_kind: String,
    pub origin_locator: String,
    pub resolved_locator: String,
    pub tracking_ref: String,
    pub installed_ref: String,
    pub latest_ref: String,
    pub sync_state: String,
    pub sync_message: String,
    pub lag_count: u32,
    pub last_probe_at: Option<i64>,
    pub last_sync_at: Option<i64>,
    pub managed_by_app: bool,
    pub can_check: bool,
    pub can_sync: bool,
    pub symlink_source: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SkillStructureFields {
    pub structure_status: String,
    pub structure_features: Vec<String>,
    pub structure_warnings: Vec<String>,
    pub manifest_title: Option<String>,
    pub manifest_description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Skill {
    #[serde(flatten)]
    pub inventory: SkillInventoryFields,
    #[serde(flatten)]
    pub origin: SkillOriginFields,
    #[serde(flatten)]
    pub structure: SkillStructureFields,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProjectSkillTargetPreview {
    pub assistant: String,
    pub target_path: String,
    pub exists: bool,
    pub recommended: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SkillScanDiagnostic {
    pub path: String,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AIAssistant {
    pub name: String,
    pub path: String,
    pub paths: Vec<String>,
    pub ai_type: String,
    pub icon: String,
    pub skills: Vec<Skill>,
    pub diagnostics: Vec<SkillScanDiagnostic>,
    pub exists: bool,
    pub supports_project_skills: bool,
}
