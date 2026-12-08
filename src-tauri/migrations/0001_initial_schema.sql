-- Personal Life Hub 初始数据结构
-- 依据《阶段三系统架构设计 v1.0》第 4、5、6 章：
-- 主键为应用生成的 UUID 字符串；时刻保存为 UTC RFC 3339 字符串；
-- 纯日期保存为 YYYY-MM-DD；布尔值使用 INTEGER 0/1；枚举使用 TEXT + CHECK。

CREATE TABLE activity_categories (
    id              TEXT PRIMARY KEY NOT NULL,
    name            TEXT NOT NULL,
    category_type   TEXT NOT NULL DEFAULT 'general'
                    CHECK (category_type IN ('general', 'learning')),
    color           TEXT,
    sort_order      INTEGER NOT NULL DEFAULT 0,
    is_archived     INTEGER NOT NULL DEFAULT 0 CHECK (is_archived IN (0, 1)),
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);

CREATE INDEX idx_activity_categories_archived
    ON activity_categories (is_archived, sort_order);

CREATE TABLE learning_topics (
    id              TEXT PRIMARY KEY NOT NULL,
    name            TEXT NOT NULL,
    color           TEXT,
    is_archived     INTEGER NOT NULL DEFAULT 0 CHECK (is_archived IN (0, 1)),
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);

CREATE INDEX idx_learning_topics_archived
    ON learning_topics (is_archived, name);

CREATE TABLE projects (
    id              TEXT PRIMARY KEY NOT NULL,
    name            TEXT NOT NULL,
    description     TEXT,
    status          TEXT NOT NULL DEFAULT 'active'
                    CHECK (status IN ('active', 'completed', 'archived')),
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);

CREATE INDEX idx_projects_status ON projects (status);

CREATE TABLE project_phases (
    id              TEXT PRIMARY KEY NOT NULL,
    project_id      TEXT NOT NULL REFERENCES projects (id) ON DELETE RESTRICT,
    name            TEXT NOT NULL,
    description     TEXT,
    sort_order      INTEGER NOT NULL,
    status          TEXT NOT NULL DEFAULT 'todo'
                    CHECK (status IN ('todo', 'in_progress', 'completed', 'archived')),
    started_at      TEXT,
    completed_at    TEXT,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);

CREATE INDEX idx_project_phases_order ON project_phases (project_id, sort_order);

CREATE TABLE task_recurrence_rules (
    id                          TEXT PRIMARY KEY NOT NULL,
    title                       TEXT NOT NULL,
    description                 TEXT,
    frequency                   TEXT NOT NULL CHECK (frequency IN ('daily', 'weekly')),
    weekdays_mask               INTEGER
                                CHECK (weekdays_mask IS NULL OR (weekdays_mask BETWEEN 1 AND 127)),
    start_date                  TEXT NOT NULL,
    end_date                    TEXT,
    category_id                 TEXT REFERENCES activity_categories (id) ON DELETE SET NULL,
    learning_topic_id           TEXT REFERENCES learning_topics (id) ON DELETE SET NULL,
    project_id                  TEXT REFERENCES projects (id) ON DELETE SET NULL,
    project_phase_id            TEXT REFERENCES project_phases (id) ON DELETE SET NULL,
    estimated_duration_minutes  INTEGER CHECK (estimated_duration_minutes IS NULL OR estimated_duration_minutes > 0),
    is_active                   INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at                  TEXT NOT NULL,
    updated_at                  TEXT NOT NULL,
    -- 每周规则必须至少选择一个星期，每日规则不使用位掩码
    CHECK (
        (frequency = 'daily' AND weekdays_mask IS NULL)
        OR (frequency = 'weekly' AND weekdays_mask IS NOT NULL AND weekdays_mask BETWEEN 1 AND 127)
    )
);

CREATE INDEX idx_task_recurrence_rules_active
    ON task_recurrence_rules (is_active, start_date);

