use crate::database::{database_initialization_message, open_db_connection};
use crate::operation_coordinator::{initialize_managed_database, run_exclusive_operation};
use crate::skill_trash::{restore_or_purge_abandoned_trash, SkillTrash};
use rusqlite::Connection;
use std::sync::{Mutex, MutexGuard, OnceLock};

// 初始化本身也要取得操作锁，因此必须在进入正常操作的临界区之前完成。
/// 初始化数据库并恢复未完成的事务。只读诊断应直接调用 `doctor()`。
pub fn ensure_database() -> Result<(), String> {
    static STARTUP: OnceLock<Result<(), String>> = OnceLock::new();
    STARTUP
        .get_or_init(|| {
            let (_, report) = initialize_managed_database()
                .map_err(|error| database_initialization_message(&error))?;
            if report.recovered_transactions > 0 {
                eprintln!(
                    "已恢复 {} 个未完成的文件事务",
                    report.recovered_transactions
                );
            }
            for warning in report.warnings {
                eprintln!("{warning}");
            }
            Ok(())
        })
        .clone()
}

pub struct AppState {
    db: Result<Mutex<Connection>, String>,
    trash: Result<Mutex<SkillTrash>, String>,
}

impl AppState {
    /// 严格启动，数据库或撤销暂存区不可用时向调用方返回原因。
    pub fn open() -> Result<Self, String> {
        let state = Self::load();
        state.check_ready()?;
        Ok(state)
    }

    /// 返回启动时记录的错误，供桌面端显示受限原因。
    pub fn check_ready(&self) -> Result<(), String> {
        self.db.as_ref().map_err(Clone::clone)?;
        self.trash.as_ref().map_err(Clone::clone)?;
        Ok(())
    }

    /// 桌面端允许受限启动，受影响的操作仍会返回原始错误。
    pub fn initialize() -> Self {
        let state = Self::load();
        if let Err(error) = &state.trash {
            eprintln!("{error}");
        }
        state
    }

    fn load() -> Self {
        let db = ensure_database()
            .and_then(|()| open_db_connection())
            .map(Mutex::new);
        let trash = match &db {
            Err(error) => Err(error.clone()),
            Ok(_) => run_exclusive_operation(|db| {
                let (trash, _) = restore_or_purge_abandoned_trash(db)?;
                if let Err(error) = crate::skill_snapshot::sweep_orphans(db) {
                    eprintln!("清理更新快照失败: {error}");
                }
                Ok(Mutex::new(trash))
            })
            .map_err(|error| format!("恢复可撤销暂存区失败: {error}")),
        };
        Self { db, trash }
    }

    pub(crate) fn lock_trash(&self) -> Result<MutexGuard<'_, SkillTrash>, String> {
        self.trash
            .as_ref()
            .map_err(Clone::clone)?
            .lock()
            .map_err(|_| "撤销暂存区已锁定，请重启应用后重试".to_string())
    }
}

pub(crate) fn lock_app_db(state: &AppState) -> Result<MutexGuard<'_, Connection>, String> {
    state
        .db
        .as_ref()
        .map_err(Clone::clone)?
        .lock()
        .map_err(|_| "数据库连接已中毒，请重启应用后重试".to_string())
}
