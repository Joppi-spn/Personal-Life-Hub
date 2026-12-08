// T04 重复任务验证：全部使用固定日期和独立临时文件数据库，不修改系统时间。
// 覆盖：每日、每周多选、未选星期、跨月、跨年、重叠范围幂等、
// 规则修改后的实例快照、单次编辑、停用规则与未完成历史保留。

use chrono::{Datelike, NaiveDate, Weekday};
use personal_life_hub_lib::db::models::{
    RecurrenceRuleInput, Task, TaskListFilter, TaskUpdateInput,
};
use personal_life_hub_lib::db::{recurrence, tasks, AppError, Db};

const MONDAY: i64 = 1;
const WEDNESDAY: i64 = 1 << 2;
const SUNDAY: i64 = 1 << 6;

fn database_file(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().join("data").join("personal_life_hub.db")
}

async fn open(dir: &tempfile::TempDir) -> Db {
    Db::connect(database_file(dir)).await.unwrap()
}

fn rule_input(
    title: &str,
    frequency: &str,
    weekdays_mask: Option<i64>,
    start_date: &str,
    end_date: Option<&str>,
) -> RecurrenceRuleInput {
    RecurrenceRuleInput {
        title: title.to_string(),
        description: None,
        frequency: frequency.to_string(),
        weekdays_mask,
        start_date: start_date.to_string(),
        end_date: end_date.map(str::to_string),
        category_id: None,
        learning_topic_id: None,
        project_id: None,
        project_phase_id: None,
        estimated_duration_minutes: None,
        is_active: Some(true),
    }
}

/// 通过任务列表的日期范围查询触发按需生成，模拟页面实际查询路径。
async fn list_range(pool: &sqlx::SqlitePool, from_date: &str, to_date: &str) -> Vec<Task> {
    tasks::list(
        pool,
        TaskListFilter {
            include_completed: Some(true),
            from_date: Some(from_date.to_string()),
            to_date: Some(to_date.to_string()),
            ..Default::default()
        },
    )
    .await
    .unwrap()
}

async fn count_instances(pool: &sqlx::SqlitePool) -> i64 {
    sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tasks WHERE recurrence_rule_id IS NOT NULL")
        .fetch_one(pool)
        .await
        .unwrap()
}

fn dates(tasks: &[Task]) -> Vec<String> {
    tasks
        .iter()
        .filter_map(|task| task.occurrence_date.clone())
        .collect()
}

fn weekday_of(date: &str) -> Weekday {
    NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .unwrap()
        .weekday()
}

#[tokio::test]
async fn daily_instances_generate_on_demand_and_stay_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    recurrence::create(
        database.pool(),
        rule_input("每天背单词", "daily", None, "2026-12-01", None),
    )
    .await
    .unwrap();

    let first = list_range(database.pool(), "2026-12-01", "2026-12-07").await;
    assert_eq!(first.len(), 7, "每日规则应补齐 7 天实例");
    assert_eq!(
        dates(&first),
        vec![
            "2026-12-01",
            "2026-12-02",
            "2026-12-03",
            "2026-12-04",
            "2026-12-05",
            "2026-12-06",
            "2026-12-07",
        ]
    );
    assert!(first.iter().all(|task| task.status == "todo"));
    assert!(first
        .iter()
        .all(|task| task.scheduled_start_at.is_none() && task.estimated_duration_minutes.is_none()));

    // 重叠范围重复查询：只补缺失的 12-08、12-09，不重复创建。
    let second = list_range(database.pool(), "2026-12-05", "2026-12-09").await;
    assert_eq!(second.len(), 5);
    assert_eq!(count_instances(database.pool()).await, 9);

    // 完全重复查询仍幂等。
    let third = list_range(database.pool(), "2026-12-01", "2026-12-09").await;
    assert_eq!(third.len(), 9);
    assert_eq!(count_instances(database.pool()).await, 9);
}

#[tokio::test]
async fn daily_instances_respect_rule_start_and_end_dates() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    recurrence::create(
        database.pool(),
        rule_input("限定期限的每日任务", "daily", None, "2026-12-01", Some("2026-12-03")),
    )
    .await
    .unwrap();

    let generated = list_range(database.pool(), "2026-11-25", "2026-12-10").await;
    assert_eq!(
        dates(&generated),
        vec!["2026-12-01", "2026-12-02", "2026-12-03"],
        "不应生成规则开始日期之前或结束日期之后的实例"
    );
}

