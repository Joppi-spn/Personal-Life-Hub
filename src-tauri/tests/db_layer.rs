// T02 数据层验证：全部使用临时文件数据库，不触碰用户日常使用的数据目录。
// 覆盖：首次初始化、重复启动幂等、CRUD、重新打开数据库后的持久化、
// 外键/唯一性约束、事务回滚、业务字段校验。

use personal_life_hub_lib::db::{
    categories, learning, projects, recurrence, reminders, settings, tasks, timer, AppError, Db,
};
use personal_life_hub_lib::db::models::{
    CategoryInput, LearningGoalInput, LearningMilestoneInput, LearningTopicInput, ProjectCreateInput,
    ProjectPhaseInput, RecurrenceRuleInput, ReminderInput, TaskCreateInput, TaskListFilter,
    TaskUpdateInput, TimeSegmentInput, TimeSessionInput,
};

const LEARNING_CATEGORY_ID: &str = "6f1a1f2c-7d4e-4c1a-9b3e-000000000001";
const GENERAL_CATEGORY_ID: &str = "6f1a1f2c-7d4e-4c1a-9b3e-000000000003";

fn database_file(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().join("data").join("personal_life_hub.db")
}

async fn open(dir: &tempfile::TempDir) -> Db {
    Db::connect(database_file(dir)).await.unwrap()
}

async fn count(pool: &sqlx::SqlitePool, sql: &str) -> i64 {
    sqlx::query_scalar::<_, i64>(sql).fetch_one(pool).await.unwrap()
}

fn base_task(title: &str) -> TaskCreateInput {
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

#[tokio::test]
async fn empty_database_initializes_schema_and_default_categories() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let applied = count(
        database.pool(),
        "SELECT COUNT(*) FROM _sqlx_migrations WHERE success = 1",
    )
    .await;
    assert_eq!(applied, 1, "应只应用第一个迁移版本");

    let tables = count(
        database.pool(),
        "SELECT COUNT(*) FROM sqlite_master \
         WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name <> '_sqlx_migrations'",
    )
    .await;
    assert_eq!(tables, 12, "架构定义的 12 张表应全部建立");

    let category_list = categories::list(database.pool(), true).await.unwrap();
    let names: Vec<&str> = category_list.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["学习", "个人项目", "娱乐", "生活", "运动", "其他"]
    );
    assert_eq!(
        category_list
            .iter()
            .filter(|item| item.category_type == "learning")
            .count(),
        1,
        "只有“学习”是学习分类"
    );
}

#[tokio::test]
async fn repeated_startup_does_not_duplicate_or_overwrite_categories() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    categories::update(
        database.pool(),
        LEARNING_CATEGORY_ID,
        CategoryInput {
            name: "学习（我的叫法）".to_string(),
            category_type: "learning".to_string(),
            color: Some("#3CB371".to_string()),
            sort_order: Some(15),
        },
    )
    .await
    .unwrap();

    let custom = categories::create(
        database.pool(),
        CategoryInput {
            name: "阅读".to_string(),
            category_type: "general".to_string(),
            color: None,
            sort_order: Some(5),
        },
    )
    .await
    .unwrap();

    database.close().await;

    // 第二次启动：再次执行迁移与默认分类初始化。
    let reopened = open(&dir).await;
    let all = categories::list(reopened.pool(), true).await.unwrap();
    assert_eq!(all.len(), 7, "默认 6 个 + 用户自定义 1 个，不应重复插入");

    let edited = categories::get(reopened.pool(), LEARNING_CATEGORY_ID)
        .await
        .unwrap();
    assert_eq!(edited.name, "学习（我的叫法）", "不应覆盖用户修改");
    assert_eq!(edited.color.as_deref(), Some("#3CB371"));
    assert_eq!(edited.sort_order, 15);

    assert!(categories::get(reopened.pool(), &custom.id).await.is_ok());

    let applied = count(
        reopened.pool(),
        "SELECT COUNT(*) FROM _sqlx_migrations WHERE success = 1",
    )
    .await;
    assert_eq!(applied, 1, "重复启动不应重复执行迁移");
}

