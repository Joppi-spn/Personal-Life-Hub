// T08 全局计时器状态机（架构第 7 章 / 8.4）。
//
// 所有改变状态的操作都在同一个 SQLite 事务内完成：会话状态与对应时间片段
// 要么一起写入，要么一起回滚。开始、恢复、核对使用 `BEGIN IMMEDIATE`
// 先取得写锁，保证并发请求下「全局最多一个 running Session」仍然成立。
//
// 时长一律由持久化的 UTC 时间戳计算，不依赖前端逐秒累加；测试通过
// `*_at` 系列函数注入可控时间，正式命令使用当前时间。

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use sqlx::{pool::PoolConnection, Sqlite, SqliteConnection, SqlitePool};

use crate::db::error::AppError;
use crate::db::models::{
    FocusTotal, FocusTotals, RecoveryResolutionInput, TimeSegment, TimeSession, TimerSessionDetail,
    TimerStartInput, TimerState,
};
use crate::db::validation::{
    new_id, now_iso, optional_text, require_enum, require_text, validate_links, validate_time_range,
};

const SESSION_COLUMNS: &str =
    "id, title, task_id, category_id, learning_topic_id, project_id, project_phase_id, status, \
     started_at, ended_at, recovery_detected_at, created_at, updated_at";

const SEGMENT_COLUMNS: &str =
    "id, session_id, segment_type, started_at, ended_at, pause_reason, is_provisional";

const RESOLUTIONS: [&str; 3] = ["keep_paused", "finish", "discard"];

/// 正式统计包含的会话状态。needs_review 与 discarded 被排除。
const COUNTED_STATUSES: [&str; 3] = ["running", "paused", "completed"];

// ---------------------------------------------------------------------------
// 对外服务入口
// ---------------------------------------------------------------------------

pub async fn start(pool: &SqlitePool, input: TimerStartInput) -> Result<TimerState, AppError> {
    start_at(pool, input, &now_iso()).await
}

pub async fn start_at(
    pool: &SqlitePool,
    input: TimerStartInput,
    at: &str,
) -> Result<TimerState, AppError> {
    let title = require_text(&input.title, "计时标题")?;
    validate_time_range(at, None)?;
    validate_links(
        pool,
        Some(&input.category_id),
        input.learning_topic_id.as_deref(),
        input.project_id.as_deref(),
        input.project_phase_id.as_deref(),
    )
    .await?;

    let mut conn = begin_immediate(pool).await?;
    let result = do_start(&mut conn, &title, &input, at).await;
    finish(conn, result).await?;
    state(pool).await
}

/// 暂停当前运行中的 Session；暂停原因可选。
pub async fn pause(
    pool: &SqlitePool,
    pause_reason: Option<String>,
) -> Result<TimerState, AppError> {
    pause_at(pool, pause_reason.as_deref(), &now_iso()).await
}

pub async fn pause_at(
    pool: &SqlitePool,
    pause_reason: Option<&str>,
    at: &str,
) -> Result<TimerState, AppError> {
    validate_time_range(at, None)?;

    let mut conn = begin_immediate(pool).await?;
    let result = do_pause(&mut conn, optional_text(pause_reason).as_deref(), at).await;
    finish(conn, result).await?;
    state(pool).await
}

pub async fn resume(pool: &SqlitePool, session_id: &str) -> Result<TimerState, AppError> {
    resume_at(pool, session_id, &now_iso()).await
}

pub async fn resume_at(
    pool: &SqlitePool,
    session_id: &str,
    at: &str,
) -> Result<TimerState, AppError> {
    validate_time_range(at, None)?;

    let mut conn = begin_immediate(pool).await?;
    let result = do_resume(&mut conn, session_id, at).await;
    finish(conn, result).await?;
    state(pool).await
}

pub async fn stop(pool: &SqlitePool, session_id: &str) -> Result<TimerState, AppError> {
    stop_at(pool, session_id, &now_iso()).await
}

pub async fn stop_at(
    pool: &SqlitePool,
    session_id: &str,
    at: &str,
) -> Result<TimerState, AppError> {
    let mut conn = begin_immediate(pool).await?;
    let result = do_stop(&mut conn, session_id, at).await;
    finish(conn, result).await?;
    state(pool).await
}

