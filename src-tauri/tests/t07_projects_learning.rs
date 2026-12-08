// T07 项目管理与学习档案验证：全部使用独立临时文件数据库，不触碰用户日常数据目录。
// 覆盖：通用阶段模板、阶段增删改与排序、跨项目阶段拒绝、任务关联与解除关联、
// 阶段删除/项目归档后的历史保留、学习方向与目标里程碑 CRUD、学习任务规则与历史。

use personal_life_hub_lib::db::models::{
    LearningGoalInput, LearningGoalUpdateInput, LearningMilestoneInput,
    LearningMilestoneUpdateInput, LearningTopicInput, ProjectCreateInput, ProjectUpdateInput,
    TaskCreateInput, TaskListFilter, TaskUpdateInput, DEFAULT_PROJECT_PHASES,
};
use personal_life_hub_lib::db::{learning, projects, tasks, AppError, Db};

const LEARNING_CATEGORY_ID: &str = "6f1a1f2c-7d4e-4c1a-9b3e-000000000001";
const GENERAL_CATEGORY_ID: &str = "6f1a1f2c-7d4e-4c1a-9b3e-000000000004";

fn database_file(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().join("data").join("personal_life_hub.db")
}

async fn open(dir: &tempfile::TempDir) -> Db {
    Db::connect(database_file(dir)).await.unwrap()
}