#[tokio::test]
async fn task_crud_survives_database_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let project = projects::create(
        database.pool(),
        ProjectCreateInput {
            name: "T02 验证项目".to_string(),
            description: Some("仅用于临时数据库测试".to_string()),
        },
    )
    .await
    .unwrap();

    let phase = projects::create_phase(
        database.pool(),
        ProjectPhaseInput {
            project_id: project.id.clone(),
            name: "开发实现".to_string(),
            description: None,
            sort_order: None,
        },
    )
    .await
    .unwrap();

    let task = tasks::create(
        database.pool(),
        TaskCreateInput {
            title: "T02-持久化标记-7f3a".to_string(),
            description: Some("重新打开数据库后应能读回".to_string()),
            category_id: Some(GENERAL_CATEGORY_ID.to_string()),
            learning_topic_id: None,
            project_id: Some(project.id.clone()),
            project_phase_id: Some(phase.id.clone()),
            due_date: Some("2026-12-20".to_string()),
            scheduled_start_at: Some("2026-12-20T09:30:00Z".to_string()),
            estimated_duration_minutes: Some(90),
            recurrence_rule_id: None,
            occurrence_date: None,
            sort_order: Some(10),
        },
    )
    .await
    .unwrap();

    let updated = tasks::update(
        database.pool(),
        &task.id,
        TaskUpdateInput {
            title: "T02-持久化标记-7f3a-已更新".to_string(),
            description: Some("更新时间字段".to_string()),
            category_id: Some(GENERAL_CATEGORY_ID.to_string()),
            learning_topic_id: None,
            project_id: Some(project.id.clone()),
            project_phase_id: Some(phase.id.clone()),
            due_date: Some("2026-12-21".to_string()),
            scheduled_start_at: Some("2026-12-21T14:15:00Z".to_string()),
            estimated_duration_minutes: Some(45),
            sort_order: Some(20),
        },
    )
    .await
    .unwrap();
    assert_eq!(updated.due_date.as_deref(), Some("2026-12-21"));

    let filtered = tasks::list(
        database.pool(),
        TaskListFilter {
            project_id: Some(project.id.clone()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].id, task.id);

    database.close().await;

    // 重新打开同一个数据库文件，验证数据真实落盘。
    let reopened = open(&dir).await;
    let loaded = tasks::get(reopened.pool(), &task.id).await.unwrap();
    assert_eq!(loaded.title, "T02-持久化标记-7f3a-已更新");
    assert_eq!(loaded.due_date.as_deref(), Some("2026-12-21"));
    assert_eq!(
        loaded.scheduled_start_at.as_deref(),
        Some("2026-12-21T14:15:00Z")
    );
    assert_eq!(loaded.estimated_duration_minutes, Some(45));
    assert_eq!(loaded.project_phase_id.as_deref(), Some(phase.id.as_str()));

    tasks::delete(reopened.pool(), &task.id).await.unwrap();
    assert!(matches!(
        tasks::get(reopened.pool(), &task.id).await,
        Err(AppError::TaskNotFound)
    ));
}

#[tokio::test]
async fn foreign_key_and_unique_constraints_are_enforced() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    // 非法外键：分类不存在。
    let mut invalid_task = base_task("非法外键任务");
    invalid_task.category_id = Some("category-does-not-exist".to_string());
    let result = tasks::create(database.pool(), invalid_task).await;
    assert!(result.is_err(), "不存在的分类应被数据库拒绝");

    // 非法外键：提醒指向不存在的任务。
    let result = reminders::create(
        database.pool(),
        ReminderInput {
            task_id: "task-does-not-exist".to_string(),
            remind_at: "2026-12-20T09:00:00Z".to_string(),
        },
    )
    .await;
    assert!(result.is_err(), "不存在的任务应被数据库拒绝");

    let task = tasks::create(database.pool(), base_task("提醒唯一性测试"))
        .await
        .unwrap();

    let reminder_input = ReminderInput {
        task_id: task.id.clone(),
        remind_at: "2026-12-20T09:00:00Z".to_string(),
    };
    reminders::create(database.pool(), reminder_input.clone())
        .await
        .unwrap();
    let duplicate_reminder = reminders::create(database.pool(), reminder_input).await;
    assert!(duplicate_reminder.is_err(), "同一任务同一提醒时间不得重复");

    // 同一重复规则、同一发生日期只能有一个任务实例。
    let rule = recurrence::create(
        database.pool(),
        RecurrenceRuleInput {
            title: "每日英语".to_string(),
            description: None,
            frequency: "daily".to_string(),
            weekdays_mask: None,
            start_date: "2026-12-01".to_string(),
            end_date: None,
            category_id: None,
            learning_topic_id: None,
            project_id: None,
            project_phase_id: None,
            estimated_duration_minutes: None,
            is_active: Some(true),
        },
    )
    .await
    .unwrap();

    let mut instance = base_task("每日英语实例");
    instance.recurrence_rule_id = Some(rule.id.clone());
    instance.occurrence_date = Some("2026-12-08".to_string());
    tasks::create(database.pool(), instance.clone())
        .await
        .unwrap();

    let duplicate_instance = tasks::create(database.pool(), instance).await;
    assert!(duplicate_instance.is_err(), "重复实例应被唯一索引拒绝");

    // 全局最多一个 running Session。
    let session_input = TimeSessionInput {
        title: "第一个计时".to_string(),
        task_id: None,
        category_id: GENERAL_CATEGORY_ID.to_string(),
        learning_topic_id: None,
        project_id: None,
        project_phase_id: None,
        started_at: Some("2026-12-07T08:00:00Z".to_string()),
    };
    timer::create_session(database.pool(), session_input.clone())
        .await
        .unwrap();
    let second_running = timer::create_session(database.pool(), session_input).await;
    assert!(matches!(
        second_running,
        Err(AppError::TimerAlreadyRunning)
    ));
}

