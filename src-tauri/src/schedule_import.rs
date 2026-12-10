//! 粘贴时间表：把聊天中生成的整段 Markdown / 纯文本日程解析成任务草稿。
//!
//! 解析只返回预览，不写数据库；用户在预览中修改、勾选并确认后，
//! `commit` 才复用统一任务校验，在同一事务中保存所选时间块。
//!
//! 识别规则：
//! - 忽略行首 Markdown 编号、项目符号、加粗标记与多余空格；
//! - 时间块形如 `13:00—14:00｜标题`，也支持时间范围后直接用空格接标题；
//! - 时间范围兼容 —、–、-（以及全角连字符和 ~），标题分隔符兼容 ｜ 与 |；
//! - 时间块之后的段落、项目符号与空行归入备注，保留换行；
//! - “第X阶段：……”这类章节标题只用于分隔，不进入任务；
//! - 正文中单独出现的时间（例如“19:00 前完成”）只保留在备注里，不另建任务。

use chrono::{DateTime, Local, NaiveDate, NaiveTime, SecondsFormat, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::db::error::AppError;
use crate::db::models::{Task, TaskCreateInput};
use crate::db::stats;
use crate::db::{tasks, validation};

/// 预览中的一个时间块。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleItem {
    pub start_time: String,
    pub end_time: String,
    pub duration_minutes: i64,
    pub title: String,
    pub note: String,
    /// 原文本中的行号（从 1 开始），用于逐行核对。
    pub line_number: usize,
    pub raw_line: String,
    /// 同一天已有标题、开始时间与时长完全相同的任务。
    pub duplicate: bool,
}

/// 疑似时间块但无法导入的行。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleParseError {
    pub line_number: usize,
    pub raw_line: String,
    pub message: String,
}

/// 粘贴解析结果：有效时间块与需要修正的行。
#[derive(Debug, Clone, Default)]
pub struct ParsedSchedule {
    pub items: Vec<ScheduleItem>,
    pub errors: Vec<ScheduleParseError>,
}

/// 预览响应，字段与前端 `SchedulePreview` 一一对应。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchedulePreview {
    pub date: String,
    pub items: Vec<ScheduleItem>,
    pub errors: Vec<ScheduleParseError>,
    /// 所有有效时间块的预计总时长（分钟）。
    pub total_minutes: i64,
}

/// 确认导入的一项日程。起止时间由前端预览中的可编辑值传入。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleImportItem {
    pub start_time: String,
    pub end_time: String,
    pub title: String,
    pub note: Option<String>,
}

// ---------------------------------------------------------------------------
// 解析
// ---------------------------------------------------------------------------

struct PendingBlock {
    item: ScheduleItem,
    note_lines: Vec<String>,
}

struct RawRange {
    start_hour: u32,
    start_minute: u32,
    end_hour: u32,
    end_minute: u32,
    title: String,
}

/// 只做本地规则解析，不访问数据库。
pub fn parse_text(text: &str) -> ParsedSchedule {
    let mut parsed = ParsedSchedule::default();
    let mut pending: Option<PendingBlock> = None;

    for (index, raw_line) in text.lines().enumerate() {
        let line_number = index + 1;
        let detection = clean_for_detection(raw_line);

        if is_section_heading(detection.trim()) {
            push_pending(&mut parsed.items, pending.take());
            continue;
        }

        if let Some(range) = match_time_range(detection.trim()) {
            push_pending(&mut parsed.items, pending.take());
            match build_item(raw_line, line_number, range) {
                Ok(item) => {
                    pending = Some(PendingBlock {
                        item,
                        note_lines: Vec::new(),
                    })
                }
                Err(message) => parsed.errors.push(ScheduleParseError {
                    line_number,
                    raw_line: raw_line.trim().to_string(),
                    message,
                }),
            }
            continue;
        }

        // 只有已识别的时间块才能吸收后续正文；前言或错误行之后的正文不归入任何任务。
        if let Some(current) = pending.as_mut() {
            current.note_lines.push(raw_line.trim().to_string());
        }
    }

    push_pending(&mut parsed.items, pending.take());
    parsed
}

fn push_pending(items: &mut Vec<ScheduleItem>, pending: Option<PendingBlock>) {
    let Some(mut pending) = pending else {
        return;
    };

    let note = pending.note_lines.join("\n");
    pending.item.note = note.trim().to_string();
    items.push(pending.item);
}

/// 去掉加粗标记与行首编号 / 项目符号，只用于识别时间块与章节标题。
fn clean_for_detection(line: &str) -> String {
    let without_bold = line.replace("**", "").replace("__", "");
    strip_list_prefix(without_bold.trim_start()).to_string()
}

