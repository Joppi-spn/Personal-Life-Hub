use sqlx::{QueryBuilder, Sqlite, SqlitePool};

use crate::db::error::AppError;
use crate::db::models::{Task, TaskCreateInput, TaskListFilter, TaskUpdateInput, TASK_STATUSES};
use crate::db::recurrence;
use crate::db::validation::{
    new_id, now_iso, optional_text, require_enum, require_text, validate_links,
    validate_recurrence_pair, validate_schedule,
};

pub(crate) const TASK_COLUMNS: &str = "id, title, description, status, category_id, learning_topic_id, \
                            project_id, project_phase_id, due_date, scheduled_start_at, \
                            estimated_duration_minutes, recurrence_rule_id, occurrence_date, \
                            sort_order, created_at, updated_at, completed_at";

pub async fn create(pool: &SqlitePool, input: TaskCreateInput) -> Result<Task, AppError> {
    let title = require_text(&input.title, "任务标题")?;
    validate_schedule(
        input.scheduled_start_at.as_deref(),
        input.estimated_duration_minutes,
    )?;
    validate_recurrence_pair(
        input.recurrence_rule_id.as_deref(),
        input.occurrence_date.as_deref(),
    )?;
    validate_links(
        pool,
        input.category_id.as_deref(),
        input.learning_topic_id.as_deref(),
        input.project_id.as_deref(),
        input.project_phase_id.as_deref(),
    )
    .await?;

    let id = new_id();
    let now = now_iso();

    sqlx::query(
        "INSERT INTO tasks \
         (id, title, description, status, category_id, learning_topic_id, project_id, \
          project_phase_id, due_date, scheduled_start_at, estimated_duration_minutes, \
          recurrence_rule_id, occurrence_date, sort_order, created_at, updated_at, completed_at) \
         VALUES (?, ?, ?, 'todo', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, NULL)",
    )
    .bind(&id)
    .bind(&title)
    .bind(optional_text(input.description.as_deref()))
    .bind(optional_text(input.category_id.as_deref()))
    .bind(optional_text(input.learning_topic_id.as_deref()))
    .bind(optional_text(input.project_id.as_deref()))
    .bind(optional_text(input.project_phase_id.as_deref()))
    .bind(optional_text(input.due_date.as_deref()))
    .bind(optional_text(input.scheduled_start_at.as_deref()))
    .bind(input.estimated_duration_minutes)
    .bind(optional_text(input.recurrence_rule_id.as_deref()))
    .bind(optional_text(input.occurrence_date.as_deref()))
    .bind(input.sort_order.unwrap_or(0))
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    get(pool, &id).await
}

/// 批量创建任务：先完成与单条创建完全一致的校验，再在同一事务中写入。
/// 任意一条写入失败都会整体回滚，避免只导入半份日程。
pub async fn create_many(
    pool: &SqlitePool,
    inputs: Vec<TaskCreateInput>,
) -> Result<Vec<Task>, AppError> {
    if inputs.is_empty() {
        return Ok(Vec::new());
    }

    let mut prepared = Vec::with_capacity(inputs.len());
    for input in inputs {
        let title = require_text(&input.title, "任务标题")?;
        validate_schedule(
            input.scheduled_start_at.as_deref(),
            input.estimated_duration_minutes,
        )?;
        validate_recurrence_pair(
            input.recurrence_rule_id.as_deref(),
            input.occurrence_date.as_deref(),
        )?;
        validate_links(
            pool,
            input.category_id.as_deref(),
            input.learning_topic_id.as_deref(),
            input.project_id.as_deref(),
            input.project_phase_id.as_deref(),
        )
        .await?;
        prepared.push((title, input));
    }

    let mut transaction = pool.begin().await?;
    let mut ids = Vec::with_capacity(prepared.len());

    for (title, input) in prepared {
        let id = new_id();
        let now = now_iso();

        sqlx::query(
            "INSERT INTO tasks \
             (id, title, description, status, category_id, learning_topic_id, project_id, \
              project_phase_id, due_date, scheduled_start_at, estimated_duration_minutes, \
              recurrence_rule_id, occurrence_date, sort_order, created_at, updated_at, completed_at) \
             VALUES (?, ?, ?, 'todo', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, NULL)",
        )
        .bind(&id)
        .bind(&title)
        .bind(optional_text(input.description.as_deref()))
        .bind(optional_text(input.category_id.as_deref()))
        .bind(optional_text(input.learning_topic_id.as_deref()))
        .bind(optional_text(input.project_id.as_deref()))
        .bind(optional_text(input.project_phase_id.as_deref()))
        .bind(optional_text(input.due_date.as_deref()))
        .bind(optional_text(input.scheduled_start_at.as_deref()))
        .bind(input.estimated_duration_minutes)
        .bind(optional_text(input.recurrence_rule_id.as_deref()))
        .bind(optional_text(input.occurrence_date.as_deref()))
        .bind(input.sort_order.unwrap_or(0))
        .bind(&now)
        .bind(&now)
        .execute(&mut *transaction)
        .await
        .map_err(AppError::from_write)?;

        ids.push(id);
    }

    transaction.commit().await?;

    let mut created = Vec::with_capacity(ids.len());
    for id in ids {
        created.push(get(pool, &id).await?);
    }

    Ok(created)
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Task, AppError> {
    sqlx::query_as::<_, Task>(&format!("SELECT {TASK_COLUMNS} FROM tasks WHERE id = ?"))
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or(AppError::TaskNotFound)
}

/// 更新任务可编辑字段。状态通过 `set_status` 单独流转，
/// 重复实例字段在 T04 之前保持创建时的快照，不在此处修改。
pub async fn update(
    pool: &SqlitePool,
    id: &str,
    input: TaskUpdateInput,
) -> Result<Task, AppError> {
    let title = require_text(&input.title, "任务标题")?;
    validate_schedule(
        input.scheduled_start_at.as_deref(),
        input.estimated_duration_minutes,
    )?;
    validate_links(
        pool,
        input.category_id.as_deref(),
        input.learning_topic_id.as_deref(),
        input.project_id.as_deref(),
        input.project_phase_id.as_deref(),
    )
    .await?;

    let result = sqlx::query(
        "UPDATE tasks \
         SET title = ?, description = ?, category_id = ?, learning_topic_id = ?, \
             project_id = ?, project_phase_id = ?, due_date = ?, scheduled_start_at = ?, \
             estimated_duration_minutes = ?, sort_order = ?, updated_at = ? \
         WHERE id = ?",
    )
    .bind(&title)
    .bind(optional_text(input.description.as_deref()))
    .bind(optional_text(input.category_id.as_deref()))
    .bind(optional_text(input.learning_topic_id.as_deref()))
    .bind(optional_text(input.project_id.as_deref()))
    .bind(optional_text(input.project_phase_id.as_deref()))
    .bind(optional_text(input.due_date.as_deref()))
    .bind(optional_text(input.scheduled_start_at.as_deref()))
    .bind(input.estimated_duration_minutes)
    .bind(input.sort_order.unwrap_or(0))
    .bind(now_iso())
    .bind(id)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::TaskNotFound);
    }

    get(pool, id).await
}

