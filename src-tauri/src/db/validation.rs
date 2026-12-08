use chrono::{DateTime, SecondsFormat, Utc};
use sqlx::SqlitePool;

use crate::db::error::AppError;

/// 当前 UTC 时刻，格式与架构约定一致：`2026-12-07T08:30:00Z`。
pub fn now_iso() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// 由应用生成 UUID 主键。
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// 去除首尾空白并校验非空。
pub fn require_text(value: &str, field: &str) -> Result<String, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(format!("{field}不能为空")));
    }
    Ok(trimmed.to_string())
}

/// 可选的短文本字段：空白字符串视为未填写。
pub fn optional_text(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// 枚举字段校验，错误交由数据库 CHECK 兜底时也要给出明确提示。
pub fn require_enum(value: &str, allowed: &[&str], field: &str) -> Result<(), AppError> {
    if allowed.contains(&value) {
        Ok(())
    } else {
        Err(AppError::Validation(format!(
            "{field}取值无效，应为：{}",
            allowed.join(" / ")
        )))
    }
}

/// 架构 5.3：计划开始时间与预计时长必须同时为空或同时有值，且时长大于 0。
pub fn validate_schedule(
    scheduled_start_at: Option<&str>,
    estimated_duration_minutes: Option<i64>,
) -> Result<(), AppError> {
    let start = scheduled_start_at
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let duration = estimated_duration_minutes;

    match (start, duration) {
        (None, None) => Ok(()),
        (Some(_), Some(minutes)) if minutes > 0 => Ok(()),
        _ => Err(AppError::InvalidTaskSchedule),
    }
}

/// 架构 5.3：重复规则与发生日期必须同时有值或同时为空。
pub fn validate_recurrence_pair(
    recurrence_rule_id: Option<&str>,
    occurrence_date: Option<&str>,
) -> Result<(), AppError> {
    let rule = recurrence_rule_id
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let occurrence = occurrence_date
        .map(str::trim)
        .filter(|value| !value.is_empty());

    match (rule, occurrence) {
        (None, None) | (Some(_), Some(_)) => Ok(()),
        _ => Err(AppError::Validation(
            "重复规则与发生日期必须同时填写或同时为空".to_string(),
        )),
    }
}

/// 时刻字段使用 UTC RFC 3339 字符串；结束时间不得早于开始时间。
pub fn validate_time_range(
    started_at: &str,
    ended_at: Option<&str>,
) -> Result<(), AppError> {
    let start = parse_timestamp(started_at, "开始时间")?;
    if let Some(ended_at) = ended_at {
        let end = parse_timestamp(ended_at, "结束时间")?;
        if end < start {
            return Err(AppError::InvalidTimeRange);
        }
    }
    Ok(())
}

fn parse_timestamp(value: &str, field: &str) -> Result<DateTime<Utc>, AppError> {
    DateTime::parse_from_rfc3339(value)
        .map(|timestamp| timestamp.with_timezone(&Utc))
        .map_err(|_| AppError::Validation(format!("{field}必须是 RFC 3339 格式的 UTC 时间")))
}

/// 关联字段校验（架构 5.3）：
/// - 活动分类必须存在，失效时提示重新选择（不掩盖其他字段问题）；
/// - 学习方向只能关联学习分类；
/// - 填写项目阶段时，阶段必须属于所选项目。
pub async fn validate_links(
    pool: &SqlitePool,
    category_id: Option<&str>,
    learning_topic_id: Option<&str>,
    project_id: Option<&str>,
    project_phase_id: Option<&str>,
) -> Result<(), AppError> {
    let category_type = match category_id {
        Some(category_id) => {
            let found = sqlx::query_scalar::<_, String>(
                "SELECT category_type FROM activity_categories WHERE id = ?",
            )
            .bind(category_id)
            .fetch_optional(pool)
            .await?;

            match found {
                Some(category_type) => Some(category_type),
                None => return Err(AppError::CategoryNotFound),
            }
        }
        None => None,
    };

    if let Some(learning_topic_id) = learning_topic_id {
        if category_type.as_deref() != Some("learning") {
            return Err(AppError::LearningTopicRequired);
        }

        let topic_exists: Option<String> =
            sqlx::query_scalar("SELECT id FROM learning_topics WHERE id = ?")
                .bind(learning_topic_id)
                .fetch_optional(pool)
                .await?;
        if topic_exists.is_none() {
            return Err(AppError::NotFound("学习方向"));
        }
    }

    if let Some(project_phase_id) = project_phase_id {
        let phase_project: Option<String> =
            sqlx::query_scalar("SELECT project_id FROM project_phases WHERE id = ?")
                .bind(project_phase_id)
                .fetch_optional(pool)
                .await?;

        match (phase_project, project_id) {
            (Some(phase_project), Some(project_id)) if phase_project == project_id => {}
            _ => return Err(AppError::ProjectPhaseMismatch),
        }
    }

    Ok(())
}
