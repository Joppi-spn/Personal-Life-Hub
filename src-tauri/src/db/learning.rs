use sqlx::SqlitePool;

use crate::db::error::AppError;
use crate::db::models::{
    LearningGoal, LearningGoalInput, LearningGoalUpdateInput, LearningMilestone,
    LearningMilestoneInput, LearningMilestoneUpdateInput, LearningTopic, LearningTopicInput,
    LEARNING_GOAL_STATUSES, LEARNING_MILESTONE_STATUSES,
};
use crate::db::validation::{new_id, now_iso, optional_text, require_enum, require_text};

const TOPIC_COLUMNS: &str = "id, name, color, is_archived, created_at, updated_at";

const GOAL_COLUMNS: &str = "id, learning_topic_id, title, description, start_date, target_date, \
                            status, completed_at, created_at, updated_at";

const MILESTONE_COLUMNS: &str =
    "id, learning_goal_id, title, description, sort_order, status, completed_at";

// ---------------------------------------------------------------------------
// 学习方向
// ---------------------------------------------------------------------------

pub async fn create_topic(
    pool: &SqlitePool,
    input: LearningTopicInput,
) -> Result<LearningTopic, AppError> {
    let name = require_text(&input.name, "学习方向名称")?;
    let id = new_id();
    let now = now_iso();

    sqlx::query(
        "INSERT INTO learning_topics (id, name, color, is_archived, created_at, updated_at) \
         VALUES (?, ?, ?, 0, ?, ?)",
    )
    .bind(&id)
    .bind(&name)
    .bind(optional_text(input.color.as_deref()))
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    get_topic(pool, &id).await
}

pub async fn get_topic(pool: &SqlitePool, id: &str) -> Result<LearningTopic, AppError> {
    sqlx::query_as::<_, LearningTopic>(&format!(
        "SELECT {TOPIC_COLUMNS} FROM learning_topics WHERE id = ?"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound("学习方向"))
}

pub async fn list_topics(
    pool: &SqlitePool,
    include_archived: bool,
) -> Result<Vec<LearningTopic>, AppError> {
    let sql = if include_archived {
        format!("SELECT {TOPIC_COLUMNS} FROM learning_topics ORDER BY name ASC")
    } else {
        format!(
            "SELECT {TOPIC_COLUMNS} FROM learning_topics WHERE is_archived = 0 ORDER BY name ASC"
        )
    };

    sqlx::query_as::<_, LearningTopic>(&sql)
        .fetch_all(pool)
        .await
        .map_err(AppError::from)
}

pub async fn update_topic(
    pool: &SqlitePool,
    id: &str,
    input: LearningTopicInput,
) -> Result<LearningTopic, AppError> {
    let name = require_text(&input.name, "学习方向名称")?;

    let result =
        sqlx::query("UPDATE learning_topics SET name = ?, color = ?, updated_at = ? WHERE id = ?")
            .bind(&name)
            .bind(optional_text(input.color.as_deref()))
            .bind(now_iso())
            .bind(id)
            .execute(pool)
            .await
            .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("学习方向"));
    }

    get_topic(pool, id).await
}

/// 学习方向优先归档，不直接删除历史引用数据。
pub async fn archive_topic(pool: &SqlitePool, id: &str) -> Result<LearningTopic, AppError> {
    let result =
        sqlx::query("UPDATE learning_topics SET is_archived = 1, updated_at = ? WHERE id = ?")
            .bind(now_iso())
            .bind(id)
            .execute(pool)
            .await
            .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("学习方向"));
    }

    get_topic(pool, id).await
}

// ---------------------------------------------------------------------------
// 学习目标
// ---------------------------------------------------------------------------

pub async fn create_goal(
    pool: &SqlitePool,
    input: LearningGoalInput,
) -> Result<LearningGoal, AppError> {
    let title = require_text(&input.title, "学习目标标题")?;

    let topic_exists: Option<String> =
        sqlx::query_scalar("SELECT id FROM learning_topics WHERE id = ?")
            .bind(&input.learning_topic_id)
            .fetch_optional(pool)
            .await?;
    if topic_exists.is_none() {
        return Err(AppError::NotFound("学习方向"));
    }

    let id = new_id();
    let now = now_iso();

    sqlx::query(
        "INSERT INTO learning_goals \
         (id, learning_topic_id, title, description, start_date, target_date, status, \
          completed_at, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, 'not_started', NULL, ?, ?)",
    )
    .bind(&id)
    .bind(&input.learning_topic_id)
    .bind(&title)
    .bind(optional_text(input.description.as_deref()))
    .bind(optional_text(input.start_date.as_deref()))
    .bind(optional_text(input.target_date.as_deref()))
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    get_goal(pool, &id).await
}

