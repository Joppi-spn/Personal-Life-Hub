// T10 时间统计验证：全部使用固定本地时间与独立临时文件数据库，不修改系统时间。
// 覆盖：跨午夜按日分摊、跨周 / 跨月 / 跨年、上一周期对比（有数据 / 为零 / 本期为空）、
// 171 + 30 秒统一取整、Pause 与待核对 / 放弃片段排除、三维分布不重复累计、
// 计划时长单独统计、分类下钻明细与图表一致、首页同日总量与统计页一致。

use chrono::{Datelike, Local, NaiveDate, SecondsFormat, TimeZone, Utc};
use personal_life_hub_lib::db::models::{
    LearningTopicInput, ProjectCreateInput, RecoveryResolutionInput, StatsQuery, StatsRecordsQuery,
    TaskCreateInput, TimerStartInput,
};
use personal_life_hub_lib::db::{
    dashboard, learning, projects, stats, tasks, timer_service, Db,
};

const LEARNING_CATEGORY_ID: &str = "6f1a1f2c-7d4e-4c1a-9b3e-000000000001";
const GENERAL_CATEGORY_ID: &str = "6f1a1f2c-7d4e-4c1a-9b3e-000000000004";

fn database_file(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().join("data").join("personal_life_hub.db")
}

async fn open(dir: &tempfile::TempDir) -> Db {
    Db::connect(database_file(dir)).await.unwrap()
}

/// 本地日期时间 → UTC RFC 3339（秒级），与计时器存储格式一致。
fn local_iso(date: &str, hour: u32, minute: u32, second: u32) -> String {
    let day = NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap();
    let local = Local
        .with_ymd_and_hms(day.year(), day.month(), day.day(), hour, minute, second)
        .single()
        .unwrap();
    local
        .with_timezone(&Utc)
        .to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn query(period: &str, from: &str, to: &str) -> StatsQuery {
    StatsQuery {
        period: period.to_string(),
        from: from.to_string(),
        to: to.to_string(),
        group_by: None,
    }
}

fn records_query(dimension: &str, from: &str, to: &str, group_id: Option<&str>) -> StatsRecordsQuery {
    StatsRecordsQuery {
        from: from.to_string(),
        to: to.to_string(),
        dimension: dimension.to_string(),
        group_id: group_id.map(str::to_string),
    }
}

fn start_input(
    title: &str,
    category_id: &str,
    learning_topic_id: Option<String>,
    project_id: Option<String>,
) -> TimerStartInput {
    TimerStartInput {
        title: title.to_string(),
        task_id: None,
        category_id: category_id.to_string(),
        learning_topic_id,
        project_id,
        project_phase_id: None,
    }
}

/// 创建一条已确认的 Focus：开始后立即暂停，Focus 片段带结束时间且非临时。
async fn confirmed_focus(
    pool: &sqlx::SqlitePool,
    input: TimerStartInput,
    started_at: &str,
    ended_at: &str,
) {
    timer_service::start_at(pool, input, started_at)
        .await
        .unwrap();
    timer_service::pause_at(pool, None, ended_at).await.unwrap();
}

#[tokio::test]
async fn cross_midnight_month_and_year_split_by_day_but_total_counts_once() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;
    let pool = database.pool();

    let topic = learning::create_topic(
        pool,
        LearningTopicInput {
            name: "跨年学习".to_string(),
            color: Some("#7958d6".to_string()),
        },
    )
    .await
    .unwrap();
    let project = projects::create(
        pool,
        ProjectCreateInput {
            name: "跨年项目".to_string(),
            description: None,
        },
    )
    .await
    .unwrap();

    // 本地 2026-12-31 23:55 至 2027-01-01 00:10，共 15 分钟。
    confirmed_focus(
        pool,
        start_input(
            "跨年专注",
            LEARNING_CATEGORY_ID,
            Some(topic.id.clone()),
            Some(project.id.clone()),
        ),
        &local_iso("2026-12-31", 23, 55, 0),
        &local_iso("2027-01-01", 0, 10, 0),
    )
    .await;

    let first_day = stats::summary(pool, query("day", "2026-12-31", "2026-12-31"))
        .await
        .unwrap();
    assert_eq!(first_day.total_seconds, 300, "12 月 31 日只计 5 分钟");
    assert_eq!(first_day.total_minutes, 5);
    assert_eq!(first_day.series.len(), 24, "日视图按本地小时分桶");
    assert_eq!(first_day.series[23].hour, Some(23));
    assert_eq!(first_day.series[23].seconds, 300);

    let second_day = stats::summary(pool, query("day", "2027-01-01", "2027-01-01"))
        .await
        .unwrap();
    assert_eq!(second_day.total_seconds, 600, "1 月 1 日只计 10 分钟");
    assert_eq!(second_day.total_minutes, 10);
    assert_eq!(second_day.series[0].seconds, 600);

    // 12-31 与 01-01 同属 2026-12-28 至 2027-01-03 这一周，合计仍为 15 分钟。
    let week = stats::summary(pool, query("week", "2026-12-28", "2027-01-03"))
        .await
        .unwrap();
    assert_eq!(week.total_seconds, 900);
    assert_eq!(week.total_minutes, 15);

    let category_total: i64 = week.categories.iter().map(|bucket| bucket.seconds).sum();
    let topic_total: i64 = week.learning_topics.iter().map(|bucket| bucket.seconds).sum();
    let project_total: i64 = week.projects.iter().map(|bucket| bucket.seconds).sum();
    assert_eq!(category_total, 900);
    assert_eq!(topic_total, 900);
    assert_eq!(project_total, 900, "同一片段关联多个维度时总量只计一次");
    assert_eq!(
        week.learning_topics
            .iter()
            .find(|bucket| bucket.id.as_deref() == Some(topic.id.as_str()))
            .unwrap()
            .seconds,
        900
    );
    assert_eq!(
        week.projects
            .iter()
            .find(|bucket| bucket.id.as_deref() == Some(project.id.as_str()))
            .unwrap()
            .seconds,
        900
    );

    let december = stats::summary(pool, query("month", "2026-12-01", "2026-12-31"))
        .await
        .unwrap();
    assert_eq!(december.total_minutes, 5, "跨月后 12 月只保留 5 分钟");
    let january = stats::summary(pool, query("month", "2027-01-01", "2027-01-31"))
        .await
        .unwrap();
    assert_eq!(january.total_minutes, 10, "跨年后 1 月只保留 10 分钟");

    // 首页同日实际投入与统计页完全一致。
    assert_eq!(
        dashboard::summary(pool, "2026-12-31")
            .await
            .unwrap()
            .actual_focus_minutes,
        5
    );
    assert_eq!(
        dashboard::summary(pool, "2027-01-01")
            .await
            .unwrap()
            .actual_focus_minutes,
        10
    );
}

