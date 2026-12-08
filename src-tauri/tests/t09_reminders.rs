// T09 提醒验证：全部使用独立临时文件数据库，不触碰用户日常数据目录。
// 覆盖：改期后旧时间不再触发、取消后不再发送、重复扫描只触发一次、
// 通知调用失败的回退与反馈、应用重启后「已错过」与「尚未到期」两类提醒的处理。

use personal_life_hub_lib::db::models::{ReminderInput, Task, TaskCreateInput};
use personal_life_hub_lib::db::{reminders, tasks, Db};

fn database_file(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().join("data").join("personal_life_hub.db")
}

async fn open(dir: &tempfile::TempDir) -> Db {
    Db::connect(database_file(dir)).await.unwrap()
}

async fn create_task(pool: &sqlx::SqlitePool, title: &str) -> Task {
    tasks::create(
        pool,
        TaskCreateInput {
            title: title.to_string(),
            description: None,
            category_id: None,
            learning_topic_id: None,
            project_id: None,
            project_phase_id: None,
            due_date: None,
            scheduled_start_at: None,
            estimated_duration_minutes: None,
            recurrence_rule_id: None,
            occurrence_date: None,
            sort_order: None,
        },
    )
    .await
    .unwrap()
}

async fn create_reminder(
    pool: &sqlx::SqlitePool,
    task_id: &str,
    remind_at: &str,
) -> personal_life_hub_lib::db::models::Reminder {
    reminders::create(
        pool,
        ReminderInput {
            task_id: task_id.to_string(),
            remind_at: remind_at.to_string(),
        },
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn reschedule_makes_old_time_stop_firing_and_new_time_fire_once() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;
    let pool = database.pool();

    let task = create_task(pool, "改期测试").await;
    let reminder = create_reminder(pool, &task.id, "2026-12-08T10:00:00Z").await;

    reminders::reschedule(pool, &reminder.id, "2026-12-08T11:00:00Z")
        .await
        .unwrap();

    // 旧时间已过：改期后不应触发。
    let old_scan = reminders::dispatch_due_at(
        pool,
        "2026-12-08T10:30:00Z",
        20,
        |_| true,
        |item| {
            panic!("旧时间不应触发通知：{}", item.remind_at);
        },
    )
    .await
    .unwrap();
    assert!(old_scan.fired.is_empty());
    assert!(old_scan.failed.is_empty());
    assert_eq!(reminders::get(pool, &reminder.id).await.unwrap().status, "pending");

    // 新时间到期：只触发一次。
    let new_scan = reminders::dispatch_due_at(
        pool,
        "2026-12-08T11:00:00Z",
        20,
        |_| true,
        |_| Ok(()),
    )
    .await
    .unwrap();
    assert_eq!(new_scan.fired.len(), 1);
    assert_eq!(new_scan.fired[0].id, reminder.id);
    assert_eq!(new_scan.fired[0].notified_at, "2026-12-08T11:00:00Z");

    let notified = reminders::get(pool, &reminder.id).await.unwrap();
    assert_eq!(notified.status, "notified");
    assert_eq!(notified.notified_at.as_deref(), Some("2026-12-08T11:00:00Z"));

    // 重复扫描：同一次提醒不再触发。
    let repeat_scan = reminders::dispatch_due_at(
        pool,
        "2026-12-08T11:05:00Z",
        20,
        |_| true,
        |_| Ok(()),
    )
    .await
    .unwrap();
    assert!(repeat_scan.fired.is_empty());
    assert!(repeat_scan.failed.is_empty());

    // 已触发的提醒不能再改期或取消。
    let reschedule_error = reminders::reschedule(pool, &reminder.id, "2026-12-08T12:00:00Z")
        .await
        .unwrap_err();
    assert_eq!(reschedule_error.code(), "VALIDATION_ERROR");
    let cancel_error = reminders::cancel(pool, &reminder.id).await.unwrap_err();
    assert_eq!(cancel_error.code(), "VALIDATION_ERROR");
}

#[tokio::test]
async fn cancelled_reminder_never_fires() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;
    let pool = database.pool();

    let task = create_task(pool, "取消测试").await;
    let reminder = create_reminder(pool, &task.id, "2026-12-08T10:00:00Z").await;

    let cancelled = reminders::cancel(pool, &reminder.id).await.unwrap();
    assert_eq!(cancelled.status, "cancelled");

    let scan = reminders::dispatch_due_at(
        pool,
        "2026-12-08T10:05:00Z",
        20,
        |_| true,
        |_| {
            panic!("已取消的提醒不应发送通知");
        },
    )
    .await
    .unwrap();
    assert!(scan.fired.is_empty());

    let after = reminders::get(pool, &reminder.id).await.unwrap();
    assert_eq!(after.status, "cancelled");
    assert!(after.notified_at.is_none());
}

