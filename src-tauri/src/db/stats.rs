// T10 时间统计（架构 8.9 / 第 12 章）。
//
// 统计全部从原始 TimeSegment 计算，不建立统计缓存表。口径与 T08 计时器一致：
// 只统计已确认的 focus 片段（非临时、已结束、会话状态为 running / paused / completed），
// Pause 不进入投入时间，needs_review 与 provisional 片段被排除。
//
// 日 / 周 / 月边界按系统本地时区计算；跨午夜片段按与各时间桶实际重叠的秒数分摊，
// 数据库中的原始记录保持不变。所有分钟数都先汇总秒数，最后统一向下取整，
// 避免逐段或逐日取整后再累加造成误差。

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, SecondsFormat, TimeZone, Utc};
use sqlx::{FromRow, SqlitePool};

use crate::db::error::AppError;
use crate::db::models::{
    StatsBucket, StatsPoint, StatsQuery, StatsRecord, StatsRecordList, StatsRecordsQuery,
    StatsSummary, STATS_DIMENSIONS, STATS_GROUP_BY, STATS_PERIODS,
};
use crate::db::validation::require_enum;

/// 已确认 Focus 的会话状态，与 T08 计时器保持一致。
const COUNTED_SESSION_STATUSES: [&str; 3] = ["running", "paused", "completed"];

const UNASSIGNED_LABEL: &str = "未关联";
const MAX_RANGE_DAYS: i64 = 62;

/// 统计查询返回的一条已确认 Focus 片段及其会话维度信息。
#[derive(Debug, Clone, FromRow)]
struct FocusRow {
    id: String,
    session_id: String,
    session_title: String,
    category_id: String,
    category_name: Option<String>,
    category_color: Option<String>,
    learning_topic_id: Option<String>,
    learning_topic_name: Option<String>,
    project_id: Option<String>,
    project_name: Option<String>,
    started_at: String,
    ended_at: String,
}

/// 时间序列分桶边界（左闭右开）。
struct TimeBucket {
    date: String,
    hour: Option<u32>,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
}

struct BucketAccum {
    id: Option<String>,
    name: String,
    color: Option<String>,
    seconds: i64,
}

// ---------------------------------------------------------------------------
// 对外入口
// ---------------------------------------------------------------------------