#[tokio::test]
async fn cross_week_boundary_and_previous_period_comparison() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;
    let pool = database.pool();

    // 2026-12-27 是周日，2026-12-28 是周一：跨周边界。
    confirmed_focus(
        pool,
        start_input("跨周专注", GENERAL_CATEGORY_ID, None, None),
        &local_iso("2026-12-27", 23, 55, 0),
        &local_iso("2026-12-28", 0, 10, 0),
    )
    .await;

    let previous_week = stats::summary(pool, query("week", "2026-12-21", "2026-12-27"))
        .await
        .unwrap();
    assert_eq!(previous_week.total_minutes, 5);

    let current_week = stats::summary(pool, query("week", "2026-12-28", "2027-01-03"))
        .await
        .unwrap();
    assert_eq!(current_week.total_minutes, 10);
    assert_eq!(current_week.previous_from, "2026-12-21");
    assert_eq!(current_week.previous_to, "2026-12-27");
    assert_eq!(current_week.previous_total_minutes, 5);
    assert_eq!(current_week.delta_minutes, 5);
    assert_eq!(current_week.change_rate, Some(1.0));
}

#[tokio::test]
async fn rounding_once_and_pause_needs_review_discarded_are_excluded() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;
    let pool = database.pool();

    // 171 秒 + 30 秒 = 201 秒，统一汇总后显示 3 分钟。
    confirmed_focus(
        pool,
        start_input("片段一", GENERAL_CATEGORY_ID, None, None),
        &local_iso("2026-12-10", 9, 0, 0),
        &local_iso("2026-12-10", 9, 2, 51),
    )
    .await;
    // 暂停片段保留在第一个会话中，不计入投入。
    confirmed_focus(
        pool,
        start_input("片段二", GENERAL_CATEGORY_ID, None, None),
        &local_iso("2026-12-10", 10, 0, 0),
        &local_iso("2026-12-10", 10, 0, 30),
    )
    .await;

    // 异常中断：needs_review 的临时 Focus 不进入正式统计。
    let abnormal = timer_service::start_at(
        pool,
        start_input("待核对活动", GENERAL_CATEGORY_ID, None, None),
        &local_iso("2026-12-10", 11, 0, 0),
    )
    .await
    .unwrap();
    let _abnormal_id = abnormal.active_session.as_ref().unwrap().session.id.clone();
    timer_service::recover_on_startup_at(pool, &local_iso("2026-12-10", 11, 10, 0))
        .await
        .unwrap();

    // 放弃的核对记录同样被排除。
    let discarded = timer_service::start_at(
        pool,
        start_input("放弃活动", GENERAL_CATEGORY_ID, None, None),
        &local_iso("2026-12-10", 12, 0, 0),
    )
    .await
    .unwrap();
    let discarded_id = discarded.active_session.as_ref().unwrap().session.id.clone();
    timer_service::recover_on_startup_at(pool, &local_iso("2026-12-10", 12, 5, 0))
        .await
        .unwrap();
    timer_service::resolve_recovery_at(
        pool,
        RecoveryResolutionInput {
            session_id: discarded_id,
            actual_ended_at: local_iso("2026-12-10", 12, 5, 0),
            resolution: "discard".to_string(),
        },
        &local_iso("2026-12-10", 12, 6, 0),
    )
    .await
    .unwrap();

    let summary = stats::summary(pool, query("day", "2026-12-10", "2026-12-10"))
        .await
        .unwrap();
    assert_eq!(summary.total_seconds, 201);
    assert_eq!(summary.total_minutes, 3, "先汇总秒数再取整，不能逐段得到 2 分钟");
    assert_eq!(
        summary.series.iter().map(|point| point.seconds).sum::<i64>(),
        201
    );
    assert!(summary.has_data);

    assert_eq!(
        dashboard::summary(pool, "2026-12-10")
            .await
            .unwrap()
            .actual_focus_minutes,
        3
    );
}

