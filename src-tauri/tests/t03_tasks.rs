// T03 任务管理验证：全部使用独立临时文件数据库，不触碰用户日常数据目录。
// 覆盖：Inbox 任务、截止日期任务、时间块任务、两者并存与清除安排、
// 六种状态（已延期为派生状态）、取消与删除的区别、分类失效提示、重启读回。

use personal_life_hub_lib::db::models::{
    LearningTopicInput, TaskCreateInput, TaskListFilter, TaskUpdateInput,
};
use personal_life_hub_lib::db::{learning, tasks, AppError, Db};

const LEARNING_CATEGORY_ID: &str = "6f1a1f2c-7d4e-4c1a-9b3e-000000000001";
const GENERAL_CATEGORY_ID: &str = "6f1a1f2c-7d4e-4c1a-9b3e-000000000004";

fn database_file(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().join("data").join("personal_life_hub.db")
}

async fn open(dir: &tempfile::TempDir) -> Db {
    Db::connect(database_file(dir)).await.unwrap()
}

async fn count_tasks(pool: &sqlx::SqlitePool) -> i64 {
    sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tasks")
        .fetch_one(pool)
        .await
        .unwrap()
}

fn task_input(title: &str) -> TaskCreateInput {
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
    }
}

fn update_input(title: &str) -> TaskUpdateInput {
    TaskUpdateInput {
        title: title.to_string(),
        description: None,
        category_id: None,
        learning_topic_id: None,
        project_id: None,
        project_phase_id: None,
        due_date: None,
        scheduled_start_at: None,
        estimated_duration_minutes: None,
        sort_order: None,
    }
}

async fn all_tasks(pool: &sqlx::SqlitePool) -> Vec<personal_life_hub_lib::db::models::Task> {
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

#[tokio::test]
async fn inbox_task_arranges_and_returns_as_single_record() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    // 只填标题即可保存到 Inbox。
    let task = tasks::create(database.pool(), task_input("复习 Java"))
        .await
        .unwrap();
    assert_eq!(task.status, "todo");
    assert_eq!(task.due_date, None);
    assert_eq!(task.scheduled_start_at, None);
    assert_eq!(task.estimated_duration_minutes, None);
    assert_eq!(count_tasks(database.pool()).await, 1);

    // 安排为时间块：仍是同一条记录。
    let mut schedule = update_input("复习 Java");
    schedule.scheduled_start_at = Some("2026-12-08T01:00:00Z".to_string());
    schedule.estimated_duration_minutes = Some(120);
    let scheduled = tasks::update(database.pool(), &task.id, schedule)
        .await
        .unwrap();
    assert_eq!(scheduled.id, task.id);
    assert_eq!(scheduled.estimated_duration_minutes, Some(120));
    assert_eq!(count_tasks(database.pool()).await, 1);

    // 再加截止日期：截止日期与时间块并存。
    let mut both = update_input("复习 Java");
    both.due_date = Some("2026-12-10".to_string());
    both.scheduled_start_at = Some("2026-12-08T01:00:00Z".to_string());
    both.estimated_duration_minutes = Some(120);
    let combined = tasks::update(database.pool(), &task.id, both)
        .await
        .unwrap();
    assert_eq!(combined.id, task.id);
    assert_eq!(combined.due_date.as_deref(), Some("2026-12-10"));
    assert_eq!(combined.estimated_duration_minutes, Some(120));

    // 清除全部安排：回到无日期、无时间的 Inbox 状态。
    let cleared = tasks::update(database.pool(), &task.id, update_input("复习 Java"))
        .await
        .unwrap();
    assert_eq!(cleared.id, task.id);
    assert_eq!(cleared.due_date, None);
    assert_eq!(cleared.scheduled_start_at, None);
    assert_eq!(cleared.estimated_duration_minutes, None);
    assert_eq!(count_tasks(database.pool()).await, 1, "不应复制出第二条任务");

    let listed = all_tasks(database.pool()).await;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, task.id);
}

#[tokio::test]
async fn due_date_only_task_does_not_occupy_timeline() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let mut input = task_input("提交课程报告");
    input.due_date = Some("2026-12-20".to_string());
    let task = tasks::create(database.pool(), input).await.unwrap();

    assert_eq!(task.due_date.as_deref(), Some("2026-12-20"));
    assert_eq!(task.scheduled_start_at, None);
    assert_eq!(task.estimated_duration_minutes, None);

    // 仅截止日期不构成时间块，不应被时间块校验拦截。
    let timeline = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM tasks WHERE scheduled_start_at IS NOT NULL",
    )
    .fetch_one(database.pool())
    .await
    .unwrap();
    assert_eq!(timeline, 0);
}