/// 统计摘要：总量、计划时长、时间序列、分类 / 学习方向 / 项目分布与上一周期对比。
pub async fn summary(pool: &SqlitePool, query: StatsQuery) -> Result<StatsSummary, AppError> {
    require_enum(&query.period, &STATS_PERIODS, "统计周期")?;
    let group_by = query.group_by.as_deref().unwrap_or("category");
    require_enum(group_by, &STATS_GROUP_BY, "统计维度")?;

    let from = parse_date_key(&query.from)?;
    let to = parse_date_key(&query.to)?;
    if to < from {
        return Err(AppError::Validation(
            "统计结束日期不能早于开始日期".to_string(),
        ));
    }

    let day_count = (to - from).num_days() + 1;
    validate_range(&query.period, day_count)?;

    let (range_start, _) = local_day_bounds(from);
    let (range_end, _) = local_day_bounds(from + Duration::days(day_count));
    let (previous_from, previous_to) = previous_range(&query.period, from, to);
    let previous_days = (previous_to - previous_from).num_days() + 1;
    let (previous_start, _) = local_day_bounds(previous_from);
    let (previous_end, _) = local_day_bounds(previous_from + Duration::days(previous_days));

    let rows = fetch_focus_rows(pool, range_start, range_end).await?;
    let previous_rows = fetch_focus_rows(pool, previous_start, previous_end).await?;

    let buckets = build_buckets(&query.period, from, to);
    let previous_buckets = build_buckets(&query.period, previous_from, previous_to);

    let mut series: Vec<StatsPoint> = buckets
        .iter()
        .map(|bucket| StatsPoint {
            date: bucket.date.clone(),
            hour: bucket.hour,
            seconds: 0,
            minutes: 0,
        })
        .collect();
    let mut previous_series: Vec<StatsPoint> = previous_buckets
        .iter()
        .map(|bucket| StatsPoint {
            date: bucket.date.clone(),
            hour: bucket.hour,
            seconds: 0,
            minutes: 0,
        })
        .collect();

    let mut categories: Vec<BucketAccum> = Vec::new();
    let mut learning_topics: Vec<BucketAccum> = Vec::new();
    let mut projects: Vec<BucketAccum> = Vec::new();
    let mut total_seconds = 0i64;

    for row in &rows {
        let (Ok(start), Ok(end)) = (
            parse_timestamp(&row.started_at),
            parse_timestamp(&row.ended_at),
        ) else {
            continue;
        };
        if end <= start {
            continue;
        }

        let clipped = overlap_seconds(start, end, range_start, range_end);
        if clipped <= 0 {
            continue;
        }
        total_seconds += clipped;

        accumulate(
            &mut categories,
            Some(row.category_id.clone()),
            row.category_name
                .clone()
                .unwrap_or_else(|| "未知分类".to_string()),
            row.category_color.clone(),
            clipped,
        );
        accumulate(
            &mut learning_topics,
            row.learning_topic_id.clone(),
            row.learning_topic_name
                .clone()
                .unwrap_or_else(|| UNASSIGNED_LABEL.to_string()),
            None,
            clipped,
        );
        accumulate(
            &mut projects,
            row.project_id.clone(),
            row.project_name
                .clone()
                .unwrap_or_else(|| UNASSIGNED_LABEL.to_string()),
            None,
            clipped,
        );

        for (point, bucket) in series.iter_mut().zip(buckets.iter()) {
            let seconds = overlap_seconds(start, end, bucket.start, bucket.end);
            if seconds > 0 {
                point.seconds += seconds;
            }
        }
    }

    let mut previous_total_seconds = 0i64;
    for row in &previous_rows {
        let (Ok(start), Ok(end)) = (
            parse_timestamp(&row.started_at),
            parse_timestamp(&row.ended_at),
        ) else {
            continue;
        };
        if end <= start {
            continue;
        }
        previous_total_seconds += overlap_seconds(start, end, previous_start, previous_end);
        for (point, bucket) in previous_series.iter_mut().zip(previous_buckets.iter()) {
            let seconds = overlap_seconds(start, end, bucket.start, bucket.end);
            if seconds > 0 {
                point.seconds += seconds;
            }
        }
    }

    for point in series.iter_mut() {
        point.minutes = point.seconds / 60;
    }
    for point in previous_series.iter_mut() {
        point.minutes = point.seconds / 60;
    }

    let planned_minutes = planned_minutes_in_range(pool, range_start, range_end).await?;
    let total_minutes = total_seconds / 60;
    let previous_total_minutes = previous_total_seconds / 60;
    let delta_seconds = total_seconds - previous_total_seconds;
    let change_rate = if previous_total_seconds > 0 {
        Some(delta_seconds as f64 / previous_total_seconds as f64)
    } else {
        None
    };

    Ok(StatsSummary {
        period: query.period,
        from: from.format("%Y-%m-%d").to_string(),
        to: to.format("%Y-%m-%d").to_string(),
        group_by: group_by.to_string(),
        total_seconds,
        total_minutes,
        planned_minutes,
        daily_average_minutes: total_seconds / (60 * day_count),
        series,
        previous_series,
        categories: finish_buckets(categories),
        learning_topics: finish_buckets(learning_topics),
        projects: finish_buckets(projects),
        previous_from: previous_from.format("%Y-%m-%d").to_string(),
        previous_to: previous_to.format("%Y-%m-%d").to_string(),
        previous_total_seconds,
        previous_total_minutes,
        delta_seconds,
        delta_minutes: total_minutes - previous_total_minutes,
        change_rate,
        has_data: total_seconds > 0,
    })
}

/// 分类明细下钻：返回构成该分桶的原始 Focus 记录（按查询范围裁剪）。
pub async fn records(
    pool: &SqlitePool,
    query: StatsRecordsQuery,
) -> Result<StatsRecordList, AppError> {
    require_enum(&query.dimension, &STATS_DIMENSIONS, "统计维度")?;

    let from = parse_date_key(&query.from)?;
    let to = parse_date_key(&query.to)?;
    if to < from {
        return Err(AppError::Validation(
            "统计结束日期不能早于开始日期".to_string(),
        ));
    }
    let day_count = (to - from).num_days() + 1;
    if day_count > MAX_RANGE_DAYS {
        return Err(AppError::Validation(format!(
            "统计范围不能超过 {MAX_RANGE_DAYS} 天"
        )));
    }

    let (range_start, _) = local_day_bounds(from);
    let (range_end, _) = local_day_bounds(from + Duration::days(day_count));
    let rows = fetch_focus_rows(pool, range_start, range_end).await?;

    let group_id = query.group_id.as_deref().filter(|id| !id.is_empty());
    let mut records = Vec::new();
    let mut total_seconds = 0i64;

    for row in rows {
        if !matches_dimension(&row, &query.dimension, group_id) {
            continue;
        }

        let (Ok(start), Ok(end)) = (
            parse_timestamp(&row.started_at),
            parse_timestamp(&row.ended_at),
        ) else {
            continue;
        };
        let seconds = overlap_seconds(start, end, range_start, range_end);
        if seconds <= 0 {
            continue;
        }

        total_seconds += seconds;
        records.push(StatsRecord {
            segment_id: row.id,
            session_id: row.session_id,
            session_title: row.session_title,
            category_id: row.category_id,
            category_name: row.category_name,
            category_color: row.category_color,
            learning_topic_id: row.learning_topic_id,
            learning_topic_name: row.learning_topic_name,
            project_id: row.project_id,
            project_name: row.project_name,
            started_at: format_utc(start.max(range_start)),
            ended_at: format_utc(end.min(range_end)),
            seconds,
            minutes: seconds / 60,
        });
    }

    Ok(StatsRecordList {
        total_seconds,
        total_minutes: total_seconds / 60,
        records,
    })
}