#[tokio::test]
async fn failed_multi_step_write_rolls_back_entirely() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let before = count(
        database.pool(),
        "SELECT COUNT(*) FROM activity_categories",
    )
    .await;

    let mut transaction = database.pool().begin().await.unwrap();

    sqlx::query(
        "INSERT INTO activity_categories \
         (id, name, category_type, color, sort_order, is_archived, created_at, updated_at) \
         VALUES ('rollback-category', '事务测试分类', 'general', NULL, 0, 0, \
                 '2026-12-07T00:00:00Z', '2026-12-07T00:00:00Z')",
    )
    .execute(&mut *transaction)
    .await
    .unwrap();

    // 第二步引用不存在的分类，触发外键错误。
    let failed_insert = sqlx::query(
        "INSERT INTO tasks (id, title, status, category_id, created_at, updated_at) \
         VALUES ('rollback-task', '事务测试任务', 'todo', 'missing-category', \
                 '2026-12-07T00:00:00Z', '2026-12-07T00:00:00Z')",
    )
    .execute(&mut *transaction)
    .await;
    assert!(failed_insert.is_err(), "非法外键写入应失败");

    transaction.rollback().await.unwrap();

    let after = count(
        database.pool(),
        "SELECT COUNT(*) FROM activity_categories",
    )
    .await;
    assert_eq!(before, after, "回滚后不应留下第一步写入的分类");
    assert!(
        categories::get(database.pool(), "rollback-category")
            .await
            .is_err()
    );
    assert!(matches!(
        tasks::get(database.pool(), "rollback-task").await,
        Err(AppError::TaskNotFound)
    ));
}

#[tokio::test]
async fn business_validations_follow_architecture_rules() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    // 时间块字段不完整。
    let mut incomplete = base_task("不完整时间块");
    incomplete.estimated_duration_minutes = Some(30);
    let error = tasks::create(database.pool(), incomplete).await.unwrap_err();
    assert_eq!(error.code(), "INVALID_TASK_SCHEDULE");

    // 预计时长必须大于 0。
    let mut zero_duration = base_task("零时长时间块");
    zero_duration.scheduled_start_at = Some("2026-12-08T10:00:00Z".to_string());
    zero_duration.estimated_duration_minutes = Some(0);
    let error = tasks::create(database.pool(), zero_duration)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "INVALID_TASK_SCHEDULE");

    // 学习方向只能关联学习分类。
    let topic = learning::create_topic(
        database.pool(),
        LearningTopicInput {
            name: "Java".to_string(),
            color: None,
        },
    )
    .await
    .unwrap();

    let mut wrong_category = base_task("错误分类的学习任务");
    wrong_category.category_id = Some(GENERAL_CATEGORY_ID.to_string());
    wrong_category.learning_topic_id = Some(topic.id.clone());
    let error = tasks::create(database.pool(), wrong_category)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "LEARNING_TOPIC_REQUIRED");

    // 正确关联学习分类与学习方向。
    let mut learning_task = base_task("复习 Java");
    learning_task.category_id = Some(LEARNING_CATEGORY_ID.to_string());
    learning_task.learning_topic_id = Some(topic.id.clone());
    tasks::create(database.pool(), learning_task)
        .await
        .unwrap();

    // 项目阶段必须属于所选项目。
    let project_a = projects::create(
        database.pool(),
        ProjectCreateInput {
            name: "项目 A".to_string(),
            description: None,
        },
    )
    .await
    .unwrap();
    let project_b = projects::create(
        database.pool(),
        ProjectCreateInput {
            name: "项目 B".to_string(),
            description: None,
        },
    )
    .await
    .unwrap();
    let phase_b = projects::create_phase(
        database.pool(),
        ProjectPhaseInput {
            project_id: project_b.id.clone(),
            name: "阶段 B1".to_string(),
            description: None,
            sort_order: None,
        },
    )
    .await
    .unwrap();

    let mut mismatched = base_task("阶段不匹配");
    mismatched.project_id = Some(project_a.id.clone());
    mismatched.project_phase_id = Some(phase_b.id.clone());
    let error = tasks::create(database.pool(), mismatched)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PROJECT_PHASE_MISMATCH");

    // 完成任务时同步取消待触发提醒（同一事务）。
    let task = tasks::create(database.pool(), base_task("完成即取消提醒"))
        .await
        .unwrap();
    let reminder = reminders::create(
        database.pool(),
        ReminderInput {
            task_id: task.id.clone(),
            remind_at: "2026-12-09T09:00:00Z".to_string(),
        },
    )
    .await
    .unwrap();

    let completed = tasks::set_status(database.pool(), &task.id, "completed")
        .await
        .unwrap();
    assert_eq!(completed.status, "completed");
    assert!(completed.completed_at.is_some());

    let reminder_after = reminders::get(database.pool(), &reminder.id)
        .await
        .unwrap();
    assert_eq!(reminder_after.status, "cancelled");
}

