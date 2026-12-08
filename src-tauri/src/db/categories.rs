use sqlx::SqlitePool;

use crate::db::error::AppError;
use crate::db::models::{CategoryInput, ActivityCategory, CATEGORY_TYPES};
use crate::db::validation::{new_id, now_iso, optional_text, require_enum, require_text};

/// 文档要求的默认活动分类（PRD 3.5）。
/// 使用固定 UUID，配合 `INSERT OR IGNORE` 保证重复启动幂等：
/// 不会重复插入，也不会覆盖用户已修改的名称、颜色或归档状态。
pub const DEFAULT_CATEGORIES: [(&str, &str, &str, i64); 6] = [
    ("6f1a1f2c-7d4e-4c1a-9b3e-000000000001", "学习", "learning", 10),
    ("6f1a1f2c-7d4e-4c1a-9b3e-000000000002", "个人项目", "general", 20),
    ("6f1a1f2c-7d4e-4c1a-9b3e-000000000003", "娱乐", "general", 30),
    ("6f1a1f2c-7d4e-4c1a-9b3e-000000000004", "生活", "general", 40),
    ("6f1a1f2c-7d4e-4c1a-9b3e-000000000005", "运动", "general", 50),
    ("6f1a1f2c-7d4e-4c1a-9b3e-000000000006", "其他", "general", 60),
];

const CATEGORY_COLUMNS: &str =
    "id, name, category_type, color, sort_order, is_archived, created_at, updated_at";

/// 初始化默认活动分类。可重复调用。
pub async fn seed_defaults(pool: &SqlitePool) -> Result<(), AppError> {
    let now = now_iso();
    for (id, name, category_type, sort_order) in DEFAULT_CATEGORIES {
        sqlx::query(
            "INSERT OR IGNORE INTO activity_categories \
             (id, name, category_type, color, sort_order, is_archived, created_at, updated_at) \
             VALUES (?, ?, ?, NULL, ?, 0, ?, ?)",
        )
        .bind(id)
        .bind(name)
        .bind(category_type)
        .bind(sort_order)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await
        .map_err(AppError::from_write)?;
    }
    Ok(())
}

pub async fn list(
    pool: &SqlitePool,
    include_archived: bool,
) -> Result<Vec<ActivityCategory>, AppError> {
    let sql = if include_archived {
        format!(
            "SELECT {CATEGORY_COLUMNS} FROM activity_categories \
             ORDER BY sort_order ASC, name ASC"
        )
    } else {
        format!(
            "SELECT {CATEGORY_COLUMNS} FROM activity_categories \
             WHERE is_archived = 0 ORDER BY sort_order ASC, name ASC"
        )
    };

    sqlx::query_as::<_, ActivityCategory>(&sql)
        .fetch_all(pool)
        .await
        .map_err(AppError::from)
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<ActivityCategory, AppError> {
    sqlx::query_as::<_, ActivityCategory>(&format!(
        "SELECT {CATEGORY_COLUMNS} FROM activity_categories WHERE id = ?"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound("活动分类"))
}

pub async fn create(
    pool: &SqlitePool,
    input: CategoryInput,
) -> Result<ActivityCategory, AppError> {
    let name = require_text(&input.name, "分类名称")?;
    require_enum(&input.category_type, &CATEGORY_TYPES, "分类类型")?;

    let id = new_id();
    let now = now_iso();

    sqlx::query(
        "INSERT INTO activity_categories \
         (id, name, category_type, color, sort_order, is_archived, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, 0, ?, ?)",
    )
    .bind(&id)
    .bind(&name)
    .bind(&input.category_type)
    .bind(optional_text(input.color.as_deref()))
    .bind(input.sort_order.unwrap_or(0))
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    get(pool, &id).await
}

pub async fn update(
    pool: &SqlitePool,
    id: &str,
    input: CategoryInput,
) -> Result<ActivityCategory, AppError> {
    let name = require_text(&input.name, "分类名称")?;
    require_enum(&input.category_type, &CATEGORY_TYPES, "分类类型")?;

    let result = sqlx::query(
        "UPDATE activity_categories \
         SET name = ?, category_type = ?, color = ?, sort_order = ?, updated_at = ? \
         WHERE id = ?",
    )
    .bind(&name)
    .bind(&input.category_type)
    .bind(optional_text(input.color.as_deref()))
    .bind(input.sort_order.unwrap_or(0))
    .bind(now_iso())
    .bind(id)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("活动分类"));
    }

    get(pool, id).await
}

/// 分类被历史记录引用时优先归档，不直接删除（架构第 4 章）。
pub async fn archive(pool: &SqlitePool, id: &str) -> Result<ActivityCategory, AppError> {
    let result = sqlx::query(
        "UPDATE activity_categories SET is_archived = 1, updated_at = ? WHERE id = ?",
    )
    .bind(now_iso())
    .bind(id)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("活动分类"));
    }

    get(pool, id).await
}