/// 首页同日实际投入与统计页共用同一口径：先汇总秒数，再由调用方决定取整。
pub async fn focus_seconds_in_range(
    pool: &SqlitePool,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
) -> Result<i64, AppError> {
    let rows = fetch_focus_rows(pool, start, end).await?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            let start_at = parse_timestamp(&row.started_at).ok()?;
            let end_at = parse_timestamp(&row.ended_at).ok()?;
            Some(overlap_seconds(start_at, end_at, start, end))
        })
        .sum())
}

// ---------------------------------------------------------------------------
// 数据查询
// ---------------------------------------------------------------------------

async fn fetch_focus_rows(
    pool: &SqlitePool,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
) -> Result<Vec<FocusRow>, AppError> {
    let statuses = COUNTED_SESSION_STATUSES
        .iter()
        .map(|status| format!("'{status}'"))
        .collect::<Vec<_>>()
        .join(", ");

    let sql = format!(
        "SELECT ts.id AS id, ts.session_id AS session_id, s.title AS session_title, \
                s.category_id AS category_id, c.name AS category_name, c.color AS category_color, \
                s.learning_topic_id AS learning_topic_id, lt.name AS learning_topic_name, \
                s.project_id AS project_id, p.name AS project_name, \
                ts.started_at AS started_at, ts.ended_at AS ended_at \
         FROM time_segments ts \
         JOIN time_sessions s ON s.id = ts.session_id \
         LEFT JOIN activity_categories c ON c.id = s.category_id \
         LEFT JOIN learning_topics lt ON lt.id = s.learning_topic_id \
         LEFT JOIN projects p ON p.id = s.project_id \
         WHERE ts.segment_type = 'focus' AND ts.is_provisional = 0 AND ts.ended_at IS NOT NULL \
           AND s.status IN ({statuses}) \
           AND ts.started_at < ? AND ts.ended_at > ? \
         ORDER BY ts.started_at ASC"
    );

    sqlx::query_as::<_, FocusRow>(&sql)
        .bind(format_utc(end))
        .bind(format_utc(start))
        .fetch_all(pool)
        .await
        .map_err(AppError::from)
}

/// 计划时长单独统计：只汇总时间块任务的预计时长，不含已取消任务。
async fn planned_minutes_in_range(
    pool: &SqlitePool,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
) -> Result<i64, AppError> {
    let minutes = sqlx::query_scalar::<_, Option<i64>>(
        "SELECT SUM(estimated_duration_minutes) FROM tasks \
         WHERE scheduled_start_at IS NOT NULL AND estimated_duration_minutes IS NOT NULL \
           AND status <> 'cancelled' \
           AND scheduled_start_at >= ? AND scheduled_start_at < ?",
    )
    .bind(format_utc(start))
    .bind(format_utc(end))
    .fetch_one(pool)
    .await?;

    Ok(minutes.unwrap_or(0))
}

// ---------------------------------------------------------------------------
// 分桶与计算
// ---------------------------------------------------------------------------

fn validate_range(period: &str, day_count: i64) -> Result<(), AppError> {
    if day_count > MAX_RANGE_DAYS {
        return Err(AppError::Validation(format!(
            "统计范围不能超过 {MAX_RANGE_DAYS} 天"
        )));
    }

    let valid = match period {
        "day" => day_count == 1,
        "week" => day_count == 7,
        "month" => (28..=31).contains(&day_count),
        _ => false,
    };

    if valid {
        Ok(())
    } else {
        Err(AppError::Validation(
            "统计范围与所选周期不一致，请重新选择日 / 周 / 月".to_string(),
        ))
    }
}

/// 上一周期与当前周期按日历对齐：上一日、上一周（周一到周日）、上一自然月。
fn previous_range(period: &str, from: NaiveDate, to: NaiveDate) -> (NaiveDate, NaiveDate) {
    match period {
        "day" => (from - Duration::days(1), to - Duration::days(1)),
        "week" => (from - Duration::days(7), to - Duration::days(7)),
        _ => {
            let previous_last_day = from - Duration::days(1);
            let previous_first_day = NaiveDate::from_ymd_opt(
                previous_last_day.year(),
                previous_last_day.month(),
                1,
            )
            .unwrap_or(previous_last_day);
            (previous_first_day, previous_last_day)
        }
    }
}