CREATE TABLE tasks (
    id                          TEXT PRIMARY KEY NOT NULL,
    title                       TEXT NOT NULL,
    description                 TEXT,
    status                      TEXT NOT NULL DEFAULT 'todo'
                                CHECK (status IN ('todo', 'in_progress', 'partially_completed', 'completed', 'cancelled')),
    category_id                 TEXT REFERENCES activity_categories (id) ON DELETE SET NULL,
    learning_topic_id           TEXT REFERENCES learning_topics (id) ON DELETE SET NULL,
    project_id                  TEXT REFERENCES projects (id) ON DELETE SET NULL,
    project_phase_id            TEXT REFERENCES project_phases (id) ON DELETE SET NULL,
    due_date                    TEXT CHECK (due_date IS NULL OR due_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    scheduled_start_at          TEXT,
    estimated_duration_minutes  INTEGER CHECK (estimated_duration_minutes IS NULL OR estimated_duration_minutes > 0),
    recurrence_rule_id          TEXT REFERENCES task_recurrence_rules (id) ON DELETE RESTRICT,
    occurrence_date             TEXT CHECK (occurrence_date IS NULL OR occurrence_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    sort_order                  INTEGER NOT NULL DEFAULT 0,
    created_at                  TEXT NOT NULL,
    updated_at                  TEXT NOT NULL,
    completed_at                TEXT,
    -- 计划开始时间与预计时长必须同时为空或同时有值
    CHECK (
        (scheduled_start_at IS NULL AND estimated_duration_minutes IS NULL)
        OR (scheduled_start_at IS NOT NULL AND estimated_duration_minutes IS NOT NULL)
    ),
    -- 重复规则与发生日期必须同时有值或同时为空
    CHECK (
        (recurrence_rule_id IS NULL AND occurrence_date IS NULL)
        OR (recurrence_rule_id IS NOT NULL AND occurrence_date IS NOT NULL)
    )
);

CREATE INDEX idx_tasks_status_due_date ON tasks (status, due_date);
CREATE INDEX idx_tasks_scheduled_start_at ON tasks (scheduled_start_at);
CREATE INDEX idx_tasks_occurrence_date ON tasks (occurrence_date);
CREATE INDEX idx_tasks_project ON tasks (project_id, project_phase_id);
CREATE INDEX idx_tasks_category ON tasks (category_id);
-- 同一重复规则、同一发生日期最多一个任务实例
CREATE UNIQUE INDEX uq_tasks_recurrence_occurrence
    ON tasks (recurrence_rule_id, occurrence_date)
    WHERE recurrence_rule_id IS NOT NULL;

CREATE TABLE learning_goals (
    id                  TEXT PRIMARY KEY NOT NULL,
    learning_topic_id   TEXT NOT NULL REFERENCES learning_topics (id) ON DELETE RESTRICT,
    title               TEXT NOT NULL,
    description         TEXT,
    start_date          TEXT,
    target_date         TEXT,
    status              TEXT NOT NULL DEFAULT 'not_started'
                        CHECK (status IN ('not_started', 'in_progress', 'completed', 'archived')),
    completed_at        TEXT,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);

CREATE INDEX idx_learning_goals_topic_status
    ON learning_goals (learning_topic_id, status);

CREATE TABLE learning_milestones (
    id                  TEXT PRIMARY KEY NOT NULL,
    learning_goal_id    TEXT NOT NULL REFERENCES learning_goals (id) ON DELETE RESTRICT,
    title               TEXT NOT NULL,
    description         TEXT,
    sort_order          INTEGER NOT NULL,
    status              TEXT NOT NULL DEFAULT 'todo'
                        CHECK (status IN ('todo', 'in_progress', 'completed')),
    completed_at        TEXT
);

CREATE INDEX idx_learning_milestones_order
    ON learning_milestones (learning_goal_id, sort_order);

CREATE TABLE time_sessions (
    id                      TEXT PRIMARY KEY NOT NULL,
    title                   TEXT NOT NULL,
    task_id                 TEXT REFERENCES tasks (id) ON DELETE SET NULL,
    category_id             TEXT NOT NULL REFERENCES activity_categories (id) ON DELETE RESTRICT,
    learning_topic_id       TEXT REFERENCES learning_topics (id) ON DELETE SET NULL,
    project_id              TEXT REFERENCES projects (id) ON DELETE SET NULL,
    project_phase_id        TEXT REFERENCES project_phases (id) ON DELETE SET NULL,
    status                  TEXT NOT NULL DEFAULT 'running'
                            CHECK (status IN ('running', 'paused', 'completed', 'needs_review', 'discarded')),
    started_at              TEXT NOT NULL,
    ended_at                TEXT,
    recovery_detected_at    TEXT,
    created_at              TEXT NOT NULL,
    updated_at              TEXT NOT NULL
);

CREATE INDEX idx_time_sessions_status ON time_sessions (status);
CREATE INDEX idx_time_sessions_started_at ON time_sessions (started_at);
CREATE INDEX idx_time_sessions_task ON time_sessions (task_id);
CREATE INDEX idx_time_sessions_category ON time_sessions (category_id);
CREATE INDEX idx_time_sessions_project ON time_sessions (project_id);
-- 全局最多一个 running Session
CREATE UNIQUE INDEX uq_time_sessions_single_running
    ON time_sessions (status)
    WHERE status = 'running';

CREATE TABLE time_segments (
    id                  TEXT PRIMARY KEY NOT NULL,
    session_id          TEXT NOT NULL REFERENCES time_sessions (id) ON DELETE CASCADE,
    segment_type        TEXT NOT NULL CHECK (segment_type IN ('focus', 'pause')),
    started_at          TEXT NOT NULL,
    ended_at            TEXT,
    pause_reason        TEXT,
    is_provisional      INTEGER NOT NULL DEFAULT 0 CHECK (is_provisional IN (0, 1))
);

CREATE INDEX idx_time_segments_session_started
    ON time_segments (session_id, started_at);
CREATE INDEX idx_time_segments_type_started
    ON time_segments (segment_type, started_at);
-- 同一 Session 最多一个未结束的 Focus
CREATE UNIQUE INDEX uq_time_segments_open_focus
    ON time_segments (session_id)
    WHERE ended_at IS NULL AND segment_type = 'focus';

CREATE TABLE reminders (
    id              TEXT PRIMARY KEY NOT NULL,
    task_id         TEXT NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
    remind_at       TEXT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'pending'
                    CHECK (status IN ('pending', 'notified', 'cancelled', 'missed')),
    notified_at     TEXT,
    created_at      TEXT NOT NULL,
    -- 同一任务、同一提醒时间不得重复
    UNIQUE (task_id, remind_at)
);

CREATE INDEX idx_reminders_status_remind_at ON reminders (status, remind_at);

CREATE TABLE app_settings (
    key         TEXT PRIMARY KEY NOT NULL,
    value       TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);
