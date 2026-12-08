use chrono::{DateTime, SecondsFormat, Utc};
use sqlx::SqlitePool;

use crate::db::error::AppError;
use crate::db::models::{
    DueReminder, Reminder, ReminderFailure, ReminderFired, ReminderInput, ReminderScanReport,
    REMINDER_STATUSES,
};
use crate::db::validation::{new_id, now_iso, optional_text, require_enum};

const REMINDER_COLUMNS: &str = "id, task_id, remind_at, status, notified_at, created_at";

/// 新建提醒。`remind_at` 使用 UTC RFC 3339，写入前统一归一化为秒级 Z 格式。
pub async fn create(pool: &SqlitePool, input: ReminderInput) -> Result<Reminder, AppError> {
    let task_id = input.task_id.trim();
    ensure_task_exists(pool, task_id).await?;

    let remind_at = normalize_instant(&input.remind_at)?;

    let id = new_id();

    sqlx::query(
        "INSERT INTO reminders (id, task_id, remind_at, status, notified_at, created_at) \
         VALUES (?, ?, ?, 'pending', NULL, ?)",
    )
    .bind(&id)
    .bind(task_id)
    .bind(remind_at)
    .bind(now_iso())
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    get(pool, &id).await
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Reminder, AppError> {
    sqlx::query_as::<_, Reminder>(&format!(
        "SELECT {REMINDER_COLUMNS} FROM reminders WHERE id = ?"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::ReminderNotFound)
}

pub async fn list(pool: &SqlitePool, status: Option<&str>) -> Result<Vec<Reminder>, AppError> {
    if let Some(status) = status {
        require_enum(status, &REMINDER_STATUSES, "提醒状态")?;
        return sqlx::query_as::<_, Reminder>(&format!(
            "SELECT {REMINDER_COLUMNS} FROM reminders \
             WHERE status = ? ORDER BY remind_at ASC"
        ))
        .bind(status)
        .fetch_all(pool)
        .await
        .map_err(AppError::from);
    }

    sqlx::query_as::<_, Reminder>(&format!(
        "SELECT {REMINDER_COLUMNS} FROM reminders ORDER BY remind_at ASC"
    ))
    .fetch_all(pool)
    .await
    .map_err(AppError::from)
}

pub async fn list_for_task(
    pool: &SqlitePool,
    task_id: &str,
) -> Result<Vec<Reminder>, AppError> {
    sqlx::query_as::<_, Reminder>(&format!(
        "SELECT {REMINDER_COLUMNS} FROM reminders \
         WHERE task_id = ? ORDER BY remind_at ASC"
    ))
    .bind(task_id)
    .fetch_all(pool)
    .await
    .map_err(AppError::from)
}

/// 查询某一时间窗口内待触发的提醒（供后续统计或调试使用）。
pub async fn list_pending_between(
    pool: &SqlitePool,
    from: &str,
    to: &str,
) -> Result<Vec<Reminder>, AppError> {
    sqlx::query_as::<_, Reminder>(&format!(
        "SELECT {REMINDER_COLUMNS} FROM reminders \
         WHERE status = 'pending' AND remind_at >= ? AND remind_at <= ? \
         ORDER BY remind_at ASC"
    ))
    .bind(from)
    .bind(to)
    .fetch_all(pool)
    .await
    .map_err(AppError::from)
}

/// 改期：只允许修改待触发的提醒；已触发、已取消或已错过的记录保持原状。
pub async fn reschedule(
    pool: &SqlitePool,
    id: &str,
    remind_at: &str,
) -> Result<Reminder, AppError> {
    let remind_at = normalize_instant(remind_at)?;

    let result = sqlx::query(
        "UPDATE reminders SET remind_at = ? WHERE id = ? AND status = 'pending'",
    )
    .bind(remind_at)
    .bind(id)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(explain_not_pending(pool, id, "只有待触发的提醒可以改期").await);
    }

    get(pool, id).await
}

/// 更新提醒状态；通知送达时同时记录 `notified_at`。
pub async fn set_status(
    pool: &SqlitePool,
    id: &str,
    status: &str,
    notified_at: Option<&str>,
) -> Result<Reminder, AppError> {
    require_enum(status, &REMINDER_STATUSES, "提醒状态")?;

    let result = sqlx::query("UPDATE reminders SET status = ?, notified_at = ? WHERE id = ?")
        .bind(status)
        .bind(optional_text(notified_at))
        .bind(id)
        .execute(pool)
        .await
        .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::ReminderNotFound);
    }

    get(pool, id).await
}