async fn count(pool: &sqlx::SqlitePool, sql: &str) -> i64 {
    sqlx::query_scalar::<_, i64>(sql)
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

fn task_update(title: &str) -> TaskUpdateInput {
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

async fn project_named(pool: &sqlx::SqlitePool, name: &str) -> personal_life_hub_lib::db::models::Project {
    projects::create(
        pool,
        ProjectCreateInput {
            name: name.to_string(),
            description: None,
        },
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn project_creation_seeds_template_phases_and_reorder_survives_restart() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let project = project_named(database.pool(), "Note Archiver").await;
    let phases = projects::list_phases(database.pool(), &project.id)
        .await
        .unwrap();

    let names: Vec<&str> = phases.iter().map(|phase| phase.name.as_str()).collect();
    assert_eq!(names, DEFAULT_PROJECT_PHASES.to_vec());
    assert!(
        phases
            .windows(2)
            .all(|pair| pair[0].sort_order < pair[1].sort_order),
        "模板阶段应按 sort_order 升序排列"
    );

    // 调换前两个阶段的顺序。
    let mut ordered: Vec<String> = phases.iter().map(|phase| phase.id.clone()).collect();
    ordered.swap(0, 1);
    let reordered = projects::reorder_phases(database.pool(), &project.id, &ordered)
        .await
        .unwrap();
    assert_eq!(reordered[0].name, "需求分析");
    assert_eq!(reordered[1].name, "项目规划");

    database.close().await;

    // 重新打开同一个数据库文件，阶段顺序应仍然正确。
    let reopened = open(&dir).await;
    let persisted = projects::list_phases(reopened.pool(), &project.id)
        .await
        .unwrap();
    assert_eq!(persisted[0].name, "需求分析");
    assert_eq!(persisted[1].name, "项目规划");
    assert_eq!(persisted.len(), DEFAULT_PROJECT_PHASES.len());
}

#[tokio::test]
async fn project_update_and_archive_keep_phases_and_linked_tasks() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let project = project_named(database.pool(), "旧项目").await;
    let phases = projects::list_phases(database.pool(), &project.id)
        .await
        .unwrap();

    let mut input = task_input("项目内任务");
    input.project_id = Some(project.id.clone());
    input.project_phase_id = Some(phases[0].id.clone());
    let task = tasks::create(database.pool(), input).await.unwrap();

    let updated = projects::update(
        database.pool(),
        &project.id,
        ProjectUpdateInput {
            name: "改名后的项目".to_string(),
            description: Some("补充说明".to_string()),
            status: "completed".to_string(),
        },
    )
    .await
    .unwrap();
    assert_eq!(updated.name, "改名后的项目");
    assert_eq!(updated.status, "completed");

    let archived = projects::archive(database.pool(), &project.id)
        .await
        .unwrap();
    assert_eq!(archived.status, "archived");

    // 归档只改变项目状态，不删除阶段，也不拆除任务关联。
    let phases_after = projects::list_phases(database.pool(), &project.id)
        .await
        .unwrap();
    assert_eq!(phases_after.len(), phases.len());

    let task_after = tasks::get(database.pool(), &task.id).await.unwrap();
    assert_eq!(task_after.project_id.as_deref(), Some(project.id.as_str()));
    assert_eq!(
        task_after.project_phase_id.as_deref(),
        Some(phases[0].id.as_str())
    );

    let archived_only = projects::list(database.pool(), Some("archived"))
        .await
        .unwrap();
    assert_eq!(archived_only.len(), 1);
    assert_eq!(archived_only[0].id, project.id);
}

#[tokio::test]
async fn phase_delete_keeps_task_but_clears_only_phase_link() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let project = project_named(database.pool(), "阶段删除验证").await;
    let phases = projects::list_phases(database.pool(), &project.id)
        .await
        .unwrap();
    let removed_phase = phases[2].clone();

    let mut input = task_input("仍应存在的任务");
    input.project_id = Some(project.id.clone());
    input.project_phase_id = Some(removed_phase.id.clone());
    let task = tasks::create(database.pool(), input).await.unwrap();

    projects::delete_phase(database.pool(), &removed_phase.id)
        .await
        .unwrap();
    assert!(matches!(
        projects::get_phase(database.pool(), &removed_phase.id).await,
        Err(AppError::NotFound(_))
    ));

    let task_after = tasks::get(database.pool(), &task.id).await.unwrap();
    assert_eq!(task_after.project_id.as_deref(), Some(project.id.as_str()));
    assert_eq!(
        task_after.project_phase_id, None,
        "阶段删除后任务只解除阶段关联，仍保留在项目中"
    );

    let project_tasks = tasks::list(
        database.pool(),
        TaskListFilter {
            project_id: Some(project.id.clone()),
            include_completed: Some(true),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(project_tasks.len(), 1, "任务仍可按项目筛选找到");
    assert_eq!(count(database.pool(), "SELECT COUNT(*) FROM tasks").await, 1);
}

#[tokio::test]
async fn phase_reorder_rejects_foreign_phase_and_keeps_original_order() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let project_a = project_named(database.pool(), "项目 A").await;
    let project_b = project_named(database.pool(), "项目 B").await;

    let phases_a = projects::list_phases(database.pool(), &project_a.id)
        .await
        .unwrap();
    let phases_b = projects::list_phases(database.pool(), &project_b.id)
        .await
        .unwrap();

    let mut mixed: Vec<String> = phases_a.iter().map(|phase| phase.id.clone()).collect();
    mixed[1] = phases_b[1].id.clone();

    let error = projects::reorder_phases(database.pool(), &project_a.id, &mixed)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "NOT_FOUND");

    let unchanged = projects::list_phases(database.pool(), &project_a.id)
        .await
        .unwrap();
    let names: Vec<&str> = unchanged.iter().map(|phase| phase.name.as_str()).collect();
    assert_eq!(names, DEFAULT_PROJECT_PHASES.to_vec(), "失败的重排不应写入部分改动");
}

#[tokio::test]
async fn task_can_link_to_project_only_and_unlink_without_duplication() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let project = project_named(database.pool(), "Note Archiver").await;

    let mut create_input = task_input("整理迁移脚本");
    create_input.project_id = Some(project.id.clone());
    let task = tasks::create(database.pool(), create_input).await.unwrap();
    assert_eq!(task.project_id.as_deref(), Some(project.id.as_str()));
    assert_eq!(task.project_phase_id, None);

    let linked = tasks::list(
        database.pool(),
        TaskListFilter {
            project_id: Some(project.id.clone()),
            include_completed: Some(true),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(linked.len(), 1);
    assert_eq!(linked[0].id, task.id);

    // 解除项目关联：任务本身必须保留且只有一条。
    let mut update_input = task_update("整理迁移脚本");
    update_input.project_id = None;
    update_input.project_phase_id = None;
    tasks::update(database.pool(), &task.id, update_input)
        .await
        .unwrap();

    let unlinked = tasks::list(
        database.pool(),
        TaskListFilter {
            project_id: Some(project.id.clone()),
            include_completed: Some(true),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(unlinked.is_empty(), "解除关联后不应再出现在该项目的任务中");

    let all_tasks = tasks::list(
        database.pool(),
        TaskListFilter {
            include_completed: Some(true),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(all_tasks.len(), 1, "任务始终只有一条记录");
    assert_eq!(all_tasks[0].project_id, None);
}

#[tokio::test]
async fn task_rejects_phase_from_another_project_on_create_and_update() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let project_a = project_named(database.pool(), "项目 A").await;
    let project_b = project_named(database.pool(), "项目 B").await;
    let phases_b = projects::list_phases(database.pool(), &project_b.id)
        .await
        .unwrap();

    let mut input = task_input("跨项目阶段");
    input.project_id = Some(project_a.id.clone());
    input.project_phase_id = Some(phases_b[0].id.clone());
    let error = tasks::create(database.pool(), input).await.unwrap_err();
    assert_eq!(error.code(), "PROJECT_PHASE_MISMATCH");

    let plain = tasks::create(database.pool(), task_input("普通任务")).await.unwrap();
    let mut update_input = task_update("普通任务");
    update_input.project_id = Some(project_a.id.clone());
    update_input.project_phase_id = Some(phases_b[0].id.clone());
    let error = tasks::update(database.pool(), &plain.id, update_input)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PROJECT_PHASE_MISMATCH");

    // 失败不应改变原任务。
    let unchanged = tasks::get(database.pool(), &plain.id).await.unwrap();
    assert_eq!(unchanged.project_id, None);
    assert_eq!(unchanged.project_phase_id, None);
}

#[tokio::test]
async fn learning_topic_crud_and_archive() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let topic = learning::create_topic(
        database.pool(),
        LearningTopicInput {
            name: "英语".to_string(),
            color: Some("#3CB371".to_string()),
        },
    )
    .await
    .unwrap();

    let renamed = learning::update_topic(
        database.pool(),
        &topic.id,
        LearningTopicInput {
            name: "英语口语".to_string(),
            color: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(renamed.name, "英语口语");
    assert_eq!(renamed.color, None);

    let archived = learning::archive_topic(database.pool(), &topic.id)
        .await
        .unwrap();
    assert!(archived.is_archived);

    let active = learning::list_topics(database.pool(), false).await.unwrap();
    assert!(active.is_empty());
    let all = learning::list_topics(database.pool(), true).await.unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].id, topic.id);
}

#[tokio::test]
async fn learning_goals_and_milestones_crud() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let topic = learning::create_topic(
        database.pool(),
        LearningTopicInput {
            name: "英语".to_string(),
            color: None,
        },
    )
    .await
    .unwrap();

    let goal = learning::create_goal(
        database.pool(),
        LearningGoalInput {
            learning_topic_id: topic.id.clone(),
            title: "通过六级".to_string(),
            description: Some("自定义目标".to_string()),
            start_date: Some("2026-12-01".to_string()),
            target_date: Some("2027-06-01".to_string()),
        },
    )
    .await
    .unwrap();
    assert_eq!(goal.status, "not_started");

    let first = learning::create_milestone(
        database.pool(),
        LearningMilestoneInput {
            learning_goal_id: goal.id.clone(),
            title: "背完核心词汇".to_string(),
            description: None,
            sort_order: None,
        },
    )
    .await
    .unwrap();
    let second = learning::create_milestone(
        database.pool(),
        LearningMilestoneInput {
            learning_goal_id: goal.id.clone(),
            title: "完成三套真题".to_string(),
            description: None,
            sort_order: Some(5),
        },
    )
    .await
    .unwrap();

    let milestones = learning::list_milestones(database.pool(), &goal.id)
        .await
        .unwrap();
    assert_eq!(milestones[0].id, second.id, "显式排序值应排在最前");
    assert_eq!(milestones[1].id, first.id);

    let updated_milestone = learning::update_milestone(
        database.pool(),
        &first.id,
        LearningMilestoneUpdateInput {
            title: "背完核心词汇（已完成）".to_string(),
            description: None,
            sort_order: Some(1),
            status: "completed".to_string(),
            completed_at: Some("2026-12-07T08:00:00Z".to_string()),
        },
    )
    .await
    .unwrap();
    assert_eq!(updated_milestone.status, "completed");
    assert_eq!(updated_milestone.sort_order, 1);

    learning::delete_milestone(database.pool(), &second.id)
        .await
        .unwrap();
    let remaining = learning::list_milestones(database.pool(), &goal.id)
        .await
        .unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, first.id);

    let progressed = learning::update_goal(
        database.pool(),
        &goal.id,
        LearningGoalUpdateInput {
            title: "通过六级".to_string(),
            description: Some("自定义目标".to_string()),
            start_date: Some("2026-12-01".to_string()),
            target_date: Some("2027-06-01".to_string()),
            status: "in_progress".to_string(),
            completed_at: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(progressed.status, "in_progress");

    let archived = learning::archive_goal(database.pool(), &goal.id)
        .await
        .unwrap();
    assert_eq!(archived.status, "archived");

    let goals = learning::list_goals(database.pool(), &topic.id)
        .await
        .unwrap();
    assert_eq!(goals.len(), 1, "归档目标仍保留在学习方向下，供历史查看");
}

#[tokio::test]
async fn learning_task_rules_and_completed_history_are_preserved() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let topic = learning::create_topic(
        database.pool(),
        LearningTopicInput {
            name: "英语".to_string(),
            color: None,
        },
    )
    .await
    .unwrap();

    // 选择学习方向时，活动分类必须是学习类。
    let mut wrong = task_input("错误分类");
    wrong.category_id = Some(GENERAL_CATEGORY_ID.to_string());
    wrong.learning_topic_id = Some(topic.id.clone());
    let error = tasks::create(database.pool(), wrong).await.unwrap_err();
    assert_eq!(error.code(), "LEARNING_TOPIC_REQUIRED");

    // 只选学习分类、留空方向可以正常保存。
    let mut no_topic = task_input("只选学习分类");
    no_topic.category_id = Some(LEARNING_CATEGORY_ID.to_string());
    tasks::create(database.pool(), no_topic).await.unwrap();

    // 学习分类 + 学习方向。
    let mut linked = task_input("背单词");
    linked.category_id = Some(LEARNING_CATEGORY_ID.to_string());
    linked.learning_topic_id = Some(topic.id.clone());
    let task = tasks::create(database.pool(), linked).await.unwrap();

    tasks::set_status(database.pool(), &task.id, "completed")
        .await
        .unwrap();

    let history = tasks::list(
        database.pool(),
        TaskListFilter {
            status: Some("completed".to_string()),
            include_completed: Some(true),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].learning_topic_id.as_deref(), Some(topic.id.as_str()));
    assert!(history[0].completed_at.is_some());

    // 归档学习方向不会拆除历史任务上的引用。
    learning::archive_topic(database.pool(), &topic.id)
        .await
        .unwrap();
    let after_archive = tasks::get(database.pool(), &task.id).await.unwrap();
    assert_eq!(
        after_archive.learning_topic_id.as_deref(),
        Some(topic.id.as_str())
    );

    // 默认列表不显示已完成任务，历史查询仍能取回同一条记录。
    let active_only = tasks::list(database.pool(), TaskListFilter::default())
        .await
        .unwrap();
    assert!(active_only.iter().all(|item| item.status != "completed"));
}
