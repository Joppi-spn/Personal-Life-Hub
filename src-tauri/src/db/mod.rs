pub mod categories;
pub mod dashboard;
pub mod error;
pub mod learning;
pub mod models;
pub mod projects;
pub mod recurrence;
pub mod reminders;
pub mod settings;
pub mod stats;
pub mod tasks;
pub mod timer;
pub mod timer_service;
pub mod validation;

pub use error::AppError;

use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous,
};
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// 数据库迁移在编译期嵌入二进制，运行时不依赖项目源码目录。
static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

/// 应用运行期持有的数据库句柄。
pub struct Db {
    pool: SqlitePool,
    path: PathBuf,
}

impl Db {
    /// 打开（必要时创建）数据库，执行迁移并确保默认活动分类存在。
    ///
    /// 测试与应用共用该入口，测试时传入临时文件路径即可。
    pub async fn connect(path: impl AsRef<Path>) -> Result<Self, AppError> {
        let path = path.as_ref().to_path_buf();

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                eprintln!("[db] 创建数据库目录失败（{}）：{error}", parent.display());
                AppError::Database
            })?;
        }

        // 架构 13.3：启用外键、busy timeout、WAL 与单库共享连接池。
        let options = SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(5))
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal);

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .acquire_timeout(Duration::from_secs(5))
            .connect_with(options)
            .await?;

        MIGRATOR.run(&pool).await.map_err(|error| {
            eprintln!("[db] 数据库迁移失败：{error}");
            AppError::Database
        })?;

        categories::seed_defaults(&pool).await?;

        Ok(Self { pool, path })
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub async fn close(self) {
        self.pool.close().await;
    }
}

/// 数据库固定保存在用户本地应用数据目录（架构第 14 章）：
/// `%LOCALAPPDATA%/<应用标识>/data/personal_life_hub.db`。
pub fn database_path(app: &AppHandle) -> Result<PathBuf, AppError> {
    let app_data_dir = app.path().app_local_data_dir().map_err(|error| {
        eprintln!("[db] 无法获取应用数据目录：{error}");
        AppError::Database
    })?;

    Ok(app_data_dir.join("data").join("personal_life_hub.db"))
}

/// 应用启动时初始化数据库。
pub async fn init(app: &AppHandle) -> Result<Db, AppError> {
    let path = database_path(app)?;
    Db::connect(&path).await
}