fn strip_list_prefix(mut text: &str) -> &str {
    loop {
        let trimmed = text.trim_start();

        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("+ "))
            .or_else(|| trimmed.strip_prefix("• "))
        {
            text = rest;
            continue;
        }

        let digit_len = trimmed.bytes().take_while(|byte| byte.is_ascii_digit()).count();
        if digit_len > 0 && digit_len <= 2 {
            let (_, rest) = trimmed.split_at(digit_len);
            if let Some(after) = rest
                .strip_prefix('.')
                .or_else(|| rest.strip_prefix('、'))
                .or_else(|| rest.strip_prefix('．'))
                .or_else(|| rest.strip_prefix(')'))
            {
                text = after;
                continue;
            }
        }

        return trimmed;
    }
}

/// “第一阶段：游戏前的两小时”这类章节标题只用于分隔。
fn is_section_heading(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('第') else {
        return false;
    };

    let number_len = rest
        .chars()
        .take_while(|ch| is_cn_numeral(*ch) || ch.is_ascii_digit())
        .count();
    if number_len == 0 {
        return false;
    }

    let rest: String = rest.chars().skip(number_len).collect();
    for word in ["阶段", "部分", "章", "节"] {
        if let Some(after) = rest.strip_prefix(word) {
            let after = after.trim_start();
            return after.starts_with('：') || after.starts_with(':');
        }
    }

    false
}

fn is_cn_numeral(ch: char) -> bool {
    matches!(
        ch,
        '一' | '二' | '三' | '四' | '五' | '六' | '七' | '八' | '九' | '十' | '百' | '千' | '零' | '〇' | '两'
    )
}

fn match_time_range(line: &str) -> Option<RawRange> {
    let chars: Vec<char> = line.chars().collect();
    let (mut index, start_hour, start_minute) = parse_clock_at(&chars, 0)?;

    while index < chars.len() && chars[index].is_whitespace() {
        index += 1;
    }
    let separator = *chars.get(index)?;
    if !matches!(separator, '—' | '–' | '-' | '－' | '~') {
        return None;
    }
    index += 1;
    while index < chars.len() && chars[index].is_whitespace() {
        index += 1;
    }

    let (end_index, end_hour, end_minute) = parse_clock_at(&chars, index)?;
    let mut title_start = end_index;
    while title_start < chars.len() && chars[title_start].is_whitespace() {
        title_start += 1;
    }

    let mut title: String = chars[title_start..].iter().collect();
    title = title.trim().to_string();
    if let Some(stripped) = title
        .strip_prefix('｜')
        .or_else(|| title.strip_prefix('|'))
    {
        title = stripped.trim().to_string();
    }

    Some(RawRange {
        start_hour,
        start_minute,
        end_hour,
        end_minute,
        title,
    })
}

fn parse_clock_at(chars: &[char], start: usize) -> Option<(usize, u32, u32)> {
    let mut index = start;
    let mut hour = 0u32;
    let mut hour_digits = 0usize;
    while index < chars.len() && hour_digits < 2 && chars[index].is_ascii_digit() {
        hour = hour * 10 + chars[index].to_digit(10)?;
        index += 1;
        hour_digits += 1;
    }
    if hour_digits == 0 {
        return None;
    }

    match chars.get(index) {
        Some(':') | Some('：') => index += 1,
        _ => return None,
    }

    let mut minute = 0u32;
    let mut minute_digits = 0usize;
    while index < chars.len() && minute_digits < 2 && chars[index].is_ascii_digit() {
        minute = minute * 10 + chars[index].to_digit(10)?;
        index += 1;
        minute_digits += 1;
    }
    if minute_digits == 0 {
        return None;
    }

    Some((index, hour, minute))
}

fn build_item(
    raw_line: &str,
    line_number: usize,
    range: RawRange,
) -> Result<ScheduleItem, String> {
    let start_time = format_clock(range.start_hour, range.start_minute);
    let end_time = format_clock(range.end_hour, range.end_minute);

    if range.start_hour > 23 || range.start_minute > 59 {
        return Err(format!("开始时间「{start_time}」非法，请修正或跳过该行"));
    }
    if range.end_hour > 23 || range.end_minute > 59 {
        return Err(format!("结束时间「{end_time}」非法，请修正或跳过该行"));
    }

    let start = (range.start_hour * 60 + range.start_minute) as i64;
    let end = (range.end_hour * 60 + range.end_minute) as i64;
    if end <= start {
        return Err(format!(
            "结束时间 {end_time} 不晚于开始时间 {start_time}，请修正或跳过该行"
        ));
    }

    if range.title.is_empty() {
        return Err("缺少任务标题，请补充为“开始时间—结束时间｜标题”或跳过该行".to_string());
    }

    Ok(ScheduleItem {
        start_time,
        end_time,
        duration_minutes: end - start,
        title: range.title,
        note: String::new(),
        line_number,
        raw_line: raw_line.trim().to_string(),
        duplicate: false,
    })
}

fn format_clock(hour: u32, minute: u32) -> String {
    format!("{hour:02}:{minute:02}")
}

// ---------------------------------------------------------------------------
// 预览：解析 + 同一天重复检测
// ---------------------------------------------------------------------------

