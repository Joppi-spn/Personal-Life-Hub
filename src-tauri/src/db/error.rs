use serde::ser::{SerializeStruct, Serializer};
use serde::Serialize;

/// 统一错误类型。
///
/// 对外序列化为 `{ code, message }`，前端根据 `code` 展示提示，
/// 不解析 SQLite/SQLx 的原始错误文本（架构 13.1）。
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("任务不存在")]
    TaskNotFound,

    #[error("时间块任务需要同时填写计划开始时间和预计时长，且预计时长必须大于 0")]
    InvalidTaskSchedule,

    #[error("项目阶段不属于所选项目")]
    ProjectPhaseMismatch,

    #[error("学习方向只能关联学习分类，请先选择学习分类")]
    LearningTopicRequired,

    #[error("所选活动分类已不存在，请保留当前输入并重新选择分类")]
    CategoryNotFound,

    #[error("已有计时器正在运行，请先暂停或结束")]
    TimerAlreadyRunning,

    #[error("计时记录不存在")]
    TimerNotFound,

    #[error("当前计时器未运行")]
    TimerNotRunning,

    #[error("该计时记录不能恢复")]
    TimerNotPaused,

    #[error("该计时记录需要核对")]
    TimerNeedsReview,

    #[error("结束时间不能早于开始时间")]
    InvalidTimeRange,

    #[error("提醒不存在")]
    ReminderNotFound,

    #[error("{0}不存在")]
    NotFound(&'static str),

    #[error("{0}")]
    Validation(String),

    #[error("数据库操作失败，请稍后重试")]
    Database,
}

impl AppError {
    /// 对外错误码（架构 13.1）。
    pub fn code(&self) -> &'static str {
        match self {
            AppError::TaskNotFound => "TASK_NOT_FOUND",
            AppError::InvalidTaskSchedule => "INVALID_TASK_SCHEDULE",
            AppError::ProjectPhaseMismatch => "PROJECT_PHASE_MISMATCH",
            AppError::LearningTopicRequired => "LEARNING_TOPIC_REQUIRED",
            AppError::CategoryNotFound => "CATEGORY_NOT_FOUND",
            AppError::TimerAlreadyRunning => "TIMER_ALREADY_RUNNING",
            AppError::TimerNotFound => "TIMER_NOT_FOUND",
            AppError::TimerNotRunning => "TIMER_NOT_RUNNING",
            AppError::TimerNotPaused => "TIMER_NOT_PAUSED",
            AppError::TimerNeedsReview => "TIMER_NEEDS_REVIEW",
            AppError::InvalidTimeRange => "INVALID_TIME_RANGE",
            AppError::ReminderNotFound => "REMINDER_NOT_FOUND",
            AppError::NotFound(_) => "NOT_FOUND",
            AppError::Validation(_) => "VALIDATION_ERROR",
            AppError::Database => "DATABASE_ERROR",
        }
    }

    /// 写入类操作统一使用的错误转换：
    /// 唯一约束和外键约束转换为可读的校验错误，其余保留为数据库错误。
    /// 详细底层信息只写入日志，不返回前端。
    pub fn from_write(error: sqlx::Error) -> Self {
        if let sqlx::Error::Database(ref database_error) = error {
            if database_error.is_unique_violation() {
                eprintln!("[db] 唯一性约束冲突: {database_error}");
                return AppError::Validation("数据已存在或违反唯一性约束".to_string());
            }
            if database_error.is_foreign_key_violation() {
                eprintln!("[db] 外键约束冲突: {database_error}");
                return AppError::Validation("关联的数据不存在或已被引用".to_string());
            }
        }
        AppError::from(error)
    }
}

impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        eprintln!("[db] SQLx 错误: {error:?}");
        AppError::Database
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_struct("AppError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}