#[tokio::test]
async fn previous_period_zero_current_empty_and_planned_minutes_are_separated() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;
    let pool = database.pool();

    // 当前日有数据、上一日为零：没有增长率，只展示绝对变化。
    confirmed_focus(
        pool,
        start_input("有数据的一天", GENERAL_CATEGORY_ID, None, None),
        &local_iso("2026-12-10", 9, 0, 0),
        &local_iso("2026-12-10", 9, 10, 0),
    )
    .await;

    let summary = stats::summary(pool, query("day", "2026-12-10", "2026-12-10"))
        .await
        .unwrap();
    assert_eq!(summary.previous_total_minutes, 0);
    assert_eq!(summary.change_rate, None, "上一周期为零时不产生无意义增长率");
    assert_eq!(summary.delta_minutes, 10);

    // 上一日有数据、当前日为零。
    let empty_day = stats::summary(pool, query("day", "2026-12-11", "2026-12-11"))
        .await
        .unwrap();
    assert_eq!(empty_day.total_minutes, 0);
    assert!(!empty_day.has_data);
    assert_eq!(empty_day.previous_total_minutes, 10);
    assert_eq!(empty_day.change_rate, Some(-1.0));

    // 两个周期都为零。
    let both_empty = stats::summary(pool, query("day", "2026-12-20", "2026-12-20"))
        .await
        .unwrap();
    assert_eq!(both_empty.change_rate, None);
    assert_eq!(both_empty.delta_seconds, 0);
    assert!(!both_empty.has_data);

    // 计划时长单独统计，不含已取消任务。
    tasks::create(
        pool,
        TaskCreateInput {
            title: "计划任务".to_string(),
            description: None,
            category_id: None,
            learning_topic_id: None,
            project_id: None,
            project_phase_id: None,
            due_date: None,
            scheduled_start_at: Some(local_iso("2026-12-10", 14, 0, 0)),
            estimated_duration_minutes: Some(45),
            recurrence_rule_id: None,
            occurrence_date: None,
            sort_order: None,
        },
    )
    .await
    .unwrap();
    let cancelled = tasks::create(
        pool,
        TaskCreateInput {
            title: "已取消计划".to_string(),
            description: None,
            category_id: None,
            learning_topic_id: None,
            project_id: None,
            project_phase_id: None,
            due_date: None,
            scheduled_start_at: Some(local_iso("2026-12-10", 16, 0, 0)),
            estimated_duration_minutes: Some(30),
            recurrence_rule_id: None,
            occurrence_date: None,
            sort_order: None,
        },
    )
    .await
    .unwrap();
    tasks::set_status(pool, &cancelled.id, "cancelled")
        .await
        .unwrap();

    let planned = stats::summary(pool, query("day", "2026-12-10", "2026-12-10"))
        .await
        .unwrap();
    assert_eq!(planned.planned_minutes, 45, "计划时长与实际投入分开");
    assert_eq!(planned.total_minutes, 10);
}

