use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_notification::NotificationExt;

use crate::db::models::{
    ActivityCategory, DashboardSummary, FocusTotals, LearningGoal, LearningGoalInput,
    LearningGoalUpdateInput, LearningMilestone, LearningMilestoneInput,
    LearningMilestoneUpdateInput, LearningTopic, LearningTopicInput, Project, ProjectCreateInput,
    ProjectPhase, ProjectPhaseInput, ProjectPhaseUpdateInput, ProjectUpdateInput, RecurrenceRule,
    RecurrenceRuleInput, RecoveryResolutionInput, Reminder, ReminderInput, StatsQuery,
    StatsRecordList, StatsRecordsQuery, StatsSummary, Task, TaskCreateInput, TaskListFilter,
    TaskUpdateInput, TimerSessionDetail, TimerStartInput, TimerState,
};
use crate::db::{
    categories, dashboard, learning, projects, recurrence, reminders, stats, tasks, timer_service,
    AppError, Db,
};
use crate::quick_input::{self, QuickParseResult};
use crate::schedule_import::{self, ScheduleImportItem, SchedulePreview};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PingResult {
    pub message: String,
    pub app_version: String,
    pub timestamp_ms: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub platform: String,
    pub tauri_version: String,
}

/// 前端通信自检命令。
#[tauri::command]
pub fn app_ping(name: String) -> PingResult {
    let timestamp_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0);

    PingResult {
        message: format!("你好，{name}！Vue 已成功调用 Rust 命令。"),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        timestamp_ms,
    }
}

#[tauri::command]
pub fn get_app_info(app: AppHandle) -> AppInfo {
    let package_info = app.package_info();

    AppInfo {
        name: package_info.name.clone(),
        version: package_info.version.to_string(),
        platform: std::env::consts::OS.to_string(),
        tauri_version: tauri::VERSION.to_string(),
    }
}

/// 发送一条 Windows 本地通知，用于 T01 阶段验证通知能力。
#[tauri::command]
pub fn send_test_notification(app: AppHandle, title: String, body: String) -> Result<bool, String> {
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map(|_| true)
        .map_err(|error| format!("发送通知失败：{error}"))
}

// ---------------------------------------------------------------------------
// T03 任务管理：命令层只做参数转发，校验与持久化全部在 db 模块完成。
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn task_create(db: State<'_, Db>, input: TaskCreateInput) -> Result<Task, AppError> {
    tasks::create(db.pool(), input).await
}

#[tauri::command]
pub async fn task_update(
    db: State<'_, Db>,
    id: String,
    input: TaskUpdateInput,
) -> Result<Task, AppError> {
    tasks::update(db.pool(), &id, input).await
}

#[tauri::command]
pub async fn task_get(db: State<'_, Db>, id: String) -> Result<Task, AppError> {
    tasks::get(db.pool(), &id).await
}

#[tauri::command]
pub async fn task_list(db: State<'_, Db>, filter: TaskListFilter) -> Result<Vec<Task>, AppError> {
    tasks::list(db.pool(), filter).await
}

#[tauri::command]
pub async fn task_set_status(
    db: State<'_, Db>,
    id: String,
    status: String,
) -> Result<Task, AppError> {
    tasks::set_status(db.pool(), &id, &status).await
}

#[tauri::command]
pub async fn task_delete(db: State<'_, Db>, id: String) -> Result<(), AppError> {
    tasks::delete(db.pool(), &id).await
}

#[tauri::command]
pub async fn category_list(
    db: State<'_, Db>,
    include_archived: Option<bool>,
) -> Result<Vec<ActivityCategory>, AppError> {
    categories::list(db.pool(), include_archived.unwrap_or(false)).await
}

#[tauri::command]
pub async fn learning_topic_list(
    db: State<'_, Db>,
    include_archived: Option<bool>,
) -> Result<Vec<LearningTopic>, AppError> {
    learning::list_topics(db.pool(), include_archived.unwrap_or(false)).await
}