#[tokio::test]
async fn learning_goals_milestones_and_settings_work() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let topic = learning::create_topic(
        database.pool(),
        LearningTopicInput {
            name: "计算机网络".to_string(),
            color: None,
        },
    )
    .await
    .unwrap();

    let goal = learning::create_goal(
        database.pool(),
        LearningGoalInput {
            learning_topic_id: topic.id.clone(),
            title: "完成 TCP/IP 章节".to_string(),
            description: None,
            start_date: Some("2026-12-01".to_string()),
            target_date: Some("2026-12-31".to_string()),
        },
    )
    .await
    .unwrap();

    let milestone = learning::create_milestone(
        database.pool(),
        LearningMilestoneInput {
            learning_goal_id: goal.id.clone(),
            title: "读完第三章".to_string(),
            description: None,
            sort_order: None,
        },
    )
    .await
    .unwrap();

    let milestones = learning::list_milestones(database.pool(), &goal.id)
        .await
        .unwrap();
    assert_eq!(milestones.len(), 1);
    assert_eq!(milestones[0].id, milestone.id);

    settings::set(database.pool(), "theme", "light")
        .await
        .unwrap();
    settings::set(database.pool(), "theme", "dark").await.unwrap();
    assert_eq!(
        settings::get_value(database.pool(), "theme")
            .await
            .unwrap()
            .as_deref(),
        Some("dark")
    );
    assert_eq!(settings::list(database.pool()).await.unwrap().len(), 1);
    settings::delete(database.pool(), "theme").await.unwrap();
    assert!(settings::get_value(database.pool(), "theme")
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn timer_segments_record_focus_and_pause() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let session = timer::create_session(
        database.pool(),
        TimeSessionInput {
            title: "阅读".to_string(),
            task_id: None,
            category_id: GENERAL_CATEGORY_ID.to_string(),
            learning_topic_id: None,
            project_id: None,
            project_phase_id: None,
            started_at: Some("2026-12-07T08:00:00Z".to_string()),
        },
    )
    .await
    .unwrap();

    let focus = timer::create_segment(
        database.pool(),
        TimeSegmentInput {
            session_id: session.id.clone(),
            segment_type: "focus".to_string(),
            started_at: Some("2026-12-07T08:00:00Z".to_string()),
            pause_reason: None,
            is_provisional: None,
        },
    )
    .await
    .unwrap();

    // 结束时间早于开始时间应被拒绝。
    let error = timer::end_segment(database.pool(), &focus.id, "2026-12-07T07:59:00Z")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "INVALID_TIME_RANGE");

    timer::end_segment(database.pool(), &focus.id, "2026-12-07T08:40:00Z")
        .await
        .unwrap();

    let pause = timer::create_segment(
        database.pool(),
        TimeSegmentInput {
            session_id: session.id.clone(),
            segment_type: "pause".to_string(),
            started_at: Some("2026-12-07T08:40:00Z".to_string()),
            pause_reason: Some("接电话".to_string()),
            is_provisional: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(pause.pause_reason.as_deref(), Some("接电话"));

    let segments = timer::list_segments(database.pool(), &session.id)
        .await
        .unwrap();
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[0].segment_type, "focus");
    assert_eq!(segments[1].segment_type, "pause");
}