#[tokio::test]
async fn incomplete_time_block_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    // 只填开始时间。
    let mut only_start = task_input("缺少时长");
    only_start.scheduled_start_at = Some("2026-12-08T01:00:00Z".to_string());
    assert_eq!(
        tasks::create(database.pool(), only_start)
            .await
            .unwrap_err()
            .code(),
        "INVALID_TASK_SCHEDULE"
    );

    // 只填预计时长。
    let mut only_duration = task_input("缺少开始时间");
    only_duration.estimated_duration_minutes = Some(60);
    assert_eq!(
        tasks::create(database.pool(), only_duration)
            .await
            .unwrap_err()
            .code(),
        "INVALID_TASK_SCHEDULE"
    );

    // 时长为 0 或负数。
    let mut zero = task_input("零时长");
    zero.scheduled_start_at = Some("2026-12-08T01:00:00Z".to_string());
    zero.estimated_duration_minutes = Some(0);
    assert_eq!(
        tasks::create(database.pool(), zero).await.unwrap_err().code(),
        "INVALID_TASK_SCHEDULE"
    );

    let mut negative = task_input("负时长");
    negative.scheduled_start_at = Some("2026-12-08T01:00:00Z".to_string());
    negative.estimated_duration_minutes = Some(-30);
    assert_eq!(
        tasks::create(database.pool(), negative)
            .await
            .unwrap_err()
            .code(),
        "INVALID_TASK_SCHEDULE"
    );

    assert_eq!(count_tasks(database.pool()).await, 0, "非法时间块不得落库");
}

#[tokio::test]
async fn status_flow_and_overdue_is_derived_not_persisted() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    // 已过去的截止日期：仍然保留在未完成待办中（逾期不自动消失）。
    let mut input = task_input("逾期未完成的作业");
    input.due_date = Some("2020-01-01".to_string());
    let task = tasks::create(database.pool(), input).await.unwrap();

    let pending = tasks::list(database.pool(), TaskListFilter::default())
        .await
        .unwrap();
    assert_eq!(pending.len(), 1, "逾期未完成任务仍在待办列表");

    let in_progress = tasks::set_status(database.pool(), &task.id, "in_progress")
        .await
        .unwrap();
    assert_eq!(in_progress.status, "in_progress");
    assert!(in_progress.completed_at.is_none());

    let partial = tasks::set_status(database.pool(), &task.id, "partially_completed")
        .await
        .unwrap();
    assert_eq!(partial.status, "partially_completed");

    let completed = tasks::set_status(database.pool(), &task.id, "completed")
        .await
        .unwrap();
    assert_eq!(completed.status, "completed");
    assert!(completed.completed_at.is_some());

    // 重新打开任务时清空完成时间。
    let reopened = tasks::set_status(database.pool(), &task.id, "todo")
        .await
        .unwrap();
    assert_eq!(reopened.status, "todo");
    assert!(reopened.completed_at.is_none());

    // 已延期是展示层派生状态，不允许写入数据库。
    let error = tasks::set_status(database.pool(), &task.id, "overdue")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "VALIDATION_ERROR");
}

#[tokio::test]
async fn cancel_and_delete_have_distinct_results() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let cancel_target = tasks::create(database.pool(), task_input("要取消的任务"))
        .await
        .unwrap();
    let cancelled = tasks::set_status(database.pool(), &cancel_target.id, "cancelled")
        .await
        .unwrap();
    assert_eq!(cancelled.status, "cancelled");
    assert_eq!(
        tasks::get(database.pool(), &cancel_target.id)
            .await
            .unwrap()
            .id,
        cancel_target.id,
        "取消后记录仍然存在"
    );

    let delete_target = tasks::create(database.pool(), task_input("要删除的任务"))
        .await
        .unwrap();
    tasks::delete(database.pool(), &delete_target.id)
        .await
        .unwrap();
    assert!(matches!(
        tasks::get(database.pool(), &delete_target.id).await,
        Err(AppError::TaskNotFound)
    ));

    // 默认列表排除已完成/已取消，历史视图可显式包含。
    let default_list = tasks::list(database.pool(), TaskListFilter::default())
        .await
        .unwrap();
    assert!(default_list.is_empty());

    let history = all_tasks(database.pool()).await;
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].status, "cancelled");
    assert_eq!(count_tasks(database.pool()).await, 1);
}

