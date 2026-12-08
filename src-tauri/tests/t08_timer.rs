// T08 全局计时器验证：全部使用独立临时文件数据库，不触碰用户日常数据目录。
// 覆盖：Focus/Pause 片段、暂停原因、多暂停会话、全局单运行约束、并发开始、
// 正常退出暂停、异常中断 needs_review、核对保留/结束/放弃、重复核对幂等、
// 项目与学习方向累计投入，以及首页实际投入的统计口径。

use personal_life_hub_lib::db::models::{
    LearningTopicInput, ProjectCreateInput, RecoveryResolutionInput, TimerStartInput,
};
use personal_life_hub_lib::db::{dashboard, learning, projects, timer_service, AppError, Db};

const LEARNING_CATEGORY_ID: &str = "6f1a1f2c-7d4e-4c1a-9b3e-000000000001";
const GENERAL_CATEGORY_ID: &str = "6f1a1f2c-7d4e-4c1a-9b3e-000000000004";

fn database_file(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().join("data").join("personal_life_hub.db")
}

async fn open(dir: &tempfile::TempDir) -> Db {
    Db::connect(database_file(dir)).await.unwrap()
}

fn start_input(title: &str) -> TimerStartInput {
    TimerStartInput {
        title: title.to_string(),
        task_id: None,
        category_id: GENERAL_CATEGORY_ID.to_string(),
        learning_topic_id: None,
        project_id: None,
        project_phase_id: None,
    }
}

async fn count(pool: &sqlx::SqlitePool, sql: &str) -> i64 {
    sqlx::query_scalar::<_, i64>(sql)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn focus_pause_resume_stop_keeps_three_segments_and_counts_fifteen_minutes() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let started = timer_service::start_at(
        database.pool(),
        start_input("阅读 30 分钟"),
        "2026-12-08T01:00:00Z",
    )
    .await
    .unwrap();
    let session_id = started.active_session.as_ref().unwrap().session.id.clone();
    assert_eq!(started.active_session.as_ref().unwrap().session.status, "running");
    assert_eq!(started.active_session.as_ref().unwrap().segments.len(), 1);

    timer_service::pause_at(database.pool(), Some("喝水"), "2026-12-08T01:10:00Z")
        .await
        .unwrap();
    let paused = timer_service::get_state(database.pool()).await.unwrap();
    assert!(paused.active_session.is_none());
    assert_eq!(paused.paused_sessions.len(), 1);

    let paused_detail = &paused.paused_sessions[0];
    assert_eq!(paused_detail.session.status, "paused");
    assert_eq!(paused_detail.segments.len(), 2);
    assert_eq!(paused_detail.segments[0].segment_type, "focus");
    assert_eq!(
        paused_detail.segments[0].ended_at.as_deref(),
        Some("2026-12-08T01:10:00Z")
    );
    let open_pause = paused_detail.open_segment.as_ref().unwrap();
    assert_eq!(open_pause.segment_type, "pause");
    assert_eq!(open_pause.pause_reason.as_deref(), Some("喝水"));
    assert_eq!(paused_detail.focus_seconds, 600);
    assert_eq!(paused_detail.focus_minutes, 10);

    timer_service::resume_at(database.pool(), &session_id, "2026-12-08T01:17:00Z")
        .await
        .unwrap();
    let stopped =
        timer_service::stop_at(database.pool(), &session_id, "2026-12-08T01:22:00Z")
            .await
            .unwrap();

    assert!(stopped.active_session.is_none());
    assert!(stopped.paused_sessions.is_empty());
    assert!(stopped.needs_review_sessions.is_empty());

    let history = timer_service::history(database.pool(), Some(10))
        .await
        .unwrap();
    assert_eq!(history.len(), 1);
    let detail = &history[0];
    assert_eq!(detail.session.status, "completed");
    assert_eq!(detail.segments.len(), 3, "保留专注、暂停、恢复专注三段");
    assert_eq!(detail.segments[0].segment_type, "focus");
    assert_eq!(detail.segments[1].segment_type, "pause");
    assert_eq!(
        detail.segments[1].pause_reason.as_deref(),
        Some("喝水"),
        "暂停原因应保存并可查看"
    );
    assert_eq!(detail.segments[2].segment_type, "focus");
    assert_eq!(detail.focus_seconds, 900, "专注 10 + 5 分钟");
    assert_eq!(detail.focus_minutes, 15, "实际投入 15 分钟");
    assert!(detail.counted);
}