#[tokio::test]
async fn notification_failure_keeps_reminder_pending_and_reports_reason() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;
    let pool = database.pool();

    let task = create_task(pool, "通知失败测试").await;
    let reminder = create_reminder(pool, &task.id, "2026-12-08T10:00:00Z").await;

    let failed_scan = reminders::dispatch_due_at(
        pool,
        "2026-12-08T10:00:00Z",
        20,
        |_| true,
        |_| Err("系统通知接口返回失败".to_string()),
    )
    .await
    .unwrap();
    assert!(failed_scan.fired.is_empty());
    assert_eq!(failed_scan.failed.len(), 1);
    assert_eq!(failed_scan.failed[0].id, reminder.id);
    assert!(failed_scan.failed[0].message.contains("系统通知接口返回失败"));

    // 通知失败不消耗这次提醒：回到 pending，等待重试。
    let retry = reminders::get(pool, &reminder.id).await.unwrap();
    assert_eq!(retry.status, "pending");
    assert!(retry.notified_at.is_none());

    let success_scan = reminders::dispatch_due_at(
        pool,
        "2026-12-08T10:01:00Z",
        20,
        |_| true,
        |_| Ok(()),
    )
    .await
    .unwrap();
    assert_eq!(success_scan.fired.len(), 1);
    assert_eq!(
        reminders::get(pool, &reminder.id).await.unwrap().status,
        "notified"
    );
}

#[tokio::test]
async fn restart_marks_overdue_as_missed_and_keeps_future_pending() {
    let dir = tempfile::tempdir().unwrap();

    let task_id;
    let overdue_id;
    let future_id;

    {
        let database = open(&dir).await;
        let pool = database.pool();
        let task = create_task(pool, "重启测试").await;
        task_id = task.id.clone();
        overdue_id = create_reminder(pool, &task_id, "2026-12-08T10:00:00Z")
            .await
            .id;
        future_id = create_reminder(pool, &task_id, "2026-12-08T12:00:00Z")
            .await
            .id;
        database.close().await;
    }

    // 模拟应用重启：同一数据库文件重新打开，先处理退出期间已过期的提醒。
    let database = open(&dir).await;
    let pool = database.pool();

    let missed = reminders::mark_overdue_as_missed(pool, "2026-12-08T10:30:00Z")
        .await
        .unwrap();
    assert_eq!(missed, 1);

    let overdue = reminders::get(pool, &overdue_id).await.unwrap();
    assert_eq!(overdue.status, "missed");
    assert!(overdue.notified_at.is_none());

    let future = reminders::get(pool, &future_id).await.unwrap();
    assert_eq!(future.status, "pending");

    // 启动后的扫描只触发未来到期的提醒，不补弹已错过的旧提醒。
    let scan = reminders::dispatch_due_at(
        pool,
        "2026-12-08T12:00:00Z",
        20,
        |_| true,
        |_| Ok(()),
    )
    .await
    .unwrap();
    assert_eq!(scan.fired.len(), 1);
    assert_eq!(scan.fired[0].id, future_id);
    assert_eq!(
        reminders::get(pool, &overdue_id).await.unwrap().status,
        "missed"
    );
    assert_eq!(
        reminders::get(pool, &future_id).await.unwrap().status,
        "notified"
    );
}

#[tokio::test]
async fn reminder_requires_existing_task_and_prevents_duplicate_time() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;
    let pool = database.pool();

    let missing = reminders::create(
        pool,
        ReminderInput {
            task_id: "task-does-not-exist".to_string(),
            remind_at: "2026-12-08T10:00:00Z".to_string(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(missing.code(), "TASK_NOT_FOUND");

    let task = create_task(pool, "重复时间测试").await;
    create_reminder(pool, &task.id, "2026-12-08T10:00:00Z").await;
    let duplicate = reminders::create(
        pool,
        ReminderInput {
            task_id: task.id.clone(),
            remind_at: "2026-12-08T10:00:00Z".to_string(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(duplicate.code(), "VALIDATION_ERROR");

    // 不存在的提醒改期/取消给出明确错误。
    let not_found = reminders::cancel(pool, "reminder-does-not-exist")
        .await
        .unwrap_err();
    assert_eq!(not_found.code(), "REMINDER_NOT_FOUND");
    let not_found = reminders::reschedule(pool, "reminder-does-not-exist", "2026-12-08T11:00:00Z")
        .await
        .unwrap_err();
    assert_eq!(not_found.code(), "REMINDER_NOT_FOUND");
}
