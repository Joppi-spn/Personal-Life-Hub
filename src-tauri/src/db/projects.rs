use sqlx::SqlitePool;

use crate::db::error::AppError;
use crate::db::models::{
    Project, ProjectCreateInput, ProjectPhase, ProjectPhaseInput, ProjectPhaseUpdateInput,
    ProjectUpdateInput, DEFAULT_PROJECT_PHASES, PROJECT_PHASE_STATUSES, PROJECT_STATUSES,
};
use crate::db::validation::{new_id, now_iso, optional_text, require_enum, require_text};

const PROJECT_COLUMNS: &str = "id, name, description, status, created_at, updated_at";

const PHASE_COLUMNS: &str = "id, project_id, name, description, sort_order, status, \
                             started_at, completed_at, created_at, updated_at";

// ---------------------------------------------------------------------------
// 项目
// ---------------------------------------------------------------------------

pub async fn create(pool: &SqlitePool, input: ProjectCreateInput) -> Result<Project, AppError> {
    let name = require_text(&input.name, "项目名称")?;
    let id = new_id();
    let now = now_iso();

    // 项目与通用阶段模板在同一事务中写入：任一失败都不留下半个项目。
    let mut transaction = pool.begin().await?;

    sqlx::query(
        "INSERT INTO projects (id, name, description, status, created_at, updated_at) \
         VALUES (?, ?, ?, 'active', ?, ?)",
    )
    .bind(&id)
    .bind(&name)
    .bind(optional_text(input.description.as_deref()))
    .bind(&now)
    .bind(&now)
    .execute(&mut *transaction)
    .await
    .map_err(AppError::from_write)?;

    for (index, phase_name) in DEFAULT_PROJECT_PHASES.iter().enumerate() {
        sqlx::query(
            "INSERT INTO project_phases \
             (id, project_id, name, description, sort_order, status, started_at, completed_at, \
              created_at, updated_at) \
             VALUES (?, ?, ?, NULL, ?, 'todo', NULL, NULL, ?, ?)",
        )
        .bind(new_id())
        .bind(&id)
        .bind(phase_name)
        .bind((index as i64 + 1) * 10)
        .bind(&now)
        .bind(&now)
        .execute(&mut *transaction)
        .await
        .map_err(AppError::from_write)?;
    }

    transaction.commit().await?;

    get(pool, &id).await
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Project, AppError> {
    sqlx::query_as::<_, Project>(&format!(
        "SELECT {PROJECT_COLUMNS} FROM projects WHERE id = ?"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound("项目"))
}

pub async fn list(pool: &SqlitePool, status: Option<&str>) -> Result<Vec<Project>, AppError> {
    if let Some(status) = status {
        require_enum(status, &PROJECT_STATUSES, "项目状态")?;
        return sqlx::query_as::<_, Project>(&format!(
            "SELECT {PROJECT_COLUMNS} FROM projects WHERE status = ? ORDER BY created_at ASC"
        ))
        .bind(status)
        .fetch_all(pool)
        .await
        .map_err(AppError::from);
    }

    sqlx::query_as::<_, Project>(&format!(
        "SELECT {PROJECT_COLUMNS} FROM projects ORDER BY created_at ASC"
    ))
    .fetch_all(pool)
    .await
    .map_err(AppError::from)
}

pub async fn update(
    pool: &SqlitePool,
    id: &str,
    input: ProjectUpdateInput,
) -> Result<Project, AppError> {
    let name = require_text(&input.name, "项目名称")?;
    require_enum(&input.status, &PROJECT_STATUSES, "项目状态")?;

    let result = sqlx::query(
        "UPDATE projects SET name = ?, description = ?, status = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&name)
    .bind(optional_text(input.description.as_deref()))
    .bind(&input.status)
    .bind(now_iso())
    .bind(id)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("项目"));
    }

    get(pool, id).await
}

/// 项目优先归档，不直接删除历史引用数据。
pub async fn archive(pool: &SqlitePool, id: &str) -> Result<Project, AppError> {
    let result =
        sqlx::query("UPDATE projects SET status = 'archived', updated_at = ? WHERE id = ?")
            .bind(now_iso())
            .bind(id)
            .execute(pool)
            .await
            .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("项目"));
    }

    get(pool, id).await
}

// ---------------------------------------------------------------------------
// 项目阶段
// ---------------------------------------------------------------------------