struct ExistingBlock {
    title: String,
    start_time: String,
    duration_minutes: i64,
}

/// 解析整段文本并标记同一天已存在的时间块；不写数据库。
pub async fn preview(
    pool: &SqlitePool,
    text: &str,
    date: &str,
) -> Result<SchedulePreview, AppError> {
    let date_key = parse_date_key(date)?;
    let mut parsed = parse_text(text);
    let existing = existing_blocks(pool, date_key).await?;

    for item in &mut parsed.items {
        item.duplicate = existing.iter().any(|block| {
            block.title == item.title
                && block.start_time == item.start_time
                && block.duration_minutes == item.duration_minutes
        });
    }

    let total_minutes = parsed.items.iter().map(|item| item.duration_minutes).sum();

    Ok(SchedulePreview {
        date: date_key.format("%Y-%m-%d").to_string(),
        items: parsed.items,
        errors: parsed.errors,
        total_minutes,
    })
}

async fn existing_blocks(
    pool: &SqlitePool,
    day: NaiveDate,
) -> Result<Vec<ExistingBlock>, AppError> {
    let (day_start, day_end) = stats::local_day_bounds(day);
    let rows = sqlx::query_as::<_, (String, String, i64)>(
        "SELECT title, scheduled_start_at, estimated_duration_minutes FROM tasks \
         WHERE scheduled_start_at IS NOT NULL AND estimated_duration_minutes IS NOT NULL \
           AND scheduled_start_at >= ? AND scheduled_start_at < ?",
    )
    .bind(format_utc(day_start))
    .bind(format_utc(day_end))
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .filter_map(|(title, start_at, duration_minutes)| {
            let parsed = DateTime::parse_from_rfc3339(&start_at).ok()?;
            let local = parsed.with_timezone(&Local);
            Some(ExistingBlock {
                title: title.trim().to_string(),
                start_time: local.format("%H:%M").to_string(),
                duration_minutes,
            })
        })
        .collect())
}

// ---------------------------------------------------------------------------
// 保存：校验全部通过后在一个事务中写入
// ---------------------------------------------------------------------------

/// 把用户确认后的时间块保存为普通任务。
pub async fn commit(
    pool: &SqlitePool,
    date: &str,
    items: Vec<ScheduleImportItem>,
) -> Result<Vec<Task>, AppError> {
    let day = parse_date_key(date)?;
    if items.is_empty() {
        return Err(AppError::Validation(
            "请至少选择一项日程后再导入".to_string(),
        ));
    }

    let mut inputs = Vec::with_capacity(items.len());
    for (index, item) in items.into_iter().enumerate() {
        let title = validation::require_text(&item.title, "任务标题")?;
        let start = parse_clock_minutes(&item.start_time)?;
        let end = parse_clock_minutes(&item.end_time)?;
        if end <= start {
            return Err(AppError::Validation(format!(
                "第 {} 项「{}」的结束时间必须晚于开始时间",
                index + 1,
                title
            )));
        }

        inputs.push(TaskCreateInput {
            title,
            description: validation::optional_text(item.note.as_deref()),
            category_id: None,
            learning_topic_id: None,
            project_id: None,
            project_phase_id: None,
            due_date: None,
            scheduled_start_at: Some(local_to_utc(day, start)?),
            estimated_duration_minutes: Some(end - start),
            recurrence_rule_id: None,
            occurrence_date: None,
            sort_order: None,
        });
    }

    tasks::create_many(pool, inputs).await
}

fn parse_date_key(value: &str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::Validation("导入日期必须是 YYYY-MM-DD 格式".to_string()))
}

fn parse_clock_minutes(value: &str) -> Result<i64, AppError> {
    let value = value.trim();
    let (hour_text, minute_text) = value
        .split_once(':')
        .or_else(|| value.split_once('：'))
        .ok_or_else(|| AppError::Validation(format!("时间「{value}」必须使用 HH:mm 格式")))?;

    let hour: u32 = hour_text
        .trim()
        .parse()
        .map_err(|_| AppError::Validation(format!("时间「{value}」的小时无效")))?;
    let minute: u32 = minute_text
        .trim()
        .parse()
        .map_err(|_| AppError::Validation(format!("时间「{value}」的分钟无效")))?;

    if hour > 23 || minute > 59 {
        return Err(AppError::Validation(format!("时间「{value}」无效")));
    }

    Ok((hour * 60 + minute) as i64)
}

fn local_to_utc(day: NaiveDate, minutes: i64) -> Result<String, AppError> {
    let time = NaiveTime::from_hms_opt((minutes / 60) as u32, (minutes % 60) as u32, 0)
        .ok_or_else(|| AppError::Validation("时间块时间无效".to_string()))?;
    Local
        .from_local_datetime(&day.and_time(time))
        .earliest()
        .map(|value| value.with_timezone(&Utc))
        .map(format_utc)
        .ok_or_else(|| AppError::Validation("该本地时间在当前时区不存在".to_string()))
}

fn format_utc(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Secs, true)
}