#[tokio::test]
async fn multiple_paused_sessions_allow_only_one_running_and_never_overlap_focus() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let first = timer_service::start_at(
        database.pool(),
        start_input("活动 A"),
        "2026-12-08T02:00:00Z",
    )
    .await
    .unwrap();
    let first_id = first.active_session.as_ref().unwrap().session.id.clone();
    timer_service::pause_at(database.pool(), None, "2026-12-08T02:05:00Z")
        .await
        .unwrap();

    let second = timer_service::start_at(
        database.pool(),
        start_input("活动 B"),
        "2026-12-08T02:06:00Z",
    )
    .await
    .unwrap();
    let second_id = second.active_session.as_ref().unwrap().session.id.clone();
    timer_service::pause_at(database.pool(), None, "2026-12-08T02:12:00Z")
        .await
        .unwrap();

    let paused = timer_service::get_state(database.pool()).await.unwrap();
    assert_eq!(paused.paused_sessions.len(), 2, "允许多个暂停中的 Session");
    assert_eq!(
        count(
            database.pool(),
            "SELECT COUNT(*) FROM time_segments WHERE segment_type = 'focus' AND ended_at IS NULL"
        )
        .await,
        0
    );

    timer_service::resume_at(database.pool(), &first_id, "2026-12-08T02:13:00Z")
        .await
        .unwrap();
    assert_eq!(
        count(
            database.pool(),
            "SELECT COUNT(*) FROM time_segments WHERE segment_type = 'focus' AND ended_at IS NULL"
        )
        .await,
        1,
        "全局最多一个开放 Focus"
    );

    let conflict = timer_service::start_at(
        database.pool(),
        start_input("活动 C"),
        "2026-12-08T02:14:00Z",
    )
    .await;
    assert!(matches!(conflict, Err(AppError::TimerAlreadyRunning)));

    let resume_conflict =
        timer_service::resume_at(database.pool(), &second_id, "2026-12-08T02:15:00Z").await;
    assert!(matches!(resume_conflict, Err(AppError::TimerAlreadyRunning)));

    timer_service::pause_at(database.pool(), None, "2026-12-08T02:16:00Z")
        .await
        .unwrap();
    timer_service::resume_at(database.pool(), &second_id, "2026-12-08T02:17:00Z")
        .await
        .unwrap();
    timer_service::stop_at(database.pool(), &second_id, "2026-12-08T02:20:00Z")
        .await
        .unwrap();
    timer_service::stop_at(database.pool(), &first_id, "2026-12-08T02:21:00Z")
        .await
        .unwrap();

    let state = timer_service::get_state(database.pool()).await.unwrap();
    assert!(state.active_session.is_none());
    assert!(state.paused_sessions.is_empty());
}