/// 取消：只允许取消待触发的提醒，避免把已提醒记录改成取消。
pub async fn cancel(pool: &SqlitePool, id: &str) -> Result<Reminder, AppError> {
    let result = sqlx::query(
        "UPDATE reminders SET status = 'cancelled', notified_at = NULL \
         WHERE id = ? AND status = 'pending'",
    )
    .bind(id)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(explain_not_pending(pool, id, "只有待触发的提醒可以取消").await);
    }

    get(pool, id).await
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM reminders WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(AppError::from_write)?;

    if result.rows_affected() == 0 {
        return Err(AppError::ReminderNotFound);
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// T09 调度：到期扫描、单次触发约束与重启处理
// ---------------------------------------------------------------------------

/// 应用重启时，把退出期间已经过期但仍为 pending 的提醒标记为 missed，
/// 避免启动后集中补弹旧通知；未来到期的提醒继续保持 pending。
pub async fn mark_overdue_as_missed(pool: &SqlitePool, now: &str) -> Result<u64, AppError> {
    let now = normalize_instant(now)?;

    let result = sqlx::query(
        "UPDATE reminders SET status = 'missed' WHERE status = 'pending' AND remind_at <= ?",
    )
    .bind(now)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    Ok(result.rows_affected())
}

/// 扫描并分发到期提醒。
///
/// 同一次提醒只触发一次：先以条件更新把记录从 `pending` 抢占为 `notified`，
/// 抢占成功才调用通知；通知失败则回滚为 `pending` 并记录失败信息，供后续重试。
/// `should_attempt` 用于调度器跳过处于重试冷却中的提醒，测试可传恒真。
pub async fn dispatch_due_at<S, N>(
    pool: &SqlitePool,
    now: &str,
    limit: i64,
    mut should_attempt: S,
    mut notify: N,
) -> Result<ReminderScanReport, AppError>
where
    S: FnMut(&DueReminder) -> bool,
    N: FnMut(&DueReminder) -> Result<(), String>,
{
    let now = normalize_instant(now)?;
    let mut report = ReminderScanReport::default();

    let due = list_due(pool, &now, limit).await?;

    for item in due {
        if !should_attempt(&item) {
            continue;
        }

        // 重新核对状态与最新触发时间：改期后旧时间不再命中，取消后不再发送。
        if !claim_notified(pool, &item.id, &item.remind_at, &now).await? {
            continue;
        }

        match notify(&item) {
            Ok(()) => report.fired.push(ReminderFired {
                id: item.id,
                task_id: item.task_id,
                task_title: item.task_title,
                remind_at: item.remind_at,
                notified_at: now.clone(),
            }),
            Err(message) => {
                release_claim(pool, &item.id, &now).await?;
                report.failed.push(ReminderFailure {
                    id: item.id,
                    task_id: item.task_id,
                    task_title: item.task_title,
                    remind_at: item.remind_at,
                    message,
                });
            }
        }
    }

    Ok(report)
}

/// 到期且仍为 pending 的提醒（带任务标题），按触发时间升序。
async fn list_due(
    pool: &SqlitePool,
    now: &str,
    limit: i64,
) -> Result<Vec<DueReminder>, AppError> {
    sqlx::query_as::<_, DueReminder>(
        "SELECT r.id AS id, r.task_id AS task_id, t.title AS task_title, \
                r.remind_at AS remind_at \
         FROM reminders r JOIN tasks t ON t.id = r.task_id \
         WHERE r.status = 'pending' AND r.remind_at <= ? \
         ORDER BY r.remind_at ASC LIMIT ?",
    )
    .bind(now)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(AppError::from)
}

/// 抢占一次提醒：只有状态仍为 pending 且触发时间未被改期时才成功。
async fn claim_notified(
    pool: &SqlitePool,
    id: &str,
    expected_remind_at: &str,
    at: &str,
) -> Result<bool, AppError> {
    let result = sqlx::query(
        "UPDATE reminders SET status = 'notified', notified_at = ? \
         WHERE id = ? AND status = 'pending' AND remind_at = ? AND remind_at <= ?",
    )
    .bind(at)
    .bind(id)
    .bind(expected_remind_at)
    .bind(at)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    Ok(result.rows_affected() == 1)
}

/// 通知失败后撤销抢占，让提醒回到待触发状态并在冷却后重试。
async fn release_claim(pool: &SqlitePool, id: &str, at: &str) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE reminders SET status = 'pending', notified_at = NULL \
         WHERE id = ? AND status = 'notified' AND notified_at = ?",
    )
    .bind(id)
    .bind(at)
    .execute(pool)
    .await
    .map_err(AppError::from_write)?;

    Ok(())
}

async fn ensure_task_exists(pool: &SqlitePool, task_id: &str) -> Result<(), AppError> {
    let found: Option<String> = sqlx::query_scalar("SELECT id FROM tasks WHERE id = ?")
        .bind(task_id)
        .fetch_optional(pool)
        .await?;

    if found.is_none() {
        return Err(AppError::TaskNotFound);
    }

    Ok(())
}

/// 条件更新未命中时，区分「记录不存在」与「状态不允许该操作」。
async fn explain_not_pending(pool: &SqlitePool, id: &str, message: &str) -> AppError {
    match get(pool, id).await {
        Ok(_) => AppError::Validation(message.to_string()),
        Err(error) => error,
    }
}

/// 统一保存为秒级 UTC Z 格式，保证字符串比较与时间比较一致。
fn normalize_instant(value: &str) -> Result<String, AppError> {
    let parsed: DateTime<Utc> = DateTime::parse_from_rfc3339(value.trim())
        .map_err(|_| AppError::Validation("提醒时间必须是 RFC 3339 格式的 UTC 时间".to_string()))?
        .with_timezone(&Utc);

    Ok(parsed.to_rfc3339_opts(SecondsFormat::Secs, true))
}