#[tokio::test]
async fn weekly_multi_weekday_generation_and_empty_mask_validation() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let mask = MONDAY | WEDNESDAY | SUNDAY;
    recurrence::create(
        database.pool(),
        rule_input("每周多选", "weekly", Some(mask), "2026-12-01", None),
    )
    .await
    .unwrap();

    let generated = list_range(database.pool(), "2026-12-01", "2026-12-31").await;
    assert_eq!(generated.len(), 13, "12 月应生成 13 个周一/周三/周日实例");
    assert_eq!(
        dates(&generated),
        vec![
            "2026-12-02",
            "2026-12-06",
            "2026-12-07",
            "2026-12-09",
            "2026-12-13",
            "2026-12-14",
            "2026-12-16",
            "2026-12-20",
            "2026-12-21",
            "2026-12-23",
            "2026-12-27",
            "2026-12-28",
            "2026-12-30",
        ]
    );
    for date in dates(&generated) {
        assert!(
            matches!(
                weekday_of(&date),
                Weekday::Mon | Weekday::Wed | Weekday::Sun
            ),
            "{date} 不应出现在周一/周三/周日规则中"
        );
    }

    // 每周未选择任何星期：拒绝创建。
    let empty_mask = recurrence::create(
        database.pool(),
        rule_input("未选星期", "weekly", None, "2026-12-01", None),
    )
    .await
    .unwrap_err();
    assert_eq!(empty_mask.code(), "VALIDATION_ERROR");

    let zero_mask = recurrence::create(
        database.pool(),
        rule_input("掩码为 0", "weekly", Some(0), "2026-12-01", None),
    )
    .await
    .unwrap_err();
    assert_eq!(zero_mask.code(), "VALIDATION_ERROR");

    // 每日规则携带星期掩码同样拒绝。
    let daily_with_mask = recurrence::create(
        database.pool(),
        rule_input("每日带掩码", "daily", Some(MONDAY), "2026-12-01", None),
    )
    .await
    .unwrap_err();
    assert_eq!(daily_with_mask.code(), "VALIDATION_ERROR");
}

#[tokio::test]
async fn recurrence_crosses_month_and_year_boundaries() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    recurrence::create(
        database.pool(),
        rule_input("跨年每日任务", "daily", None, "2026-12-30", None),
    )
    .await
    .unwrap();

    let generated = list_range(database.pool(), "2026-12-30", "2027-01-02").await;
    assert_eq!(
        dates(&generated),
        vec!["2026-12-30", "2026-12-31", "2027-01-01", "2027-01-02"],
        "跨月与跨年应连续生成"
    );
}

#[tokio::test]
async fn completing_or_editing_one_instance_does_not_affect_others() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let rule = recurrence::create(
        database.pool(),
        rule_input("每天复习", "daily", None, "2026-12-01", None),
    )
    .await
    .unwrap();

    let generated = list_range(database.pool(), "2026-12-01", "2026-12-03").await;
    let first_day = generated
        .iter()
        .find(|task| task.occurrence_date.as_deref() == Some("2026-12-01"))
        .unwrap();
    let second_day = generated
        .iter()
        .find(|task| task.occurrence_date.as_deref() == Some("2026-12-02"))
        .unwrap();

    // 完成第一天的实例，不结束规则。
    tasks::set_status(database.pool(), &first_day.id, "completed")
        .await
        .unwrap();

    // 仅修改第二天的实例。
    tasks::update(
        database.pool(),
        &second_day.id,
        TaskUpdateInput {
            title: "只改这一次".to_string(),
            description: Some("单次编辑".to_string()),
            category_id: None,
            learning_topic_id: None,
            project_id: None,
            project_phase_id: None,
            due_date: None,
            scheduled_start_at: None,
            estimated_duration_minutes: None,
            sort_order: None,
        },
    )
    .await
    .unwrap();

    let after = list_range(database.pool(), "2026-12-01", "2026-12-04").await;
    assert_eq!(after.len(), 4, "完成或编辑单个实例不应阻止后续实例生成");

    let completed = after
        .iter()
        .find(|task| task.occurrence_date.as_deref() == Some("2026-12-01"))
        .unwrap();
    assert_eq!(completed.status, "completed");

    let edited = after
        .iter()
        .find(|task| task.occurrence_date.as_deref() == Some("2026-12-02"))
        .unwrap();
    assert_eq!(edited.title, "只改这一次");

    let untouched = after
        .iter()
        .find(|task| task.occurrence_date.as_deref() == Some("2026-12-03"))
        .unwrap();
    assert_eq!(untouched.title, "每天复习", "其他实例应保持规则快照");
    assert_eq!(untouched.status, "todo", "未完成历史实例继续保留");

    // 规则本身未被单次编辑改写。
    let rule_after = recurrence::get(database.pool(), &rule.id).await.unwrap();
    assert_eq!(rule_after.title, "每天复习");
}