/// 异常中断核对：修正临时 Focus 的实际结束时间，并按保留 / 结束 / 放弃处理。
pub async fn resolve_recovery(
    pool: &SqlitePool,
    input: RecoveryResolutionInput,
) -> Result<TimerState, AppError> {
    resolve_recovery_at(pool, input, &now_iso()).await
}

pub async fn resolve_recovery_at(
    pool: &SqlitePool,
    input: RecoveryResolutionInput,
    at: &str,
) -> Result<TimerState, AppError> {
    require_enum(&input.resolution, &RESOLUTIONS, "核对结果")?;
    validate_time_range(&input.actual_ended_at, None)?;
    validate_time_range(at, None)?;

    let mut conn = begin_immediate(pool).await?;
    let result = do_resolve_recovery(&mut conn, &input, at).await;
    finish(conn, result).await?;
    state(pool).await
}

pub async fn get_state(pool: &SqlitePool) -> Result<TimerState, AppError> {
    state(pool).await
}

pub async fn history(
    pool: &SqlitePool,
    limit: Option<i64>,
) -> Result<Vec<TimerSessionDetail>, AppError> {
    let limit = limit.unwrap_or(30).clamp(1, 200);
    let sessions = sqlx::query_as::<_, TimeSession>(&format!(
        "SELECT {SESSION_COLUMNS} FROM time_sessions \
         WHERE status IN ('completed', 'discarded') \
         ORDER BY started_at DESC LIMIT ?"
    ))
    .bind(limit)
    .fetch_all(pool)
    .await?;

    let mut details = Vec::with_capacity(sessions.len());
    for session in sessions {
        details.push(detail(pool, session).await?);
    }
    Ok(details)
}

/// 项目与学习方向的累计已确认 Focus。
/// 同一片段只归属一个项目、一个学习方向，因此分别累计不会产生重复总时长。
pub async fn focus_totals(pool: &SqlitePool) -> Result<FocusTotals, AppError> {
    let project_rows: Vec<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT s.project_id, ts.started_at, ts.ended_at \
         FROM time_sessions s JOIN time_segments ts ON ts.session_id = s.id \
         WHERE s.status IN ('running', 'paused', 'completed') \
           AND s.project_id IS NOT NULL \
           AND ts.segment_type = 'focus' AND ts.ended_at IS NOT NULL \
           AND ts.is_provisional = 0",
    )
    .fetch_all(pool)
    .await?;

    let topic_rows: Vec<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT s.learning_topic_id, ts.started_at, ts.ended_at \
         FROM time_sessions s JOIN time_segments ts ON ts.session_id = s.id \
         WHERE s.status IN ('running', 'paused', 'completed') \
           AND s.learning_topic_id IS NOT NULL \
           AND ts.segment_type = 'focus' AND ts.ended_at IS NOT NULL \
           AND ts.is_provisional = 0",
    )
    .fetch_all(pool)
    .await?;

    Ok(FocusTotals {
        projects: totals_from_rows(project_rows),
        learning_topics: totals_from_rows(topic_rows),
    })
}

/// 应用启动时检查异常中断：仍为 running 的 Session 转为 needs_review，
/// 临时关闭其开放 Focus 并标记 provisional，核对前不进入正式统计。
pub async fn recover_on_startup(pool: &SqlitePool) -> Result<usize, AppError> {
    recover_on_startup_at(pool, &now_iso()).await
}

pub async fn recover_on_startup_at(
    pool: &SqlitePool,
    detected_at: &str,
) -> Result<usize, AppError> {
    validate_time_range(detected_at, None)?;

    let mut conn = begin_immediate(pool).await?;
    let result = do_recover(&mut conn, detected_at).await;
    finish(conn, result).await
}