#[tokio::test]
async fn records_drill_down_matches_chart_bucket_and_three_dimensions() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;
    let pool = database.pool();

    let topic = learning::create_topic(
        pool,
        LearningTopicInput {
            name: "明细学习方向".to_string(),
            color: None,
        },
    )
    .await
    .unwrap();
    let project = projects::create(
        pool,
        ProjectCreateInput {
            name: "明细项目".to_string(),
            description: None,
        },
    )
    .await
    .unwrap();

    confirmed_focus(
        pool,
        start_input(
            "带维度跨日",
            LEARNING_CATEGORY_ID,
            Some(topic.id.clone()),
            Some(project.id.clone()),
        ),
        &local_iso("2026-12-31", 23, 55, 0),
        &local_iso("2027-01-01", 0, 10, 0),
    )
    .await;
    // 同一本地日、未关联学习方向与项目的 10 分钟。
    confirmed_focus(
        pool,
        start_input("无维度活动", GENERAL_CATEGORY_ID, None, None),
        &local_iso("2026-12-31", 10, 0, 0),
        &local_iso("2026-12-31", 10, 10, 0),
    )
    .await;

    let day_summary = stats::summary(pool, query("day", "2026-12-31", "2026-12-31"))
        .await
        .unwrap();
    let learning_bucket = day_summary
        .categories
        .iter()
        .find(|bucket| bucket.id.as_deref() == Some(LEARNING_CATEGORY_ID))
        .unwrap();
    assert_eq!(learning_bucket.seconds, 300);

    let records = stats::records(
        pool,
        records_query(
            "category",
            "2026-12-31",
            "2026-12-31",
            Some(LEARNING_CATEGORY_ID),
        ),
    )
    .await
    .unwrap();
    assert_eq!(records.total_seconds, learning_bucket.seconds);
    assert_eq!(records.total_minutes, learning_bucket.minutes);
    assert_eq!(records.records.len(), 1);
    assert_eq!(records.records[0].seconds, 300, "跨日记录按当天范围裁剪");
    assert_eq!(records.records[0].minutes, 5);

    let topic_records = stats::records(
        pool,
        records_query("learning_topic", "2026-12-31", "2026-12-31", Some(&topic.id)),
    )
    .await
    .unwrap();
    assert_eq!(topic_records.total_seconds, 300);

    let unassigned_topics = stats::records(
        pool,
        records_query("learning_topic", "2026-12-31", "2026-12-31", None),
    )
    .await
    .unwrap();
    assert_eq!(unassigned_topics.total_seconds, 600, "未关联学习方向的活动");

    let project_records = stats::records(
        pool,
        records_query("project", "2026-12-31", "2026-12-31", Some(&project.id)),
    )
    .await
    .unwrap();
    assert_eq!(project_records.total_seconds, 300);

    let all_records = stats::records(
        pool,
        records_query("all", "2026-12-31", "2026-12-31", None),
    )
    .await
    .unwrap();
    assert_eq!(
        all_records.total_seconds,
        day_summary.total_seconds,
        "全部记录与图表总量一致"
    );
    assert_eq!(all_records.records.len(), 2);
}
