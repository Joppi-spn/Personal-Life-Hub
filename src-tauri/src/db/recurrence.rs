use chrono::{Datelike, Duration, NaiveDate};
use sqlx::SqlitePool;

use crate::db::error::AppError;
use crate::db::models::{
    RecurrenceRule, RecurrenceRuleInput, RECURRENCE_FREQUENCIES,
};
use crate::db::validation::{
    new_id, now_iso, optional_text, require_enum, require_text, validate_links,
};

const RULE_COLUMNS: &str =
    "id, title, description, frequency, weekdays_mask, start_date, end_date, category_id, \
     learning_topic_id, project_id, project_phase_id, estimated_duration_minutes, is_active, \
     created_at, updated_at";

pub async fn create(
    pool: &SqlitePool,
    input: RecurrenceRuleInput,
) -> Result<RecurrenceRule, AppError> {
    validate_input(pool, &input).await?;

    let id = new_id();
    let now = now_iso();

    sqlx::query(
        "INSERT INTO task_recurrence_rules \
         (id, title, description, frequency, weekdays_mask, start_date, end_date, category_id, \
          learning_topic_id, project_id, project_phase_id, estimated_duration_minutes, \
          is_active, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(input.title.trim())
    .bind(optional_text(input.description.as_deref()))
    .bind(&input.frequency)
    .bind(input.weekdays_mask)
    .bind(input.start_date.trim())
    .bind(optional_text(input.end_date.as_deref()))
    .bind(optional_text(input.category_id.as_deref()))
    .bind(optional_text(input.learning_topic_id.as_deref()))
    .bind(optional_text(input.project_id.as_deref()))
    .bind(optional_text(input.project_phase_id.as_deref()))
    .bind(input.estimated_duration_minutes)
    .bind(input.is_active.unwrap_or(true))
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    get(pool, &id).await
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<RecurrenceRule, AppError> {
    sqlx::query_as::<_, RecurrenceRule>(&format!(
        "SELECT {RULE_COLUMNS} FROM task_recurrence_rules WHERE id = ?"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound("重复规则"))
}

pub async fn list(
    pool: &SqlitePool,
    active_only: bool,
) -> Result<Vec<RecurrenceRule>, AppError> {
    let sql = if active_only {
        format!(
            "SELECT {RULE_COLUMNS} FROM task_recurrence_rules \
             WHERE is_active = 1 ORDER BY start_date ASC, created_at ASC"
        )
    } else {
        format!(
            "SELECT {RULE_COLUMNS} FROM task_recurrence_rules \
             ORDER BY start_date ASC, created_at ASC"
        )
    };

    sqlx::query_as::<_, RecurrenceRule>(&sql)
        .fetch_all(pool)
        .await
        .map_err(AppError::from)
}

/// 修改规则只影响尚未生成的未来实例；已生成实例保留当时的字段快照
/// （生成实例时把规则字段复制到 Task，本方法不回头改写既有实例）。
/// `is_active` 未提供时保留规则当前状态，避免编辑规则时意外重新启用。
pub async fn update(
    pool: &SqlitePool,
    id: &str,
    input: RecurrenceRuleInput,
) -> Result<RecurrenceRule, AppError> {
    validate_input(pool, &input).await?;

    let result = sqlx::query(
        "UPDATE task_recurrence_rules \
         SET title = ?, description = ?, frequency = ?, weekdays_mask = ?, start_date = ?, \
             end_date = ?, category_id = ?, learning_topic_id = ?, project_id = ?, \
             project_phase_id = ?, estimated_duration_minutes = ?, \
             is_active = COALESCE(?, is_active), updated_at = ? \
         WHERE id = ?",
    )
    .bind(input.title.trim())
    .bind(optional_text(input.description.as_deref()))
    .bind(&input.frequency)
    .bind(input.weekdays_mask)
    .bind(input.start_date.trim())
    .bind(optional_text(input.end_date.as_deref()))
    .bind(optional_text(input.category_id.as_deref()))
    .bind(optional_text(input.learning_topic_id.as_deref()))
    .bind(optional_text(input.project_id.as_deref()))
    .bind(optional_text(input.project_phase_id.as_deref()))
    .bind(input.estimated_duration_minutes)
    .bind(input.is_active)
    .bind(now_iso())
    .bind(id)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("重复规则"));
    }

    get(pool, id).await
}

/// 停用规则不删除既有实例。
pub async fn set_active(
    pool: &SqlitePool,
    id: &str,
    is_active: bool,
) -> Result<RecurrenceRule, AppError> {
    let result =
        sqlx::query("UPDATE task_recurrence_rules SET is_active = ?, updated_at = ? WHERE id = ?")
            .bind(is_active)
            .bind(now_iso())
            .bind(id)
            .execute(pool)
            .await
            .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("重复规则"));
    }

    get(pool, id).await
}