/// 托盘「退出程序」：正常退出前先把运行中的 Focus 关闭并转为暂停，
/// 暂停原因标记为「应用退出」，重启后可手动恢复。
pub async fn pause_running_for_exit(pool: &SqlitePool, reason: &str) -> Result<(), AppError> {
    match pause_at(pool, Some(reason), &now_iso()).await {
        Ok(_) => Ok(()),
        Err(AppError::TimerNotRunning) => Ok(()),
        Err(error) => Err(error),
    }
}

// ---------------------------------------------------------------------------
// 事务内的状态流转
// ---------------------------------------------------------------------------

async fn do_start(
    conn: &mut SqliteConnection,
    title: &str,
    input: &TimerStartInput,
    at: &str,
) -> Result<(), AppError> {
    ensure_no_running(conn).await?;

    let id = new_id();
    let now = now_iso();
    sqlx::query(
        "INSERT INTO time_sessions \
         (id, title, task_id, category_id, learning_topic_id, project_id, project_phase_id, \
          status, started_at, ended_at, recovery_detected_at, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, 'running', ?, NULL, NULL, ?, ?)",
    )
    .bind(&id)
    .bind(title)
    .bind(optional_text(input.task_id.as_deref()))
    .bind(&input.category_id)
    .bind(optional_text(input.learning_topic_id.as_deref()))
    .bind(optional_text(input.project_id.as_deref()))
    .bind(optional_text(input.project_phase_id.as_deref()))
    .bind(at)
    .bind(&now)
    .bind(&now)
    .execute(&mut *conn)
    .await
    .map_err(session_write)?;

    insert_segment(conn, &id, "focus", at, None, false).await?;
    Ok(())
}

async fn do_pause(
    conn: &mut SqliteConnection,
    pause_reason: Option<&str>,
    at: &str,
) -> Result<(), AppError> {
    let running = fetch_running(conn).await?.ok_or(AppError::TimerNotRunning)?;

    close_open_segment(conn, &running.id, "focus", at).await?;
    insert_segment(conn, &running.id, "pause", at, pause_reason, false).await?;
    update_session_status(conn, &running.id, "paused", None).await?;
    Ok(())
}

async fn do_resume(
    conn: &mut SqliteConnection,
    session_id: &str,
    at: &str,
) -> Result<(), AppError> {
    let session = fetch_session(conn, session_id).await?;
    match session.status.as_str() {
        "paused" => {}
        "needs_review" => return Err(AppError::TimerNeedsReview),
        _ => return Err(AppError::TimerNotPaused),
    }

    // 恢复旧活动前必须先处理其他运行中的会话，绝不自动切换。
    ensure_no_running(conn).await?;

    close_open_segment(conn, session_id, "pause", at).await?;
    insert_segment(conn, session_id, "focus", at, None, false).await?;
    update_session_status(conn, session_id, "running", None).await?;
    Ok(())
}

async fn do_stop(
    conn: &mut SqliteConnection,
    session_id: &str,
    at: &str,
) -> Result<(), AppError> {
    let session = fetch_session(conn, session_id).await?;
    validate_time_range(&session.started_at, Some(at))?;

    match session.status.as_str() {
        "running" => {
            close_open_segment(conn, session_id, "focus", at).await?;
        }
        "paused" => {
            close_open_segment(conn, session_id, "pause", at).await?;
        }
        "needs_review" => return Err(AppError::TimerNeedsReview),
        _ => {
            return Err(AppError::Validation(
                "该计时记录已经结束，不能重复结束".to_string(),
            ));
        }
    }

    update_session_status(conn, session_id, "completed", Some(at)).await?;
    Ok(())
}

