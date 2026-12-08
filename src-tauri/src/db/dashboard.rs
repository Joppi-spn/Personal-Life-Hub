use chrono::{DateTime, NaiveDate, SecondsFormat, Utc};
use sqlx::SqlitePool;

use crate::db::error::AppError;
use crate::db::models::{DashboardReminder, DashboardSummary, Task};
use crate::db::recurrence;
use crate::db::stats;
use crate::db::tasks::TASK_COLUMNS;
use crate::db::timer;

const ACTIVE_STATUSES: [&str; 3] = ["todo", "in_progress", "partially_completed"];

/// 首页与日程页当天汇总（架构 8.9 / 第 11 章）。
///
/// `date` 是前端按电脑本地日期给出的 `YYYY-MM-DD`。
/// 时间块按本地日期的起止边界转换为 UTC 后查询，避免依赖 SQLite 的时区实现。
/// 查询时会先补齐该日期的重复实例，因此用户直接打开首页也能看到当天实例。
pub async fn summary(pool: &SqlitePool, date: &str) -> Result<DashboardSummary, AppError> {
    let day = parse_date_key(date)?;
    let date_key = day.format("%Y-%m-%d").to_string();
    let (day_start, day_end) = stats::local_day_bounds(day);
    let start_iso = format_utc(day_start);
    let end_iso = format_utc(day_end);

    // T04 的按需生成逻辑：首页直接查询当天时也要能看到当天的重复实例。
    recurrence::ensure_instances(pool, &date_key, &date_key).await?;

    let timeline = sqlx::query_as::<_, Task>(&format!(
        "SELECT {TASK_COLUMNS} FROM tasks \
         WHERE scheduled_start_at IS NOT NULL AND estimated_duration_minutes IS NOT NULL \
           AND scheduled_start_at >= ? AND scheduled_start_at < ? \
         ORDER BY scheduled_start_at ASC, sort_order ASC, created_at ASC"
    ))
    .bind(&start_iso)
    .bind(&end_iso)
    .fetch_all(pool)
    .await?;

    let today_items = sqlx::query_as::<_, Task>(&format!(
        "SELECT {TASK_COLUMNS} FROM tasks \
         WHERE scheduled_start_at IS NULL AND (due_date = ? OR occurrence_date = ?) \
         ORDER BY sort_order ASC, created_at ASC"
    ))
    .bind(&date_key)
    .bind(&date_key)
    .fetch_all(pool)
    .await?;

    let upcoming_due = sqlx::query_as::<_, Task>(&format!(
        "SELECT {TASK_COLUMNS} FROM tasks \
         WHERE status IN ('todo', 'in_progress', 'partially_completed') \
           AND due_date IS NOT NULL AND due_date <> ? \
         ORDER BY CASE WHEN due_date < ? THEN 0 ELSE 1 END, due_date ASC, created_at ASC \
         LIMIT 8"
    ))
    .bind(&date_key)
    .bind(&date_key)
    .fetch_all(pool)
    .await?;

    let next_step = pick_next_step(&timeline, &today_items, &upcoming_due);

    // 当前活动：全局最多一个 running Session（架构 6.3）。
    let mut running = timer::list_sessions(pool, Some("running")).await?;
    let current_session = if running.is_empty() {
        None
    } else {
        Some(running.remove(0))
    };

    let reminders = sqlx::query_as::<_, DashboardReminder>(
        "SELECT r.id AS id, r.task_id AS task_id, t.title AS task_title, \
                r.remind_at AS remind_at, r.status AS status \
         FROM reminders r JOIN tasks t ON t.id = r.task_id \
         WHERE r.status = 'pending' \
         ORDER BY r.remind_at ASC LIMIT 5",
    )
    .fetch_all(pool)
    .await?;

    let completed_today: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM tasks \
         WHERE status = 'completed' AND completed_at >= ? AND completed_at < ?",
    )
    .bind(&start_iso)
    .bind(&end_iso)
    .fetch_one(pool)
    .await?;

    let planned_minutes = timeline
        .iter()
        .filter(|task| task.status != "cancelled")
        .filter_map(|task| task.estimated_duration_minutes)
        .sum();

    // T10：首页与统计页共用同一口径，先汇总秒数，最后统一换算分钟。
    let actual_focus_minutes =
        stats::focus_seconds_in_range(pool, day_start, day_end).await? / 60;

    Ok(DashboardSummary {
        date: date_key,
        timeline,
        today_items,
        upcoming_due,
        next_step,
        current_session,
        reminders,
        completed_today,
        planned_minutes,
        actual_focus_minutes,
    })
}

/// 下一步选取规则（按状态优先，再按计划时间）：
/// 1. 当天时间块中状态为「进行中」的任务；
/// 2. 当天待办中状态为「进行中」的任务；
/// 3. 当天时间块中最早的未完成任务；
/// 4. 当天待办中最早的未完成任务；
/// 5. 近期待办中截止日期最近（含已延期）的未完成任务。
///
/// 下一步只用于展示与打开详情，不自动启动计时或修改任务状态。
fn pick_next_step(
    timeline: &[Task],
    today_items: &[Task],
    upcoming_due: &[Task],
) -> Option<Task> {
    let is_active = |task: &&Task| ACTIVE_STATUSES.contains(&task.status.as_str());

    timeline
        .iter()
        .find(|task| task.status == "in_progress")
        .or_else(|| today_items.iter().find(|task| task.status == "in_progress"))
        .or_else(|| timeline.iter().find(is_active))
        .or_else(|| today_items.iter().find(is_active))
        .or_else(|| upcoming_due.iter().find(is_active))
        .cloned()
}

// 已确认实际投入由 `stats::focus_seconds_in_range` 统一计算（T10）：
// 只统计非临时、已结束的 focus 片段，按当天边界截断，先汇总秒数再换算分钟。
fn parse_date_key(value: &str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::Validation("日期必须是 YYYY-MM-DD 格式".to_string()))
}

fn format_utc(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Secs, true)
}
