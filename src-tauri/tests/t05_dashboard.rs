// T05 首页与日程验证：全部使用固定日期和独立临时文件数据库，不修改系统时间。
// 覆盖：时间块排序与区域归属、截止日期任务不伪装时间块、重复实例按需生成且幂等、
// 下一步规则与改期联动、近期待办、本地日期边界、完成数、实际投入与提醒。

use chrono::{Datelike, Local, NaiveDate, SecondsFormat, TimeZone, Utc};
use personal_life_hub_lib::db::models::{
    RecurrenceRuleInput, ReminderInput, Task, TaskCreateInput, TaskListFilter, TaskUpdateInput,
    TimeSegmentInput, TimeSessionInput,
};
use personal_life_hub_lib::db::{dashboard, recurrence, reminders, tasks, timer, AppError, Db};

const GENERAL_CATEGORY_ID: &str = "6f1a1f2c-7d4e-4c1a-9b3e-000000000004";

fn database_file(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().join("data").join("personal_life_hub.db")
}

async fn open(dir: &tempfile::TempDir) -> Db {
    Db::connect(database_file(dir)).await.unwrap()
}

/// 本地日期时间 → UTC RFC 3339（秒级），与任务存储格式一致。
fn local_iso(date: &str, hour: u32, minute: u32) -> String {
    let day = NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap();
    let local = Local
        .with_ymd_and_hms(day.year(), day.month(), day.day(), hour, minute, 0)
        .single()
        .unwrap();
    local
        .with_timezone(&Utc)
        .to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn task_input(
    title: &str,
    due_date: Option<&str>,
    scheduled_start_at: Option<String>,
    estimated_duration_minutes: Option<i64>,
) -> TaskCreateInput {
    TaskCreateInput {
        title: title.to_string(),
        description: None,
        category_id: None,
        learning_topic_id: None,
        project_id: None,
        project_phase_id: None,
        due_date: due_date.map(str::to_string),
        scheduled_start_at,
        estimated_duration_minutes,
        recurrence_rule_id: None,
        occurrence_date: None,
        sort_order: None,
    }
}

async fn create_task(
    pool: &sqlx::SqlitePool,
    title: &str,
    due_date: Option<&str>,
    scheduled_start_at: Option<String>,
    estimated_duration_minutes: Option<i64>,
) -> Task {
    tasks::create(
        pool,
        task_input(
            title,
            due_date,
            scheduled_start_at,
            estimated_duration_minutes,
        ),
    )
    .await
    .unwrap()
}

fn rule_input(title: &str, frequency: &str, start_date: &str) -> RecurrenceRuleInput {
    RecurrenceRuleInput {
        title: title.to_string(),
        description: None,
        frequency: frequency.to_string(),
        weekdays_mask: None,
        start_date: start_date.to_string(),
        end_date: None,
        category_id: None,
        learning_topic_id: None,
        project_id: None,
        project_phase_id: None,
        estimated_duration_minutes: None,
        is_active: Some(true),
    }
}

async fn reschedule(
    pool: &sqlx::SqlitePool,
    task: &Task,
    scheduled_start_at: Option<String>,
    estimated_duration_minutes: Option<i64>,
) -> Task {
    tasks::update(
        pool,
        &task.id,
        TaskUpdateInput {
            title: task.title.clone(),
            description: task.description.clone(),
            category_id: task.category_id.clone(),
            learning_topic_id: task.learning_topic_id.clone(),
            project_id: task.project_id.clone(),
            project_phase_id: task.project_phase_id.clone(),
            due_date: task.due_date.clone(),
            scheduled_start_at,
            estimated_duration_minutes,
            sort_order: Some(task.sort_order),
        },
    )
    .await
    .unwrap()
}

fn titles(tasks: &[Task]) -> Vec<String> {
    tasks.iter().map(|task| task.title.clone()).collect()
}

async fn occurrence_count(pool: &sqlx::SqlitePool, date: &str) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE occurrence_date = ?")
        .bind(date)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn timeline_orders_by_plan_time_and_keeps_due_only_tasks_out() {
    let dir = tempfile::tempdir().unwrap();
    let db = open(&dir).await;
    let pool = db.pool();
    let date = "2026-12-07";

    // 录入顺序与开始时间相反：先建下午，再建上午。
    create_task(pool, "晚块", None, Some(local_iso(date, 14, 0)), Some(45)).await;
    create_task(pool, "早块", None, Some(local_iso(date, 9, 0)), Some(90)).await;
    let due_only = create_task(pool, "当天截止", Some(date), None, None).await;
    let mixed = create_task(
        pool,
        "截止兼时间块",
        Some(date),
        Some(local_iso(date, 11, 0)),
        Some(30),
    )
    .await;
    let rule = recurrence::create(pool, rule_input("每日待办", "daily", date))
        .await
        .unwrap();

    let summary = dashboard::summary(pool, date).await.unwrap();

    assert_eq!(titles(&summary.timeline), vec!["早块", "截止兼时间块", "晚块"]);
    assert_eq!(summary.timeline[0].estimated_duration_minutes, Some(90));
    assert_eq!(summary.planned_minutes, 165);
    assert_eq!(summary.next_step.unwrap().title, "早块");

    // 只有截止日期进入待办区域；同时有截止日期和执行时间的任务只进入时间轴。
    assert!(summary.today_items.iter().any(|task| task.id == due_only.id));
    assert!(!summary.today_items.iter().any(|task| task.id == mixed.id));
    assert!(!summary.timeline.iter().any(|task| task.id == due_only.id));

    // 直接打开首页即可看到当天重复实例，且重复查询不会重复生成。
    assert_eq!(
        summary
            .today_items
            .iter()
            .filter(|task| task.recurrence_rule_id.as_deref() == Some(rule.id.as_str()))
            .count(),
        1
    );
    let again = dashboard::summary(pool, date).await.unwrap();
    assert_eq!(occurrence_count(pool, date).await, 1);
    assert_eq!(
        again
            .today_items
            .iter()
            .filter(|task| task.recurrence_rule_id.as_deref() == Some(rule.id.as_str()))
            .count(),
        1
    );
}

#[tokio::test]
async fn next_step_follows_status_and_rescheduling() {
    let dir = tempfile::tempdir().unwrap();
    let db = open(&dir).await;
    let pool = db.pool();
    let today = "2026-12-07";
    let tomorrow = "2026-12-08";

    let early = create_task(pool, "早块", None, Some(local_iso(today, 9, 0)), Some(60)).await;
    let late = create_task(pool, "晚块", None, Some(local_iso(today, 14, 0)), Some(60)).await;
    create_task(pool, "当天截止", Some(today), None, None).await;

    assert_eq!(
        dashboard::summary(pool, today)
            .await
            .unwrap()
            .next_step
            .unwrap()
            .title,
        "早块"
    );

    // 进行中的任务优先于更早的计划时间。
    tasks::set_status(pool, &late.id, "in_progress").await.unwrap();
    assert_eq!(
        dashboard::summary(pool, today)
            .await
            .unwrap()
            .next_step
            .unwrap()
            .title,
        "晚块"
    );

    // 回到待办后完成早块，下一步移动到晚块。
    tasks::set_status(pool, &late.id, "todo").await.unwrap();
    tasks::set_status(pool, &early.id, "completed")
        .await
        .unwrap();
    assert_eq!(
        dashboard::summary(pool, today)
            .await
            .unwrap()
            .next_step
            .unwrap()
            .title,
        "晚块"
    );

    // 把早块改到明天：今天时间轴移除，明天只出现一次，下一步随之更新。
    reschedule(pool, &early, Some(local_iso(tomorrow, 9, 0)), Some(60)).await;

    let today_summary = dashboard::summary(pool, today).await.unwrap();
    assert_eq!(titles(&today_summary.timeline), vec!["晚块"]);
    assert!(!today_summary.timeline.iter().any(|task| task.id == early.id));

    let tomorrow_summary = dashboard::summary(pool, tomorrow).await.unwrap();
    assert_eq!(
        tomorrow_summary
            .timeline
            .iter()
            .filter(|task| task.id == early.id)
            .count(),
        1
    );
    // 早上改到明天后已完成，今天只剩晚块，下一步仍指向晚块。
    assert_eq!(today_summary.next_step.as_ref().unwrap().title, "晚块");

    // 晚块也完成后，下一步回落到当天截止任务。
    tasks::set_status(pool, &late.id, "completed")
        .await
        .unwrap();
    assert_eq!(
        dashboard::summary(pool, today)
            .await
            .unwrap()
            .next_step
            .unwrap()
            .title,
        "当天截止"
    );

    // 再次查询明天不会重复生成或复制时间块。
    let tomorrow_again = dashboard::summary(pool, tomorrow).await.unwrap();
    assert_eq!(
        tomorrow_again
            .timeline
            .iter()
            .filter(|task| task.id == early.id)
            .count(),
        1
    );
}

#[tokio::test]
async fn upcoming_due_lists_overdue_and_future_but_not_today() {
    let dir = tempfile::tempdir().unwrap();
    let db = open(&dir).await;
    let pool = db.pool();
    let today = "2026-12-07";

    let overdue = create_task(pool, "已延期", Some("2026-12-05"), None, None).await;
    let future = create_task(pool, "未来截止", Some("2026-12-10"), None, None).await;
    let due_today = create_task(pool, "当天截止", Some(today), None, None).await;
    let completed = create_task(pool, "未来已完成", Some("2026-12-09"), None, None).await;
    tasks::set_status(pool, &completed.id, "completed")
        .await
        .unwrap();

    let summary = dashboard::summary(pool, today).await.unwrap();
    assert_eq!(titles(&summary.upcoming_due), vec!["已延期", "未来截止"]);
    assert!(summary
        .today_items
        .iter()
        .any(|task| task.id == due_today.id));
    assert!(!summary
        .upcoming_due
        .iter()
        .any(|task| task.id == due_today.id));
    assert!(!summary
        .upcoming_due
        .iter()
        .any(|task| task.id == completed.id));
    assert!(summary.next_step.is_some());
    let _ = (overdue.id, future.id);
}

#[tokio::test]
async fn local_day_boundary_separates_midnight_blocks_and_instances() {
    let dir = tempfile::tempdir().unwrap();
    let db = open(&dir).await;
    let pool = db.pool();
    let first_day = "2026-12-07";
    let second_day = "2026-12-08";

    create_task(
        pool,
        "午夜前",
        None,
        Some(local_iso(first_day, 23, 59)),
        Some(30),
    )
    .await;
    create_task(
        pool,
        "午夜后",
        None,
        Some(local_iso(second_day, 0, 1)),
        Some(30),
    )
    .await;
    recurrence::create(pool, rule_input("跨天待办", "daily", first_day))
        .await
        .unwrap();

    let before = dashboard::summary(pool, first_day).await.unwrap();
    assert_eq!(titles(&before.timeline), vec!["午夜前"]);
    assert_eq!(occurrence_count(pool, first_day).await, 1);

    let after = dashboard::summary(pool, second_day).await.unwrap();
    assert_eq!(titles(&after.timeline), vec!["午夜后"]);
    assert_eq!(occurrence_count(pool, second_day).await, 1);

    // 次日重复实例与其他日期一起更新，再次查询不重复生成。
    let after_again = dashboard::summary(pool, second_day).await.unwrap();
    assert_eq!(occurrence_count(pool, first_day).await, 1);
    assert_eq!(occurrence_count(pool, second_day).await, 1);
    assert_eq!(
        after_again
            .today_items
            .iter()
            .filter(|task| task.recurrence_rule_id.is_some())
            .count(),
        1
    );
}

#[tokio::test]
async fn completed_count_focus_minutes_and_current_activity_use_real_records() {
    let dir = tempfile::tempdir().unwrap();
    let db = open(&dir).await;
    let pool = db.pool();
    let date = "2026-12-07";
    let other = "2026-12-06";

    let task = create_task(pool, "已完成任务", Some(date), None, None).await;
    sqlx::query("UPDATE tasks SET status = 'completed', completed_at = ? WHERE id = ?")
        .bind(local_iso(date, 10, 0))
        .bind(&task.id)
        .execute(pool)
        .await
        .unwrap();

    // 已确认 focus：09:00–10:30，共 90 分钟；临时片段不计入实际投入。
    let session = timer::create_session(
        pool,
        TimeSessionInput {
            title: "专注学习".to_string(),
            task_id: Some(task.id.clone()),
            category_id: GENERAL_CATEGORY_ID.to_string(),
            learning_topic_id: None,
            project_id: None,
            project_phase_id: None,
            started_at: Some(local_iso(date, 9, 0)),
        },
    )
    .await
    .unwrap();

    let segment = timer::create_segment(
        pool,
        TimeSegmentInput {
            session_id: session.id.clone(),
            segment_type: "focus".to_string(),
            started_at: Some(local_iso(date, 9, 0)),
            pause_reason: None,
            is_provisional: Some(false),
        },
    )
    .await
    .unwrap();
    timer::end_segment(pool, &segment.id, &local_iso(date, 10, 30))
        .await
        .unwrap();

    let provisional = timer::create_segment(
        pool,
        TimeSegmentInput {
            session_id: session.id.clone(),
            segment_type: "focus".to_string(),
            started_at: Some(local_iso(date, 8, 0)),
            pause_reason: None,
            is_provisional: Some(true),
        },
    )
    .await
    .unwrap();
    timer::end_segment(pool, &provisional.id, &local_iso(date, 8, 40))
        .await
        .unwrap();

    reminders::create(
        pool,
        ReminderInput {
            task_id: task.id.clone(),
            remind_at: local_iso(date, 12, 0),
        },
    )
    .await
    .unwrap();

    let summary = dashboard::summary(pool, date).await.unwrap();
    assert_eq!(summary.completed_today, 1);
    assert_eq!(summary.actual_focus_minutes, 90);
    assert_eq!(summary.planned_minutes, 0);
    assert_eq!(
        summary.current_session.as_ref().map(|item| item.title.as_str()),
        Some("专注学习")
    );
    assert_eq!(summary.reminders.len(), 1);
    assert_eq!(summary.reminders[0].task_title, "已完成任务");

    let other_summary = dashboard::summary(pool, other).await.unwrap();
    assert_eq!(other_summary.completed_today, 0);
    assert_eq!(other_summary.actual_focus_minutes, 0);
}

#[tokio::test]
async fn invalid_date_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let db = open(&dir).await;

    let error = dashboard::summary(db.pool(), "2026/12/07").await.unwrap_err();
    assert!(matches!(error, AppError::Validation(_)));
}

#[allow(dead_code)]
async fn all_tasks(pool: &sqlx::SqlitePool) -> Vec<Task> {
    tasks::list(
        pool,
        TaskListFilter {
            include_completed: Some(true),
            ..Default::default()
        },
    )
    .await
    .unwrap()
}