pub async fn get_goal(pool: &SqlitePool, id: &str) -> Result<LearningGoal, AppError> {
    sqlx::query_as::<_, LearningGoal>(&format!(
        "SELECT {GOAL_COLUMNS} FROM learning_goals WHERE id = ?"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound("学习目标"))
}

pub async fn list_goals(
    pool: &SqlitePool,
    learning_topic_id: &str,
) -> Result<Vec<LearningGoal>, AppError> {
    sqlx::query_as::<_, LearningGoal>(&format!(
        "SELECT {GOAL_COLUMNS} FROM learning_goals \
         WHERE learning_topic_id = ? ORDER BY created_at ASC"
    ))
    .bind(learning_topic_id)
    .fetch_all(pool)
    .await
    .map_err(AppError::from)
}

pub async fn update_goal(
    pool: &SqlitePool,
    id: &str,
    input: LearningGoalUpdateInput,
) -> Result<LearningGoal, AppError> {
    let title = require_text(&input.title, "学习目标标题")?;
    require_enum(&input.status, &LEARNING_GOAL_STATUSES, "学习目标状态")?;

    let result = sqlx::query(
        "UPDATE learning_goals \
         SET title = ?, description = ?, start_date = ?, target_date = ?, status = ?, \
             completed_at = ?, updated_at = ? \
         WHERE id = ?",
    )
    .bind(&title)
    .bind(optional_text(input.description.as_deref()))
    .bind(optional_text(input.start_date.as_deref()))
    .bind(optional_text(input.target_date.as_deref()))
    .bind(&input.status)
    .bind(optional_text(input.completed_at.as_deref()))
    .bind(now_iso())
    .bind(id)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("学习目标"));
    }

    get_goal(pool, id).await
}

/// 学习目标优先归档，不直接删除历史引用数据。
pub async fn archive_goal(pool: &SqlitePool, id: &str) -> Result<LearningGoal, AppError> {
    let result =
        sqlx::query("UPDATE learning_goals SET status = 'archived', updated_at = ? WHERE id = ?")
            .bind(now_iso())
            .bind(id)
            .execute(pool)
            .await
            .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("学习目标"));
    }

    get_goal(pool, id).await
}

// ---------------------------------------------------------------------------
// 学习里程碑
// ---------------------------------------------------------------------------

pub async fn create_milestone(
    pool: &SqlitePool,
    input: LearningMilestoneInput,
) -> Result<LearningMilestone, AppError> {
    let title = require_text(&input.title, "里程碑标题")?;

    let goal_exists: Option<String> =
        sqlx::query_scalar("SELECT id FROM learning_goals WHERE id = ?")
            .bind(&input.learning_goal_id)
            .fetch_optional(pool)
            .await?;
    if goal_exists.is_none() {
        return Err(AppError::NotFound("学习目标"));
    }

    let sort_order = match input.sort_order {
        Some(sort_order) => sort_order,
        None => {
            let max_order: Option<i64> = sqlx::query_scalar(
                "SELECT MAX(sort_order) FROM learning_milestones WHERE learning_goal_id = ?",
            )
            .bind(&input.learning_goal_id)
            .fetch_one(pool)
            .await?;
            max_order.unwrap_or(0) + 10
        }
    };

    let id = new_id();

    sqlx::query(
        "INSERT INTO learning_milestones \
         (id, learning_goal_id, title, description, sort_order, status, completed_at) \
         VALUES (?, ?, ?, ?, ?, 'todo', NULL)",
    )
    .bind(&id)
    .bind(&input.learning_goal_id)
    .bind(&title)
    .bind(optional_text(input.description.as_deref()))
    .bind(sort_order)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    get_milestone(pool, &id).await
}

pub async fn get_milestone(pool: &SqlitePool, id: &str) -> Result<LearningMilestone, AppError> {
    sqlx::query_as::<_, LearningMilestone>(&format!(
        "SELECT {MILESTONE_COLUMNS} FROM learning_milestones WHERE id = ?"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound("学习里程碑"))
}

pub async fn list_milestones(
    pool: &SqlitePool,
    learning_goal_id: &str,
) -> Result<Vec<LearningMilestone>, AppError> {
    sqlx::query_as::<_, LearningMilestone>(&format!(
        "SELECT {MILESTONE_COLUMNS} FROM learning_milestones \
         WHERE learning_goal_id = ? ORDER BY sort_order ASC"
    ))
    .bind(learning_goal_id)
    .fetch_all(pool)
    .await
    .map_err(AppError::from)
}

pub async fn update_milestone(
    pool: &SqlitePool,
    id: &str,
    input: LearningMilestoneUpdateInput,
) -> Result<LearningMilestone, AppError> {
    let title = require_text(&input.title, "里程碑标题")?;
    require_enum(
        &input.status,
        &LEARNING_MILESTONE_STATUSES,
        "学习里程碑状态",
    )?;

    let current = get_milestone(pool, id).await?;

    let result = sqlx::query(
        "UPDATE learning_milestones \
         SET title = ?, description = ?, sort_order = ?, status = ?, completed_at = ? \
         WHERE id = ?",
    )
    .bind(&title)
    .bind(optional_text(input.description.as_deref()))
    .bind(input.sort_order.unwrap_or(current.sort_order))
    .bind(&input.status)
    .bind(optional_text(input.completed_at.as_deref()))
    .bind(id)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("学习里程碑"));
    }

    get_milestone(pool, id).await
}

pub async fn delete_milestone(pool: &SqlitePool, id: &str) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM learning_milestones WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("学习里程碑"));
    }

    Ok(())
}