pub async fn create_phase(
    pool: &SqlitePool,
    input: ProjectPhaseInput,
) -> Result<ProjectPhase, AppError> {
    let name = require_text(&input.name, "阶段名称")?;

    // 项目不存在时给出明确错误，而不是依赖外键报错。
    let project_exists: Option<String> = sqlx::query_scalar("SELECT id FROM projects WHERE id = ?")
        .bind(&input.project_id)
        .fetch_optional(pool)
        .await?;
    if project_exists.is_none() {
        return Err(AppError::NotFound("项目"));
    }

    let sort_order = match input.sort_order {
        Some(sort_order) => sort_order,
        None => next_phase_sort_order(pool, &input.project_id).await?,
    };

    let id = new_id();
    let now = now_iso();

    sqlx::query(
        "INSERT INTO project_phases \
         (id, project_id, name, description, sort_order, status, started_at, completed_at, \
          created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, 'todo', NULL, NULL, ?, ?)",
    )
    .bind(&id)
    .bind(&input.project_id)
    .bind(&name)
    .bind(optional_text(input.description.as_deref()))
    .bind(sort_order)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    get_phase(pool, &id).await
}

async fn next_phase_sort_order(pool: &SqlitePool, project_id: &str) -> Result<i64, AppError> {
    let max_order: Option<i64> =
        sqlx::query_scalar("SELECT MAX(sort_order) FROM project_phases WHERE project_id = ?")
            .bind(project_id)
            .fetch_one(pool)
            .await?;

    Ok(max_order.unwrap_or(0) + 10)
}

pub async fn get_phase(pool: &SqlitePool, id: &str) -> Result<ProjectPhase, AppError> {
    sqlx::query_as::<_, ProjectPhase>(&format!(
        "SELECT {PHASE_COLUMNS} FROM project_phases WHERE id = ?"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound("项目阶段"))
}

pub async fn list_phases(
    pool: &SqlitePool,
    project_id: &str,
) -> Result<Vec<ProjectPhase>, AppError> {
    sqlx::query_as::<_, ProjectPhase>(&format!(
        "SELECT {PHASE_COLUMNS} FROM project_phases \
         WHERE project_id = ? ORDER BY sort_order ASC, created_at ASC"
    ))
    .bind(project_id)
    .fetch_all(pool)
    .await
    .map_err(AppError::from)
}

pub async fn update_phase(
    pool: &SqlitePool,
    id: &str,
    input: ProjectPhaseUpdateInput,
) -> Result<ProjectPhase, AppError> {
    let name = require_text(&input.name, "阶段名称")?;
    require_enum(&input.status, &PROJECT_PHASE_STATUSES, "阶段状态")?;

    if let Some(started_at) = input.started_at.as_deref() {
        crate::db::validation::validate_time_range(started_at, input.completed_at.as_deref())?;
    }

    let result = sqlx::query(
        "UPDATE project_phases \
         SET name = ?, description = ?, status = ?, started_at = ?, completed_at = ?, \
             updated_at = ? \
         WHERE id = ?",
    )
    .bind(&name)
    .bind(optional_text(input.description.as_deref()))
    .bind(&input.status)
    .bind(optional_text(input.started_at.as_deref()))
    .bind(optional_text(input.completed_at.as_deref()))
    .bind(now_iso())
    .bind(id)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("项目阶段"));
    }

    get_phase(pool, id).await
}

pub async fn delete_phase(pool: &SqlitePool, id: &str) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM project_phases WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("项目阶段"));
    }

    Ok(())
}

/// 按给定顺序重排项目阶段，整体在一个事务中完成。
pub async fn reorder_phases(
    pool: &SqlitePool,
    project_id: &str,
    ordered_ids: &[String],
) -> Result<Vec<ProjectPhase>, AppError> {
    let mut transaction = pool.begin().await?;

    for (index, phase_id) in ordered_ids.iter().enumerate() {
        let result = sqlx::query(
            "UPDATE project_phases SET sort_order = ?, updated_at = ? \
             WHERE id = ? AND project_id = ?",
        )
        .bind((index as i64 + 1) * 10)
        .bind(now_iso())
        .bind(phase_id)
        .bind(project_id)
        .execute(&mut *transaction)
        .await
        .map_err(AppError::from_write)?;

        if result.rows_affected() == 0 {
            return Err(AppError::NotFound("项目阶段"));
        }
    }

    transaction.commit().await?;
    list_phases(pool, project_id).await
}