// ---------------------------------------------------------------------------
// T07 项目管理：项目与阶段。新建项目会写入通用阶段模板。
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn project_create(
    db: State<'_, Db>,
    input: ProjectCreateInput,
) -> Result<Project, AppError> {
    projects::create(db.pool(), input).await
}

#[tauri::command]
pub async fn project_update(
    db: State<'_, Db>,
    id: String,
    input: ProjectUpdateInput,
) -> Result<Project, AppError> {
    projects::update(db.pool(), &id, input).await
}

#[tauri::command]
pub async fn project_get(db: State<'_, Db>, id: String) -> Result<Project, AppError> {
    projects::get(db.pool(), &id).await
}

#[tauri::command]
pub async fn project_list(
    db: State<'_, Db>,
    status: Option<String>,
) -> Result<Vec<Project>, AppError> {
    projects::list(db.pool(), status.as_deref()).await
}

#[tauri::command]
pub async fn project_archive(db: State<'_, Db>, id: String) -> Result<Project, AppError> {
    projects::archive(db.pool(), &id).await
}

#[tauri::command]
pub async fn project_phase_create(
    db: State<'_, Db>,
    input: ProjectPhaseInput,
) -> Result<ProjectPhase, AppError> {
    projects::create_phase(db.pool(), input).await
}

#[tauri::command]
pub async fn project_phase_update(
    db: State<'_, Db>,
    id: String,
    input: ProjectPhaseUpdateInput,
) -> Result<ProjectPhase, AppError> {
    projects::update_phase(db.pool(), &id, input).await
}

#[tauri::command]
pub async fn project_phase_delete(db: State<'_, Db>, id: String) -> Result<(), AppError> {
    projects::delete_phase(db.pool(), &id).await
}

#[tauri::command]
pub async fn project_phase_reorder(
    db: State<'_, Db>,
    project_id: String,
    ordered_ids: Vec<String>,
) -> Result<Vec<ProjectPhase>, AppError> {
    projects::reorder_phases(db.pool(), &project_id, &ordered_ids).await
}

#[tauri::command]
pub async fn project_phase_list(
    db: State<'_, Db>,
    project_id: String,
) -> Result<Vec<ProjectPhase>, AppError> {
    projects::list_phases(db.pool(), &project_id).await
}

// ---------------------------------------------------------------------------
// T07 学习档案：学习方向、自定义目标与里程碑。
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn learning_topic_create(
    db: State<'_, Db>,
    input: LearningTopicInput,
) -> Result<LearningTopic, AppError> {
    learning::create_topic(db.pool(), input).await
}

#[tauri::command]
pub async fn learning_topic_update(
    db: State<'_, Db>,
    id: String,
    input: LearningTopicInput,
) -> Result<LearningTopic, AppError> {
    learning::update_topic(db.pool(), &id, input).await
}

#[tauri::command]
pub async fn learning_topic_archive(
    db: State<'_, Db>,
    id: String,
) -> Result<LearningTopic, AppError> {
    learning::archive_topic(db.pool(), &id).await
}

#[tauri::command]
pub async fn learning_goal_create(
    db: State<'_, Db>,
    input: LearningGoalInput,
) -> Result<LearningGoal, AppError> {
    learning::create_goal(db.pool(), input).await
}

#[tauri::command]
pub async fn learning_goal_update(
    db: State<'_, Db>,
    id: String,
    input: LearningGoalUpdateInput,
) -> Result<LearningGoal, AppError> {
    learning::update_goal(db.pool(), &id, input).await
}

#[tauri::command]
pub async fn learning_goal_archive(
    db: State<'_, Db>,
    id: String,
) -> Result<LearningGoal, AppError> {
    learning::archive_goal(db.pool(), &id).await
}

#[tauri::command]
pub async fn learning_goal_list(
    db: State<'_, Db>,
    learning_topic_id: String,
) -> Result<Vec<LearningGoal>, AppError> {
    learning::list_goals(db.pool(), &learning_topic_id).await
}