#[tokio::test]
async fn concurrent_start_requests_accept_exactly_one_session() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;
    let pool = database.pool().clone();

    let (first, second, third, fourth, fifth) = tokio::join!(
        timer_service::start_at(&pool, start_input("并发 1"), "2026-12-08T03:00:00Z"),
        timer_service::start_at(&pool, start_input("并发 2"), "2026-12-08T03:00:00Z"),
        timer_service::start_at(&pool, start_input("并发 3"), "2026-12-08T03:00:00Z"),
        timer_service::start_at(&pool, start_input("并发 4"), "2026-12-08T03:00:00Z"),
        timer_service::start_at(&pool, start_input("并发 5"), "2026-12-08T03:00:00Z"),
    );

    let accepted = [first, second, third, fourth, fifth]
        .iter()
        .filter(|result| result.is_ok())
        .count();
    assert_eq!(accepted, 1, "并发开始只能有一个成功");

    assert_eq!(
        count(
            database.pool(),
            "SELECT COUNT(*) FROM time_sessions WHERE status = 'running'"
        )
        .await,
        1
    );
    assert_eq!(
        count(
            database.pool(),
            "SELECT COUNT(*) FROM time_segments WHERE segment_type = 'focus' AND ended_at IS NULL"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn normal_exit_pauses_running_focus_and_survives_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    timer_service::start_at(
        database.pool(),
        start_input("退出前的活动"),
        "2020-01-01T00:00:00Z",
    )
    .await
    .unwrap();

    timer_service::pause_running_for_exit(database.pool(), "应用退出")
        .await
        .unwrap();

    let state = timer_service::get_state(database.pool()).await.unwrap();
    assert!(state.active_session.is_none());
    assert_eq!(state.paused_sessions.len(), 1);
    let detail = &state.paused_sessions[0];
    assert_eq!(detail.session.status, "paused");
    assert_eq!(
        detail.open_segment.as_ref().unwrap().pause_reason.as_deref(),
        Some("应用退出")
    );

    database.close().await;

    // 正常退出后重新启动：没有 running Session，不应进入 needs_review。
    let reopened = open(&dir).await;
    let recovered = timer_service::recover_on_startup(reopened.pool())
        .await
        .unwrap();
    assert_eq!(recovered, 0);
    let state = timer_service::get_state(reopened.pool()).await.unwrap();
    assert_eq!(state.paused_sessions.len(), 1);
    assert!(state.needs_review_sessions.is_empty());
}

#[tokio::test]
async fn abnormal_exit_needs_review_and_resolution_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let started = timer_service::start_at(
        database.pool(),
        start_input("异常中断的活动"),
        "2026-12-08T04:00:00Z",
    )
    .await
    .unwrap();
    let session_id = started.active_session.as_ref().unwrap().session.id.clone();

    let recovered = timer_service::recover_on_startup_at(
        database.pool(),
        "2026-12-08T04:30:00Z",
    )
    .await
    .unwrap();
    assert_eq!(recovered, 1);

    let pending = timer_service::get_state(database.pool()).await.unwrap();
    assert!(pending.active_session.is_none());
    assert_eq!(pending.needs_review_sessions.len(), 1);
    let review = &pending.needs_review_sessions[0];
    assert_eq!(review.session.status, "needs_review");
    assert!(!review.counted);
    assert_eq!(review.focus_seconds, 0, "临时片段在核对前不计入统计");
    assert!(review.segments[0].is_provisional);
    assert_eq!(
        review.session.recovery_detected_at.as_deref(),
        Some("2026-12-08T04:30:00Z")
    );

    let resolved = timer_service::resolve_recovery_at(
        database.pool(),
        RecoveryResolutionInput {
            session_id: session_id.clone(),
            actual_ended_at: "2026-12-08T04:12:00Z".to_string(),
            resolution: "keep_paused".to_string(),
        },
        "2026-12-08T04:35:00Z",
    )
    .await
    .unwrap();
    assert_eq!(resolved.paused_sessions.len(), 1);
    let kept = &resolved.paused_sessions[0];
    assert_eq!(kept.session.status, "paused");
    assert_eq!(kept.focus_seconds, 720, "核对为 12 分钟");
    assert!(kept.counted);
    assert_eq!(
        kept.open_segment.as_ref().unwrap().segment_type,
        "pause"
    );
    assert_eq!(
        kept.open_segment
            .as_ref()
            .unwrap()
            .pause_reason
            .as_deref(),
        Some("异常退出后核对保留")
    );

    // 重复核对必须被拒绝，时长不能再次累计。
    let repeated = timer_service::resolve_recovery_at(
        database.pool(),
        RecoveryResolutionInput {
            session_id: session_id.clone(),
            actual_ended_at: "2026-12-08T04:20:00Z".to_string(),
            resolution: "finish".to_string(),
        },
        "2026-12-08T04:36:00Z",
    )
    .await;
    assert!(repeated.is_err());
    let after = timer_service::get_state(database.pool()).await.unwrap();
    assert_eq!(after.paused_sessions[0].focus_seconds, 720);

    timer_service::resume_at(database.pool(), &session_id, "2026-12-08T04:40:00Z")
        .await
        .unwrap();
    timer_service::stop_at(database.pool(), &session_id, "2026-12-08T04:45:00Z")
        .await
        .unwrap();

    let history = timer_service::history(database.pool(), Some(10))
        .await
        .unwrap();
    assert_eq!(history[0].focus_seconds, 1020, "12 + 5 分钟");
}

#[tokio::test]
async fn resolve_finish_and_discard_follow_statistics_rules() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let kept = timer_service::start_at(
        database.pool(),
        start_input("核对后结束"),
        "2020-01-01T00:00:00Z",
    )
    .await
    .unwrap();
    let kept_id = kept.active_session.as_ref().unwrap().session.id.clone();
    timer_service::recover_on_startup_at(database.pool(), "2020-01-01T00:30:00Z")
        .await
        .unwrap();
    timer_service::resolve_recovery_at(
        database.pool(),
        RecoveryResolutionInput {
            session_id: kept_id.clone(),
            actual_ended_at: "2020-01-01T00:10:00Z".to_string(),
            resolution: "finish".to_string(),
        },
        "2020-01-01T00:35:00Z",
    )
    .await
    .unwrap();

    let discarded = timer_service::start_at(
        database.pool(),
        start_input("核对后放弃"),
        "2020-01-01T00:40:00Z",
    )
    .await
    .unwrap();
    let discarded_id = discarded.active_session.as_ref().unwrap().session.id.clone();
    timer_service::recover_on_startup_at(database.pool(), "2020-01-01T00:50:00Z")
        .await
        .unwrap();
    timer_service::resolve_recovery_at(
        database.pool(),
        RecoveryResolutionInput {
            session_id: discarded_id.clone(),
            actual_ended_at: "2020-01-01T00:45:00Z".to_string(),
            resolution: "discard".to_string(),
        },
        "2020-01-01T00:55:00Z",
    )
    .await
    .unwrap();

    let history = timer_service::history(database.pool(), Some(10))
        .await
        .unwrap();
    let finished = history
        .iter()
        .find(|detail| detail.session.id == kept_id)
        .unwrap();
    assert_eq!(finished.session.status, "completed");
    assert_eq!(finished.focus_seconds, 600);
    assert!(finished.counted);

    let dropped = history
        .iter()
        .find(|detail| detail.session.id == discarded_id)
        .unwrap();
    assert_eq!(dropped.session.status, "discarded");
    assert!(!dropped.counted);
    assert!(dropped.segments[0].is_provisional);

    // 首页当天实际投入只包含核对后结束的 10 分钟，放弃记录被排除。
    let summary = dashboard::summary(database.pool(), "2020-01-01")
        .await
        .unwrap();
    assert_eq!(summary.actual_focus_minutes, 10);
}