async fn do_resolve_recovery(
    conn: &mut SqliteConnection,
    input: &RecoveryResolutionInput,
    at: &str,
) -> Result<(), AppError> {
    let session = fetch_session(conn, &input.session_id).await?;
    if session.status != "needs_review" {
        return Err(AppError::Validation(
            "该计时记录已核对或不需要核对，请勿重复提交".to_string(),
        ));
    }

    let provisional = sqlx::query_as::<_, TimeSegment>(&format!(
        "SELECT {SEGMENT_COLUMNS} FROM time_segments \
         WHERE session_id = ? AND segment_type = 'focus' AND is_provisional = 1 \
         ORDER BY started_at DESC LIMIT 1"
    ))
    .bind(&input.session_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| AppError::Validation("找不到需要核对的临时专注片段".to_string()))?;

    validate_actual_end(
        &provisional.started_at,
        &input.actual_ended_at,
        session.recovery_detected_at.as_deref().unwrap_or(at),
    )?;

    match input.resolution.as_str() {
        "keep_paused" => {
            confirm_provisional_segment(conn, &provisional.id, &input.actual_ended_at).await?;
            insert_segment(
                conn,
                &input.session_id,
                "pause",
                &input.actual_ended_at,
                Some("异常退出后核对保留"),
                false,
            )
            .await?;
            update_session_status(conn, &input.session_id, "paused", None).await?;
        }
        "finish" => {
            confirm_provisional_segment(conn, &provisional.id, &input.actual_ended_at).await?;
            update_session_status(
                conn,
                &input.session_id,
                "completed",
                Some(&input.actual_ended_at),
            )
            .await?;
        }
        "discard" => {
            // 保留临时标记，仅修正记录时间；整段会话按 discarded 排除统计。
            sqlx::query("UPDATE time_segments SET ended_at = ? WHERE id = ? AND is_provisional = 1")
                .bind(&input.actual_ended_at)
                .bind(&provisional.id)
                .execute(&mut *conn)
                .await?;
            update_session_status(
                conn,
                &input.session_id,
                "discarded",
                Some(&input.actual_ended_at),
            )
            .await?;
        }
        _ => unreachable!("核对结果已通过枚举校验"),
    }

    Ok(())
}

async fn do_recover(
    conn: &mut SqliteConnection,
    detected_at: &str,
) -> Result<usize, AppError> {
    let running = sqlx::query_as::<_, TimeSession>(&format!(
        "SELECT {SESSION_COLUMNS} FROM time_sessions WHERE status = 'running'"
    ))
    .fetch_all(&mut *conn)
    .await?;

    let mut recovered = 0usize;
    for session in running {
        sqlx::query(
            "UPDATE time_segments SET ended_at = ?, is_provisional = 1 \
             WHERE session_id = ? AND segment_type = 'focus' AND ended_at IS NULL",
        )
        .bind(detected_at)
        .bind(&session.id)
        .execute(&mut *conn)
        .await?;

        sqlx::query(
            "UPDATE time_sessions \
             SET status = 'needs_review', recovery_detected_at = ?, updated_at = ? \
             WHERE id = ? AND status = 'running'",
        )
        .bind(detected_at)
        .bind(now_iso())
        .bind(&session.id)
        .execute(&mut *conn)
        .await?;

        recovered += 1;
    }

    Ok(recovered)
}

// ---------------------------------------------------------------------------
// 事务工具
// ---------------------------------------------------------------------------

async fn begin_immediate(pool: &SqlitePool) -> Result<PoolConnection<Sqlite>, AppError> {
    let mut conn = pool.acquire().await?;
    sqlx::query("BEGIN IMMEDIATE")
        .execute(&mut *conn)
        .await
        .map_err(AppError::from)?;
    Ok(conn)
}

async fn finish<T>(
    mut conn: PoolConnection<Sqlite>,
    result: Result<T, AppError>,
) -> Result<T, AppError> {
    match result {
        Ok(value) => {
            sqlx::query("COMMIT")
                .execute(&mut *conn)
                .await
                .map_err(AppError::from)?;
            Ok(value)
        }
        Err(error) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            Err(error)
        }
    }
}

fn session_write(error: sqlx::Error) -> AppError {
    if let sqlx::Error::Database(ref database_error) = error {
        if database_error.is_unique_violation() {
            return AppError::TimerAlreadyRunning;
        }
    }
    AppError::from_write(error)
}

async fn ensure_no_running(conn: &mut SqliteConnection) -> Result<(), AppError> {
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM time_sessions WHERE status = 'running'")
            .fetch_one(&mut *conn)
            .await?;
    if count > 0 {
        return Err(AppError::TimerAlreadyRunning);
    }
    Ok(())
}