#[tauri::command]
pub async fn learning_milestone_create(
    db: State<'_, Db>,
    input: LearningMilestoneInput,
) -> Result<LearningMilestone, AppError> {
    learning::create_milestone(db.pool(), input).await
}

#[tauri::command]
pub async fn learning_milestone_update(
    db: State<'_, Db>,
    id: String,
    input: LearningMilestoneUpdateInput,
) -> Result<LearningMilestone, AppError> {
    learning::update_milestone(db.pool(), &id, input).await
}

#[tauri::command]
pub async fn learning_milestone_delete(db: State<'_, Db>, id: String) -> Result<(), AppError> {
    learning::delete_milestone(db.pool(), &id).await
}

#[tauri::command]
pub async fn learning_milestone_list(
    db: State<'_, Db>,
    learning_goal_id: String,
) -> Result<Vec<LearningMilestone>, AppError> {
    learning::list_milestones(db.pool(), &learning_goal_id).await
}

// ---------------------------------------------------------------------------
// T04 重复任务：规则维护。实例由 Rust 在任务日期范围查询时按需补齐。
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn recurrence_create(
    db: State<'_, Db>,
    input: RecurrenceRuleInput,
) -> Result<RecurrenceRule, AppError> {
    recurrence::create(db.pool(), input).await
}

#[tauri::command]
pub async fn recurrence_update(
    db: State<'_, Db>,
    id: String,
    input: RecurrenceRuleInput,
) -> Result<RecurrenceRule, AppError> {
    recurrence::update(db.pool(), &id, input).await
}

#[tauri::command]
pub async fn recurrence_list(
    db: State<'_, Db>,
    active_only: Option<bool>,
) -> Result<Vec<RecurrenceRule>, AppError> {
    recurrence::list(db.pool(), active_only.unwrap_or(false)).await
}

#[tauri::command]
pub async fn recurrence_set_active(
    db: State<'_, Db>,
    id: String,
    is_active: bool,
) -> Result<RecurrenceRule, AppError> {
    recurrence::set_active(db.pool(), &id, is_active).await
}

// ---------------------------------------------------------------------------
// T05 首页与日程：按本地日期汇总当天数据。
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn dashboard_get_summary(
    db: State<'_, Db>,
    date: String,
) -> Result<DashboardSummary, AppError> {
    dashboard::summary(db.pool(), &date).await
}

// ---------------------------------------------------------------------------
// T06 本地快速输入：纯本地规则解析，只返回草稿，不写库。
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn quick_parse_input(text: String, base_date: String) -> Result<QuickParseResult, AppError> {
    quick_input::parse_with_base_date(&text, &base_date)
}

// ---------------------------------------------------------------------------
// 粘贴时间表：整段文本本地解析，用户确认后一次事务保存。
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn schedule_import_preview(
    db: State<'_, Db>,
    text: String,
    date: String,
) -> Result<SchedulePreview, AppError> {
    schedule_import::preview(db.pool(), &text, &date).await
}

#[tauri::command]
pub async fn schedule_import_commit(
    db: State<'_, Db>,
    date: String,
    items: Vec<ScheduleImportItem>,
) -> Result<Vec<Task>, AppError> {
    schedule_import::commit(db.pool(), &date, items).await
}

// ---------------------------------------------------------------------------
// T08 全局计时器：状态机与持久化在 timer_service 中完成。
// 事务提交后再通知前端刷新，事件不作为数据的唯一来源。
// ---------------------------------------------------------------------------

fn emit_timer_state(app: &AppHandle) {
    let _ = app.emit("timer-state-changed", ());
}

#[tauri::command]
pub async fn timer_start(
    app: AppHandle,
    db: State<'_, Db>,
    input: TimerStartInput,
) -> Result<TimerState, AppError> {
    let state = timer_service::start(db.pool(), input).await?;
    emit_timer_state(&app);
    Ok(state)
}