#[tokio::test]
async fn project_and_learning_totals_count_each_focus_segment_once() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let project = projects::create(
        database.pool(),
        ProjectCreateInput {
            name: "T08 累计投入项目".to_string(),
            description: None,
        },
    )
    .await
    .unwrap();

    let topic = learning::create_topic(
        database.pool(),
        LearningTopicInput {
            name: "T08 学习方向".to_string(),
            color: None,
        },
    )
    .await
    .unwrap();

    timer_service::start_at(
        database.pool(),
        TimerStartInput {
            title: "带项目与学习方向的活动".to_string(),
            task_id: None,
            category_id: LEARNING_CATEGORY_ID.to_string(),
            learning_topic_id: Some(topic.id.clone()),
            project_id: Some(project.id.clone()),
            project_phase_id: None,
        },
        "2026-12-08T05:00:00Z",
    )
    .await
    .unwrap();
    timer_service::pause_at(database.pool(), None, "2026-12-08T05:20:00Z")
        .await
        .unwrap();

    let totals = timer_service::focus_totals(database.pool()).await.unwrap();
    let project_total = totals
        .projects
        .iter()
        .find(|total| total.id == project.id)
        .unwrap();
    let topic_total = totals
        .learning_topics
        .iter()
        .find(|total| total.id == topic.id)
        .unwrap();

    assert_eq!(project_total.focus_seconds, 1200);
    assert_eq!(project_total.focus_minutes, 20);
    assert_eq!(topic_total.focus_seconds, 1200);
    assert_eq!(
        topic_total.focus_minutes, 20,
        "同一片段关联多个维度时，各维度只计一次，不叠加成 40 分钟"
    );
}

#[tokio::test]
async fn daily_actual_focus_sums_seconds_before_rounding_to_minutes() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let project = projects::create(
        database.pool(),
        ProjectCreateInput {
            name: "T08 取整口径项目".to_string(),
            description: None,
        },
    )
    .await
    .unwrap();

    // 2 分 51 秒 + 30 秒 = 201 秒，逐段取整会得到 2 分钟，先汇总秒数应得 3 分钟。
    timer_service::start_at(
        database.pool(),
        TimerStartInput {
            title: "取整口径验证".to_string(),
            task_id: None,
            category_id: LEARNING_CATEGORY_ID.to_string(),
            learning_topic_id: None,
            project_id: Some(project.id.clone()),
            project_phase_id: None,
        },
        "2026-12-08T03:04:12Z",
    )
    .await
    .unwrap();
    let session_id = timer_service::get_state(database.pool())
        .await
        .unwrap()
        .active_session
        .as_ref()
        .unwrap()
        .session
        .id
        .clone();

    timer_service::pause_at(database.pool(), Some("切换任务"), "2026-12-08T03:07:03Z")
        .await
        .unwrap();
    timer_service::resume_at(database.pool(), &session_id, "2026-12-08T03:09:26Z")
        .await
        .unwrap();
    timer_service::stop_at(database.pool(), &session_id, "2026-12-08T03:09:56Z")
        .await
        .unwrap();

    let history = timer_service::history(database.pool(), Some(10))
        .await
        .unwrap();
    assert_eq!(history[0].focus_seconds, 201);
    assert_eq!(history[0].focus_minutes, 3);

    let summary = dashboard::summary(database.pool(), "2026-12-08")
        .await
        .unwrap();
    assert_eq!(
        summary.actual_focus_minutes, 3,
        "首页实际投入先按秒汇总再向下取整，不应逐段取整得到 2 分钟"
    );

    // 项目累计投入使用同一口径：201 秒 -> 3 分钟。
    let totals = timer_service::focus_totals(database.pool()).await.unwrap();
    let project_total = totals
        .projects
        .iter()
        .find(|total| total.id == project.id)
        .unwrap();
    assert_eq!(project_total.focus_seconds, 201);
    assert_eq!(project_total.focus_minutes, 3);

    // 暂停片段不增加实际投入：把暂停也算进去会得到 5 分钟，这里必须仍是 3 分钟。
    assert_eq!(summary.actual_focus_minutes, 3);
}
