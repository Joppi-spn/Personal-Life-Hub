use sqlx::SqlitePool;

use crate::db::error::AppError;
use crate::db::models::{
    TimeSegment, TimeSegmentInput, TimeSession, TimeSessionInput, SEGMENT_TYPES,
    SESSION_STATUSES,
};
use crate::db::validation::{
    new_id, now_iso, optional_text, require_enum, require_text, validate_links,
    validate_time_range,
};

const SESSION_COLUMNS: &str =
    "id, title, task_id, category_id, learning_topic_id, project_id, project_phase_id, status, \
     started_at, ended_at, recovery_detected_at, created_at, updated_at";

const SEGMENT_COLUMNS: &str =
    "id, session_id, segment_type, started_at, ended_at, pause_reason, is_provisional";

// ---------------------------------------------------------------------------
// TimeSession 基础数据访问（状态机由 T08 的计时服务实现）
// ---------------------------------------------------------------------------

pub async fn create_session(
    pool: &SqlitePool,
    input: TimeSessionInput,
) -> Result<TimeSession, AppError> {
    let title = require_text(&input.title, "计时标题")?;
    let started_at = optional_text(input.started_at.as_deref()).unwrap_or_else(now_iso);
    validate_time_range(&started_at, None)?;

    validate_links(
        pool,
        Some(&input.category_id),
        input.learning_topic_id.as_deref(),
        input.project_id.as_deref(),
        input.project_phase_id.as_deref(),
    )
    .await?;

    let id = new_id();
    let now = now_iso();

    sqlx::query(
        "INSERT INTO time_sessions \
         (id, title, task_id, category_id, learning_topic_id, project_id, project_phase_id, \
          status, started_at, ended_at, recovery_detected_at, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, 'running', ?, NULL, NULL, ?, ?)",
    )
    .bind(&id)
    .bind(&title)
    .bind(optional_text(input.task_id.as_deref()))
    .bind(&input.category_id)
    .bind(optional_text(input.learning_topic_id.as_deref()))
    .bind(optional_text(input.project_id.as_deref()))
    .bind(optional_text(input.project_phase_id.as_deref()))
    .bind(&started_at)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .map_err(|error| {
        // 全局最多一个 running Session（架构 6.3）
        if let sqlx::Error::Database(ref database_error) = error {
            if database_error.is_unique_violation() {
                return AppError::TimerAlreadyRunning;
            }
        }
        AppError::from_write(error)
    })?;

    get_session(pool, &id).await
}

pub async fn get_session(pool: &SqlitePool, id: &str) -> Result<TimeSession, AppError> {
    sqlx::query_as::<_, TimeSession>(&format!(
        "SELECT {SESSION_COLUMNS} FROM time_sessions WHERE id = ?"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::TimerNotFound)
}

pub async fn list_sessions(
    pool: &SqlitePool,
    status: Option<&str>,
) -> Result<Vec<TimeSession>, AppError> {
    if let Some(status) = status {
        require_enum(status, &SESSION_STATUSES, "计时状态")?;
        return sqlx::query_as::<_, TimeSession>(&format!(
            "SELECT {SESSION_COLUMNS} FROM time_sessions \
             WHERE status = ? ORDER BY started_at DESC"
        ))
        .bind(status)
        .fetch_all(pool)
        .await
        .map_err(AppError::from);
    }

    sqlx::query_as::<_, TimeSession>(&format!(
        "SELECT {SESSION_COLUMNS} FROM time_sessions ORDER BY started_at DESC"
    ))
    .fetch_all(pool)
    .await
    .map_err(AppError::from)
}

/// 基础状态更新。完整的状态流转规则在 T08 计时服务中实现，
/// 这里只保证字段与时间范围一致。
pub async fn update_session_status(
    pool: &SqlitePool,
    id: &str,
    status: &str,
    ended_at: Option<&str>,
) -> Result<TimeSession, AppError> {
    require_enum(status, &SESSION_STATUSES, "计时状态")?;

    let session = get_session(pool, id).await?;
    let ended_at = optional_text(ended_at);
    validate_time_range(&session.started_at, ended_at.as_deref())?;

    let result = sqlx::query("UPDATE time_sessions SET status = ?, ended_at = ?, updated_at = ? WHERE id = ?")
        .bind(status)
        .bind(ended_at)
        .bind(now_iso())
        .bind(id)
        .execute(pool)
        .await
        .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::TimerNotFound);
    }

    get_session(pool, id).await
}

pub async fn delete_session(pool: &SqlitePool, id: &str) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM time_sessions WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::TimerNotFound);
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// TimeSegment 基础数据访问
// ---------------------------------------------------------------------------

pub async fn create_segment(
    pool: &SqlitePool,
    input: TimeSegmentInput,
) -> Result<TimeSegment, AppError> {
    require_enum(&input.segment_type, &SEGMENT_TYPES, "时间片段类型")?;
    let started_at = optional_text(input.started_at.as_deref()).unwrap_or_else(now_iso);
    validate_time_range(&started_at, None)?;

    let id = new_id();

    sqlx::query(
        "INSERT INTO time_segments \
         (id, session_id, segment_type, started_at, ended_at, pause_reason, is_provisional) \
         VALUES (?, ?, ?, ?, NULL, ?, ?)",
    )
    .bind(&id)
    .bind(&input.session_id)
    .bind(&input.segment_type)
    .bind(&started_at)
    .bind(optional_text(input.pause_reason.as_deref()))
    .bind(input.is_provisional.unwrap_or(false))
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    get_segment(pool, &id).await
}

pub async fn get_segment(pool: &SqlitePool, id: &str) -> Result<TimeSegment, AppError> {
    sqlx::query_as::<_, TimeSegment>(&format!(
        "SELECT {SEGMENT_COLUMNS} FROM time_segments WHERE id = ?"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound("时间片段"))
}

pub async fn list_segments(
    pool: &SqlitePool,
    session_id: &str,
) -> Result<Vec<TimeSegment>, AppError> {
    sqlx::query_as::<_, TimeSegment>(&format!(
        "SELECT {SEGMENT_COLUMNS} FROM time_segments \
         WHERE session_id = ? ORDER BY started_at ASC"
    ))
    .bind(session_id)
    .fetch_all(pool)
    .await
    .map_err(AppError::from)
}

pub async fn end_segment(
    pool: &SqlitePool,
    id: &str,
    ended_at: &str,
) -> Result<TimeSegment, AppError> {
    let segment = get_segment(pool, id).await?;
    validate_time_range(&segment.started_at, Some(ended_at))?;

    let result = sqlx::query("UPDATE time_segments SET ended_at = ? WHERE id = ?")
        .bind(ended_at)
        .bind(id)
        .execute(pool)
        .await
        .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("时间片段"));
    }

    get_segment(pool, id).await
}

pub async fn delete_segment(pool: &SqlitePool, id: &str) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM time_segments WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("时间片段"));
    }

    Ok(())
}