#[tokio::test]
async fn missing_category_is_reported_before_topic_validation() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let topic = learning::create_topic(
        database.pool(),
        LearningTopicInput {
            name: "Java".to_string(),
            color: None,
        },
    )
    .await
    .unwrap();

    // 分类已失效 + 学习方向同时存在：优先提示分类失效（T02 遗留问题复核）。
    let mut invalid = task_input("分类已失效的任务");
    invalid.category_id = Some("category-was-removed".to_string());
    invalid.learning_topic_id = Some(topic.id.clone());
    let error = tasks::create(database.pool(), invalid).await.unwrap_err();
    assert_eq!(error.code(), "CATEGORY_NOT_FOUND");
    assert!(error.to_string().contains("重新选择"));

    // 更新路径使用同样的校验，且失败不改动原记录。
    let task = tasks::create(database.pool(), task_input("保留输入的任务"))
        .await
        .unwrap();
    let mut update = update_input("保留输入的任务");
    update.category_id = Some("category-was-removed".to_string());
    let error = tasks::update(database.pool(), &task.id, update)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "CATEGORY_NOT_FOUND");

    let after = tasks::get(database.pool(), &task.id).await.unwrap();
    assert_eq!(after.category_id, None);
    assert_eq!(count_tasks(database.pool()).await, 1);
}

#[tokio::test]
async fn learning_topic_still_requires_learning_category() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let topic = learning::create_topic(
        database.pool(),
        LearningTopicInput {
            name: "六级英语".to_string(),
            color: None,
        },
    )
    .await
    .unwrap();

    let mut wrong = task_input("错误关联");
    wrong.category_id = Some(GENERAL_CATEGORY_ID.to_string());
    wrong.learning_topic_id = Some(topic.id.clone());
    assert_eq!(
        tasks::create(database.pool(), wrong).await.unwrap_err().code(),
        "LEARNING_TOPIC_REQUIRED"
    );

    let mut right = task_input("复习六级");
    right.category_id = Some(LEARNING_CATEGORY_ID.to_string());
    right.learning_topic_id = Some(topic.id.clone());
    let task = tasks::create(database.pool(), right).await.unwrap();
    assert_eq!(task.learning_topic_id.as_deref(), Some(topic.id.as_str()));

    // 学习方向可以留空。
    let mut plain = task_input("学习任务无方向");
    plain.category_id = Some(LEARNING_CATEGORY_ID.to_string());
    tasks::create(database.pool(), plain).await.unwrap();
}

#[tokio::test]
async fn task_fields_and_status_survive_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let topic = learning::create_topic(
        database.pool(),
        LearningTopicInput {
            name: "数据结构".to_string(),
            color: None,
        },
    )
    .await
    .unwrap();

    let mut input = task_input("T03-重启读回-9c6e");
    input.description = Some("用于验证关闭数据库后字段与状态仍然存在".to_string());
    input.category_id = Some(LEARNING_CATEGORY_ID.to_string());
    input.learning_topic_id = Some(topic.id.clone());
    input.due_date = Some("2026-12-31".to_string());
    input.scheduled_start_at = Some("2026-12-30T06:30:00Z".to_string());
    input.estimated_duration_minutes = Some(75);
    let task = tasks::create(database.pool(), input).await.unwrap();

    tasks::set_status(database.pool(), &task.id, "partially_completed")
        .await
        .unwrap();

    database.close().await;

    let reopened = open(&dir).await;
    let loaded = tasks::get(reopened.pool(), &task.id).await.unwrap();
    assert_eq!(loaded.title, "T03-重启读回-9c6e");
    assert_eq!(loaded.status, "partially_completed");
    assert_eq!(loaded.due_date.as_deref(), Some("2026-12-31"));
    assert_eq!(
        loaded.scheduled_start_at.as_deref(),
        Some("2026-12-30T06:30:00Z")
    );
    assert_eq!(loaded.estimated_duration_minutes, Some(75));
    assert_eq!(
        loaded.learning_topic_id.as_deref(),
        Some(topic.id.as_str())
    );
    assert_eq!(loaded.description.as_deref(), Some("用于验证关闭数据库后字段与状态仍然存在"));

    let listed = all_tasks(reopened.pool()).await;
    assert_eq!(listed.len(), 1, "重启后不应出现重复记录");
    assert_eq!(listed[0].id, task.id);
}