#[tauri::command]
pub async fn timer_pause(
    app: AppHandle,
    db: State<'_, Db>,
    pause_reason: Option<String>,
) -> Result<TimerState, AppError> {
    let state = timer_service::pause(db.pool(), pause_reason).await?;
    emit_timer_state(&app);
    Ok(state)
}

#[tauri::command]
pub async fn timer_resume(
    app: AppHandle,
    db: State<'_, Db>,
    session_id: String,
) -> Result<TimerState, AppError> {
    let state = timer_service::resume(db.pool(), &session_id).await?;
    emit_timer_state(&app);
    Ok(state)
}

#[tauri::command]
pub async fn timer_stop(
    app: AppHandle,
    db: State<'_, Db>,
    session_id: String,
) -> Result<TimerState, AppError> {
    let state = timer_service::stop(db.pool(), &session_id).await?;
    emit_timer_state(&app);
    Ok(state)
}

#[tauri::command]
pub async fn timer_get_state(db: State<'_, Db>) -> Result<TimerState, AppError> {
    timer_service::get_state(db.pool()).await
}

#[tauri::command]
pub async fn timer_resolve_recovery(
    app: AppHandle,
    db: State<'_, Db>,
    input: RecoveryResolutionInput,
) -> Result<TimerState, AppError> {
    let state = timer_service::resolve_recovery(db.pool(), input).await?;
    emit_timer_state(&app);
    Ok(state)
}

#[tauri::command]
pub async fn timer_history(
    db: State<'_, Db>,
    limit: Option<i64>,
) -> Result<Vec<TimerSessionDetail>, AppError> {
    timer_service::history(db.pool(), limit).await
}

#[tauri::command]
pub async fn timer_focus_totals(db: State<'_, Db>) -> Result<FocusTotals, AppError> {
    timer_service::focus_totals(db.pool()).await
}

// ---------------------------------------------------------------------------
// T09 提醒（架构 5.11）：创建、改期、取消后立即通知前端刷新；
// 实际通知由 Rust 后台调度线程在到期时发送，不依赖页面停留在提醒入口。
// ---------------------------------------------------------------------------

/// 提醒变更事件：前端收到后重新读取任务与首页汇总。
fn emit_reminders_changed(app: &AppHandle) {
    let _ = app.emit("reminders-changed", ());
}

#[tauri::command]
pub async fn reminder_create(
    app: AppHandle,
    db: State<'_, Db>,
    input: ReminderInput,
) -> Result<Reminder, AppError> {
    let reminder = reminders::create(db.pool(), input).await?;
    emit_reminders_changed(&app);
    Ok(reminder)
}

#[tauri::command]
pub async fn reminder_list_for_task(
    db: State<'_, Db>,
    task_id: String,
) -> Result<Vec<Reminder>, AppError> {
    reminders::list_for_task(db.pool(), &task_id).await
}

#[tauri::command]
pub async fn reminder_reschedule(
    app: AppHandle,
    db: State<'_, Db>,
    id: String,
    remind_at: String,
) -> Result<Reminder, AppError> {
    let reminder = reminders::reschedule(db.pool(), &id, &remind_at).await?;
    emit_reminders_changed(&app);
    Ok(reminder)
}

#[tauri::command]
pub async fn reminder_cancel(
    app: AppHandle,
    db: State<'_, Db>,
    id: String,
) -> Result<Reminder, AppError> {
    let reminder = reminders::cancel(db.pool(), &id).await?;
    emit_reminders_changed(&app);
    Ok(reminder)
}

// ---------------------------------------------------------------------------
// T10 时间统计（架构 8.9 / 第 12 章）
// 统计从原始 Focus 片段计算，图表、摘要与下钻明细共用同一口径。
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn stats_get_summary(
    db: State<'_, Db>,
    query: StatsQuery,
) -> Result<StatsSummary, AppError> {
    stats::summary(db.pool(), query).await
}

#[tauri::command]
pub async fn stats_list_records(
    db: State<'_, Db>,
    query: StatsRecordsQuery,
) -> Result<StatsRecordList, AppError> {
    stats::records(db.pool(), query).await
}