#[tokio::test]
async fn rule_update_only_changes_instances_generated_afterwards() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let rule = recurrence::create(
        database.pool(),
        rule_input("背单词 A", "daily", None, "2026-12-01", None),
    )
    .await
    .unwrap();

    // 先查看并生成 12-01 至 12-07，模拟“已经看过下周”。
    let before_update = list_range(database.pool(), "2026-12-01", "2026-12-07").await;
    assert_eq!(before_update.len(), 7);
    assert!(before_update.iter().all(|task| task.title == "背单词 A"));

    // 修改规则：标题与描述变化。
    recurrence::update(
        database.pool(),
        &rule.id,
        RecurrenceRuleInput {
            title: "背单词 B".to_string(),
            description: Some("新规则描述".to_string()),
            ..rule_input("背单词 B", "daily", None, "2026-12-01", None)
        },
    )
    .await
    .unwrap();

    // 查询更远日期：旧实例保留原值，新实例采用新值。
    let after_update = list_range(database.pool(), "2026-12-01", "2026-12-14").await;
    assert_eq!(after_update.len(), 14);
    assert_eq!(count_instances(database.pool()).await, 14, "重叠查询不应重复生成");

    for task in &after_update {
        let date = task.occurrence_date.as_deref().unwrap();
        if date <= "2026-12-07" {
            assert_eq!(task.title, "背单词 A", "{date} 的已生成实例应保留原快照");
            assert!(task.description.is_none());
        } else {
            assert_eq!(task.title, "背单词 B", "{date} 的新实例应采用修改后的规则");
            assert_eq!(task.description.as_deref(), Some("新规则描述"));
        }
    }

    // 再次重叠查询仍幂等。
    let repeated = list_range(database.pool(), "2026-12-05", "2026-12-14").await;
    assert_eq!(repeated.len(), 10);
    assert_eq!(count_instances(database.pool()).await, 14);
}

#[tokio::test]
async fn deactivating_rule_keeps_existing_instances_and_stops_new_generation() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let rule = recurrence::create(
        database.pool(),
        rule_input("每天运动", "daily", None, "2026-12-01", None),
    )
    .await
    .unwrap();

    let generated = list_range(database.pool(), "2026-12-01", "2026-12-03").await;
    assert_eq!(generated.len(), 3);

    recurrence::set_active(database.pool(), &rule.id, false)
        .await
        .unwrap();

    // 停用后查询更远日期：不生成新实例，既有实例仍可读。
    let after_deactivate = list_range(database.pool(), "2026-12-01", "2026-12-06").await;
    assert_eq!(after_deactivate.len(), 3);
    assert_eq!(count_instances(database.pool()).await, 3);

    // 更新规则时未显式传入 is_active 不应意外重新启用。
    recurrence::update(
        database.pool(),
        &rule.id,
        RecurrenceRuleInput {
            is_active: None,
            ..rule_input("每天运动（改名）", "daily", None, "2026-12-01", None)
        },
    )
    .await
    .unwrap();
    let still_inactive = recurrence::get(database.pool(), &rule.id).await.unwrap();
    assert!(!still_inactive.is_active, "未显式启用时应保留停用状态");

    // 重新启用后，缺失日期按新规则补齐。
    recurrence::set_active(database.pool(), &rule.id, true)
        .await
        .unwrap();
    let resumed = list_range(database.pool(), "2026-12-01", "2026-12-06").await;
    assert_eq!(resumed.len(), 6);
    assert_eq!(count_instances(database.pool()).await, 6);
}

#[tokio::test]
async fn invalid_rule_dates_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let invalid_start = recurrence::create(
        database.pool(),
        rule_input("错误开始日期", "daily", None, "2026/12/01", None),
    )
    .await
    .unwrap_err();
    assert_eq!(invalid_start.code(), "VALIDATION_ERROR");

    let reversed_end = recurrence::create(
        database.pool(),
        rule_input("结束早于开始", "daily", None, "2026-12-10", Some("2026-12-01")),
    )
    .await
    .unwrap_err();
    assert_eq!(reversed_end.code(), "VALIDATION_ERROR");

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM task_recurrence_rules")
        .fetch_one(database.pool())
        .await
        .unwrap();
    assert_eq!(count, 0, "校验失败不应落库");
}

#[tokio::test]
async fn recurrence_instances_are_scoped_to_their_rule() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let rule_a = recurrence::create(
        database.pool(),
        rule_input("规则 A", "daily", None, "2026-12-01", None),
    )
    .await
    .unwrap();
    let rule_b = recurrence::create(
        database.pool(),
        rule_input("规则 B", "daily", None, "2026-12-01", None),
    )
    .await
    .unwrap();

    let generated = list_range(database.pool(), "2026-12-01", "2026-12-02").await;
    assert_eq!(generated.len(), 4, "两条规则各自生成实例");
    assert_eq!(
        generated
            .iter()
            .filter(|task| task.recurrence_rule_id.as_deref() == Some(rule_a.id.as_str()))
            .count(),
        2
    );
    assert_eq!(
        generated
            .iter()
            .filter(|task| task.recurrence_rule_id.as_deref() == Some(rule_b.id.as_str()))
            .count(),
        2
    );

    // 同一规则同一日期直接手工重复创建仍会被唯一索引拒绝。
    let duplicate = tasks::create(
        database.pool(),
        personal_life_hub_lib::db::models::TaskCreateInput {
            title: "手工重复实例".to_string(),
            description: None,
            category_id: None,
            learning_topic_id: None,
            project_id: None,
            project_phase_id: None,
            due_date: None,
            scheduled_start_at: None,
            estimated_duration_minutes: None,
            recurrence_rule_id: Some(rule_a.id.clone()),
            occurrence_date: Some("2026-12-01".to_string()),
            sort_order: None,
        },
    )
    .await
    .unwrap_err();
    assert!(matches!(duplicate, AppError::Validation(_)));
}