/// 日视图按本地小时分桶，周/月视图按本地日分桶。
fn build_buckets(period: &str, from: NaiveDate, to: NaiveDate) -> Vec<TimeBucket> {
    if period == "day" {
        return hourly_buckets(from);
    }

    let days = (to - from).num_days() + 1;
    (0..days)
        .map(|offset| {
            let day = from + Duration::days(offset);
            let (start, end) = local_day_bounds(day);
            TimeBucket {
                date: day.format("%Y-%m-%d").to_string(),
                hour: None,
                start,
                end,
            }
        })
        .collect()
}

fn hourly_buckets(day: NaiveDate) -> Vec<TimeBucket> {
    let (day_start, day_end) = local_day_bounds(day);
    let mut buckets = Vec::with_capacity(24);
    let mut cursor = day_start;

    for hour in 0..24u32 {
        let boundary = if hour == 23 {
            day_end
        } else {
            local_hour_start(day, hour + 1).unwrap_or(day_end)
        };
        let end = boundary.max(cursor);
        buckets.push(TimeBucket {
            date: day.format("%Y-%m-%d").to_string(),
            hour: Some(hour),
            start: cursor,
            end,
        });
        cursor = end;
    }

    buckets
}

fn accumulate(
    buckets: &mut Vec<BucketAccum>,
    id: Option<String>,
    name: String,
    color: Option<String>,
    seconds: i64,
) {
    if let Some(bucket) = buckets.iter_mut().find(|bucket| bucket.id == id) {
        bucket.seconds += seconds;
        return;
    }

    buckets.push(BucketAccum {
        id,
        name,
        color,
        seconds,
    });
}

fn finish_buckets(buckets: Vec<BucketAccum>) -> Vec<StatsBucket> {
    let mut buckets: Vec<StatsBucket> = buckets
        .into_iter()
        .map(|bucket| StatsBucket {
            id: bucket.id,
            name: bucket.name,
            color: bucket.color,
            seconds: bucket.seconds,
            minutes: bucket.seconds / 60,
        })
        .collect();

    buckets.sort_by(|left, right| {
        right
            .seconds
            .cmp(&left.seconds)
            .then_with(|| left.name.cmp(&right.name))
    });
    buckets
}

fn matches_dimension(row: &FocusRow, dimension: &str, group_id: Option<&str>) -> bool {
    match (dimension, group_id) {
        ("all", _) => true,
        ("category", Some(id)) => row.category_id == id,
        ("learning_topic", Some(id)) => row.learning_topic_id.as_deref() == Some(id),
        ("project", Some(id)) => row.project_id.as_deref() == Some(id),
        ("learning_topic", None) => row.learning_topic_id.is_none(),
        ("project", None) => row.project_id.is_none(),
        _ => false,
    }
}

/// 两个区间重叠的秒数（左闭右开）。
fn overlap_seconds(
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    range_start: DateTime<Utc>,
    range_end: DateTime<Utc>,
) -> i64 {
    let clipped_start = start.max(range_start);
    let clipped_end = end.min(range_end);
    if clipped_end > clipped_start {
        (clipped_end - clipped_start).num_seconds()
    } else {
        0
    }
}

// ---------------------------------------------------------------------------
// 日期与时间工具
// ---------------------------------------------------------------------------

fn parse_date_key(value: &str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::Validation("日期必须是 YYYY-MM-DD 格式".to_string()))
}

fn parse_timestamp(value: &str) -> Result<DateTime<Utc>, ()> {
    DateTime::parse_from_rfc3339(value)
        .map(|timestamp| timestamp.with_timezone(&Utc))
        .map_err(|_| ())
}

fn format_utc(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// 本地日期对应的 UTC 起止边界（左闭右开）。
pub(crate) fn local_day_bounds(day: NaiveDate) -> (DateTime<Utc>, DateTime<Utc>) {
    let start = local_midnight(day);
    let end = local_midnight(day.succ_opt().unwrap_or(day));
    (start, end)
}

/// 个别时区在夏令时切换时可能没有 00:00，依次尝试凌晨整点。
fn local_midnight(day: NaiveDate) -> DateTime<Utc> {
    for hour in 0..=4 {
        let naive = day
            .and_hms_opt(hour, 0, 0)
            .expect("小时 0..=4 是合法时间");
        if let Some(local) = Local.from_local_datetime(&naive).earliest() {
            return local.with_timezone(&Utc);
        }
    }

    Utc.from_utc_datetime(&day.and_hms_opt(0, 0, 0).expect("零点合法"))
}

fn local_hour_start(day: NaiveDate, hour: u32) -> Option<DateTime<Utc>> {
    let naive = day.and_hms_opt(hour, 0, 0)?;
    Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|local| local.with_timezone(&Utc))
}
