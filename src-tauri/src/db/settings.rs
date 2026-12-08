use sqlx::SqlitePool;

use crate::db::error::AppError;
use crate::db::models::SettingEntry;
use crate::db::validation::{now_iso, require_text};

const SETTING_COLUMNS: &str = "key, value, updated_at";

pub async fn get(pool: &SqlitePool, key: &str) -> Result<Option<SettingEntry>, AppError> {
    sqlx::query_as::<_, SettingEntry>(&format!(
        "SELECT {SETTING_COLUMNS} FROM app_settings WHERE key = ?"
    ))
    .bind(key)
    .fetch_optional(pool)
    .await
    .map_err(AppError::from)
}

pub async fn get_value(pool: &SqlitePool, key: &str) -> Result<Option<String>, AppError> {
    sqlx::query_scalar::<_, String>("SELECT value FROM app_settings WHERE key = ?")
        .bind(key)
        .fetch_optional(pool)
        .await
        .map_err(AppError::from)
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<SettingEntry>, AppError> {
    sqlx::query_as::<_, SettingEntry>(&format!(
        "SELECT {SETTING_COLUMNS} FROM app_settings ORDER BY key ASC"
    ))
    .fetch_all(pool)
    .await
    .map_err(AppError::from)
}

/// 写入或更新一个设置项。
pub async fn set(pool: &SqlitePool, key: &str, value: &str) -> Result<SettingEntry, AppError> {
    let key = require_text(key, "设置键")?;

    sqlx::query(
        "INSERT INTO app_settings (key, value, updated_at) VALUES (?, ?, ?) \
         ON CONFLICT (key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
    )
    .bind(&key)
    .bind(value)
    .bind(now_iso())
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    get(pool, &key)
        .await?
        .ok_or(AppError::NotFound("设置项"))
}

pub async fn delete(pool: &SqlitePool, key: &str) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM app_settings WHERE key = ?")
        .bind(key)
        .execute(pool)
        .await
        .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("设置项"));
    }

    Ok(())
}