/// 按查询的日期范围补齐应出现的重复实例（架构 10.2）。
///
/// - 只读取启用中的规则；
/// - 发生日期不早于规则开始日期，也不晚于规则结束日期；
/// - 同一规则、同一发生日期依靠唯一索引保证最多一条，重复调用与范围重叠均幂等；
/// - 实例保存生成当时的规则字段快照，之后修改规则不会回头改写。
///
/// 返回本次新插入的实例数量。
pub async fn ensure_instances(
    pool: &SqlitePool,
    from_date: &str,
    to_date: &str,
) -> Result<usize, AppError> {
    let window_start = parse_date_key(from_date, "查询起始日期")?;
    let window_end = parse_date_key(to_date, "查询结束日期")?;

    if window_end < window_start {
        return Err(AppError::Validation(
            "查询结束日期不能早于起始日期".to_string(),
        ));
    }

    let rules = sqlx::query_as::<_, RecurrenceRule>(&format!(
        "SELECT {RULE_COLUMNS} FROM task_recurrence_rules \
         WHERE is_active = 1 AND start_date <= ? AND (end_date IS NULL OR end_date >= ?) \
         ORDER BY start_date ASC, created_at ASC"
    ))
    .bind(window_end.format("%Y-%m-%d").to_string())
    .bind(window_start.format("%Y-%m-%d").to_string())
    .fetch_all(pool)
    .await?;

    if rules.is_empty() {
        return Ok(0);
    }

    let now = now_iso();
    let mut transaction = pool.begin().await?;
    let mut inserted = 0usize;

    for rule in &rules {
        let rule_start = match parse_date_key(&rule.start_date, "重复规则开始日期") {
            Ok(date) => date,
            Err(error) => {
                eprintln!("[db] 跳过开始日期无效的重复规则 {}：{error}", rule.id);
                continue;
            }
        };
        let rule_end = match rule.end_date.as_deref() {
            Some(value) => match parse_date_key(value, "重复规则结束日期") {
                Ok(date) => Some(date),
                Err(error) => {
                    eprintln!("[db] 跳过结束日期无效的重复规则 {}：{error}", rule.id);
                    continue;
                }
            },
            None => None,
        };

        let start = window_start.max(rule_start);
        let end = match rule_end {
            Some(rule_end) => window_end.min(rule_end),
            None => window_end,
        };

        let mut cursor = start;
        while cursor <= end {
            if occurs_on(rule, cursor) {
                let result = sqlx::query(
                    "INSERT OR IGNORE INTO tasks \
                     (id, title, description, status, category_id, learning_topic_id, project_id, \
                      project_phase_id, due_date, scheduled_start_at, estimated_duration_minutes, \
                      recurrence_rule_id, occurrence_date, sort_order, created_at, updated_at, \
                      completed_at) \
                     VALUES (?, ?, ?, 'todo', ?, ?, ?, ?, NULL, NULL, NULL, ?, ?, 0, ?, ?, NULL)",
                )
                .bind(new_id())
                .bind(&rule.title)
                .bind(&rule.description)
                .bind(&rule.category_id)
                .bind(&rule.learning_topic_id)
                .bind(&rule.project_id)
                .bind(&rule.project_phase_id)
                .bind(&rule.id)
                .bind(cursor.format("%Y-%m-%d").to_string())
                .bind(&now)
                .bind(&now)
                .execute(&mut *transaction)
                .await
                .map_err(AppError::from_write)?;

                inserted += result.rows_affected() as usize;
            }

            cursor += Duration::days(1);
        }
    }

    transaction.commit().await?;
    Ok(inserted)
}

fn occurs_on(rule: &RecurrenceRule, date: NaiveDate) -> bool {
    match rule.frequency.as_str() {
        "daily" => true,
        "weekly" => match rule.weekdays_mask {
            Some(mask) => mask & (1i64 << date.weekday().num_days_from_monday()) != 0,
            None => false,
        },
        _ => false,
    }
}

fn parse_date_key(value: &str, field: &str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::Validation(format!("{field}必须是 YYYY-MM-DD 格式")))
}

async fn validate_input(
    pool: &SqlitePool,
    input: &RecurrenceRuleInput,
) -> Result<(), AppError> {
    require_text(&input.title, "重复规则标题")?;
    require_enum(&input.frequency, &RECURRENCE_FREQUENCIES, "重复频率")?;

    if input.frequency == "weekly" {
        match input.weekdays_mask {
            Some(mask) if (1..=127).contains(&mask) => {}
            _ => {
                return Err(AppError::Validation(
                    "每周重复至少需要选择一个星期".to_string(),
                ))
            }
        }
    } else if input.weekdays_mask.is_some() {
        return Err(AppError::Validation(
            "每日重复不使用星期掩码".to_string(),
        ));
    }

    let start_date = parse_date_key(&input.start_date, "开始日期")?;
    if let Some(end_date) = optional_text(input.end_date.as_deref()) {
        let end_date = parse_date_key(&end_date, "结束日期")?;
        if end_date < start_date {
            return Err(AppError::Validation(
                "结束日期不能早于开始日期".to_string(),
            ));
        }
    }

    if let Some(minutes) = input.estimated_duration_minutes {
        if minutes <= 0 {
            return Err(AppError::Validation("预计时长必须大于 0".to_string()));
        }
    }

    validate_links(
        pool,
        input.category_id.as_deref(),
        input.learning_topic_id.as_deref(),
        input.project_id.as_deref(),
        input.project_phase_id.as_deref(),
    )
    .await
}