/// 状态流转。完成或取消任务时，在同一事务内取消尚未触发的提醒（架构 13.2）。
pub async fn set_status(pool: &SqlitePool, id: &str, status: &str) -> Result<Task, AppError> {
    require_enum(status, &TASK_STATUSES, "任务状态")?;

    let now = now_iso();
    let completed_at = if status == "completed" {
        Some(now.clone())
    } else {
        None
    };

    let mut transaction = pool.begin().await?;

    let result = sqlx::query(
        "UPDATE tasks SET status = ?, completed_at = ?, updated_at = ? WHERE id = ?",
    )
    .bind(status)
    .bind(completed_at)
    .bind(&now)
    .bind(id)
    .execute(&mut *transaction)
    .await
    .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        // 事务随 Transaction 释放自动回滚。
        return Err(AppError::TaskNotFound);
    }

    if status == "completed" || status == "cancelled" {
        sqlx::query(
            "UPDATE reminders SET status = 'cancelled' WHERE task_id = ? AND status = 'pending'",
        )
        .bind(id)
        .execute(&mut *transaction)
        .await
        .map_err(AppError::from_write)?;
    }

    transaction.commit().await?;

    get(pool, id).await
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM tasks WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::TaskNotFound);
    }

    Ok(())
}

pub async fn list(pool: &SqlitePool, filter: TaskListFilter) -> Result<Vec<Task>, AppError> {
    if let Some(status) = filter.status.as_deref() {
        require_enum(status, &TASK_STATUSES, "任务状态")?;
    }

    // 架构 10.2：查询某个日期范围时，由 Rust 按需补齐该范围内应出现的重复实例。
    // 页面通过带日期范围的查询触发该逻辑；同一范围重复查询由唯一索引保证幂等。
    if let (Some(from_date), Some(to_date)) =
        (filter.from_date.as_deref(), filter.to_date.as_deref())
    {
        recurrence::ensure_instances(pool, from_date, to_date).await?;
    }

    let mut query = QueryBuilder::<Sqlite>::new(format!(
        "SELECT {TASK_COLUMNS} FROM tasks WHERE 1 = 1"
    ));

    if let Some(status) = filter.status {
        query.push(" AND status = ").push_bind(status);
    }

    if filter.include_completed != Some(true) {
        query.push(" AND status NOT IN ('completed', 'cancelled')");
    }

    if let Some(category_id) = filter.category_id {
        query.push(" AND category_id = ").push_bind(category_id);
    }

    if let Some(project_id) = filter.project_id {
        query.push(" AND project_id = ").push_bind(project_id);
    }

    if let Some(from_date) = filter.from_date {
        query
            .push(" AND COALESCE(due_date, occurrence_date) >= ")
            .push_bind(from_date);
    }

    if let Some(to_date) = filter.to_date {
        query
            .push(" AND COALESCE(due_date, occurrence_date) <= ")
            .push_bind(to_date);
    }

    query.push(
        " ORDER BY COALESCE(scheduled_start_at, due_date, occurrence_date) ASC, \
          sort_order ASC, created_at ASC",
    );

    query
        .build_query_as::<Task>()
        .fetch_all(pool)
        .await
        .map_err(AppError::from)
}