async fn fetch_session(conn: &mut SqliteConnection, id: &str) -> Result<TimeSession, AppError> {
    sqlx::query_as::<_, TimeSession>(&format!(
        "SELECT {SESSION_COLUMNS} FROM time_sessions WHERE id = ?"
    ))
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(AppError::TimerNotFound)
}

async fn fetch_running(conn: &mut SqliteConnection) -> Result<Option<TimeSession>, AppError> {
    sqlx::query_as::<_, TimeSession>(&format!(
        "SELECT {SESSION_COLUMNS} FROM time_sessions WHERE status = 'running' LIMIT 1"
    ))
    .fetch_optional(&mut *conn)
    .await
    .map_err(AppError::from)
}

async fn insert_segment(
    conn: &mut SqliteConnection,
    session_id: &str,
    segment_type: &str,
    at: &str,
    pause_reason: Option<&str>,
    is_provisional: bool,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO time_segments \
         (id, session_id, segment_type, started_at, ended_at, pause_reason, is_provisional) \
         VALUES (?, ?, ?, ?, NULL, ?, ?)",
    )
    .bind(new_id())
    .bind(session_id)
    .bind(segment_type)
    .bind(at)
    .bind(pause_reason)
    .bind(is_provisional)
    .execute(&mut *conn)
    .await
    .map_err(AppError::from_write)?;
    Ok(())
}

async fn close_open_segment(
    conn: &mut SqliteConnection,
    session_id: &str,
    segment_type: &str,
    at: &str,
) -> Result<(), AppError> {
    let segment = sqlx::query_as::<_, TimeSegment>(&format!(
        "SELECT {SEGMENT_COLUMNS} FROM time_segments \
         WHERE session_id = ? AND segment_type = ? AND ended_at IS NULL \
         ORDER BY started_at DESC LIMIT 1"
    ))
    .bind(session_id)
    .bind(segment_type)
    .fetch_optional(&mut *conn)
    .await?;

    if let Some(segment) = segment {
        validate_time_range(&segment.started_at, Some(at))?;
        sqlx::query("UPDATE time_segments SET ended_at = ? WHERE id = ? AND ended_at IS NULL")
            .bind(at)
            .bind(&segment.id)
            .execute(&mut *conn)
            .await?;
    }

    Ok(())
}

async fn confirm_provisional_segment(
    conn: &mut SqliteConnection,
    segment_id: &str,
    actual_ended_at: &str,
) -> Result<(), AppError> {
    let affected = sqlx::query(
        "UPDATE time_segments SET ended_at = ?, is_provisional = 0 \
         WHERE id = ? AND is_provisional = 1",
    )
    .bind(actual_ended_at)
    .bind(segment_id)
    .execute(&mut *conn)
    .await?
    .rows_affected();

    if affected == 0 {
        return Err(AppError::Validation(
            "该临时片段已核对，不能重复累计".to_string(),
        ));
    }
    Ok(())
}

async fn update_session_status(
    conn: &mut SqliteConnection,
    session_id: &str,
    status: &str,
    ended_at: Option<&str>,
) -> Result<(), AppError> {
    sqlx::query("UPDATE time_sessions SET status = ?, ended_at = ?, updated_at = ? WHERE id = ?")
        .bind(status)
        .bind(ended_at)
        .bind(now_iso())
        .bind(session_id)
        .execute(&mut *conn)
        .await
        .map_err(session_write)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 查询与展示
// ---------------------------------------------------------------------------

async fn state(pool: &SqlitePool) -> Result<TimerState, AppError> {
    let running = list_status(pool, "running").await?;
    let paused = list_status(pool, "paused").await?;
    let needs_review = list_status(pool, "needs_review").await?;

    let active_session = match running.into_iter().next() {
        Some(session) => Some(detail(pool, session).await?),
        None => None,
    };

    let mut paused_sessions = Vec::with_capacity(paused.len());
    for session in paused {
        paused_sessions.push(detail(pool, session).await?);
    }

    let mut needs_review_sessions = Vec::with_capacity(needs_review.len());
    for session in needs_review {
        needs_review_sessions.push(detail(pool, session).await?);
    }

    Ok(TimerState {
        active_session,
        paused_sessions,
        needs_review_sessions,
    })
}

async fn list_status(pool: &SqlitePool, status: &str) -> Result<Vec<TimeSession>, AppError> {
    sqlx::query_as::<_, TimeSession>(&format!(
        "SELECT {SESSION_COLUMNS} FROM time_sessions WHERE status = ? \
         ORDER BY started_at DESC"
    ))
    .bind(status)
    .fetch_all(pool)
    .await
    .map_err(AppError::from)
}

async fn detail(
    pool: &SqlitePool,
    session: TimeSession,
) -> Result<TimerSessionDetail, AppError> {
    let segments = sqlx::query_as::<_, TimeSegment>(&format!(
        "SELECT {SEGMENT_COLUMNS} FROM time_segments \
         WHERE session_id = ? ORDER BY started_at ASC"
    ))
    .bind(&session.id)
    .fetch_all(pool)
    .await?;

    let open_segment = segments
        .iter()
        .find(|segment| segment.ended_at.is_none())
        .cloned();
    let focus_seconds = confirmed_focus_seconds(&segments);
    let counted = COUNTED_STATUSES.contains(&session.status.as_str());

    Ok(TimerSessionDetail {
        focus_seconds,
        focus_minutes: focus_seconds / 60,
        counted,
        session,
        segments,
        open_segment,
    })
}

fn confirmed_focus_seconds(segments: &[TimeSegment]) -> i64 {
    let mut total = 0i64;
    for segment in segments {
        if segment.segment_type != "focus" || segment.is_provisional {
            continue;
        }
        let Some(ended_at) = segment.ended_at.as_deref() else {
            continue;
        };
        let (Ok(start), Ok(end)) = (parse_timestamp(&segment.started_at), parse_timestamp(ended_at))
        else {
            continue;
        };
        if end > start {
            total += (end - start).num_seconds();
        }
    }
    total
}

fn totals_from_rows(rows: Vec<(String, String, Option<String>)>) -> Vec<FocusTotal> {
    let mut seconds_by_id: HashMap<String, i64> = HashMap::new();

    for (id, started_at, ended_at) in rows {
        let Some(ended_at) = ended_at else {
            continue;
        };
        let (Ok(start), Ok(end)) = (parse_timestamp(&started_at), parse_timestamp(&ended_at)) else {
            continue;
        };
        if end > start {
            *seconds_by_id.entry(id).or_insert(0) += (end - start).num_seconds();
        }
    }

    let mut totals: Vec<FocusTotal> = seconds_by_id
        .into_iter()
        .map(|(id, focus_seconds)| FocusTotal {
            id,
            focus_seconds,
            focus_minutes: focus_seconds / 60,
        })
        .collect();
    totals.sort_by(|left, right| {
        right
            .focus_seconds
            .cmp(&left.focus_seconds)
            .then_with(|| left.id.cmp(&right.id))
    });
    totals
}

fn parse_timestamp(value: &str) -> Result<DateTime<Utc>, ()> {
    DateTime::parse_from_rfc3339(value)
        .map(|timestamp| timestamp.with_timezone(&Utc))
        .map_err(|_| ())
}

/// 核对结束时间必须不早于 Focus 开始时间，也不晚于检测到异常的时间。
fn validate_actual_end(
    focus_started_at: &str,
    actual_ended_at: &str,
    detected_at: &str,
) -> Result<(), AppError> {
    validate_time_range(focus_started_at, Some(actual_ended_at))?;

    let actual = parse_utc(actual_ended_at, "核对结束时间")?;
    let detected = parse_utc(detected_at, "异常检测时间")?;
    if actual > detected {
        return Err(AppError::Validation(
            "核对结束时间不能晚于检测到异常的时间".to_string(),
        ));
    }
    Ok(())
}

fn parse_utc(value: &str, field: &str) -> Result<DateTime<Utc>, AppError> {
    DateTime::parse_from_rfc3339(value)
        .map(|timestamp| timestamp.with_timezone(&Utc))
        .map_err(|_| AppError::Validation(format!("{field}必须是 RFC 3339 格式的 UTC 时间")))
}
