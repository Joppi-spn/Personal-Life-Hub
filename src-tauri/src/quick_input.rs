//! T06 本地快速输入：把一句中文按固定规则解析成任务草稿。
//!
//! 解析只产出候选字段与需要用户确认的问题，**不创建任何任务**；
//! 保存仍走 T03 的统一任务创建命令，校验规则与手动创建完全一致。
//!
//! 首批支持表达（架构与 UI/UX 设计约定的 P0 范围）：
//! - 相对日期：今天 / 今日 / 明天 / 明日 / 后天 / 大后天；
//! - 明确日期：`2026年12月25日`、`2026-12-25`、`2026/12/25`、`12月25日`、`12月25号`；
//! - 明确开始时间：`14:00`、`14点`、`14点30分`、`14点半`、`下午2点`、`晚上八点`；
//! - 预计时长：`两小时`、`2个小时`、`90分钟`、`半小时`、`一个半小时`；
//! - 其余文本按任务标题保留。
//!
//! 不能确定的内容不猜：`下午` 这类时段词单独出现时只提示补充开始时间；
//! 非法日期（例如 `2026-02-30`）只提示修正，绝不自动滚到另一天。

use chrono::{Datelike, Days, NaiveDate};
use serde::Serialize;

use crate::db::AppError;

/// 快速输入解析结果。字段与前端 `QuickParseResult` 一一对应。
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QuickParseResult {
    /// 用户原句，原样保留用于核对。
    pub raw_text: String,
    pub title: Option<String>,
    /// 本地日期 YYYY-MM-DD；只解析出日期时也返回。
    pub date: Option<String>,
    /// 本地开始时间 HH:mm。
    pub start_time: Option<String>,
    pub duration_minutes: Option<i64>,
    /// 需要用户补充的字段名（中文），例如 `开始时间`。
    pub missing_fields: Vec<String>,
    /// 需要用户修正或确认的问题说明。
    pub warnings: Vec<String>,
}

/// 按基准日期（用户电脑本地日期）解析一句快速输入。
pub fn parse(raw: &str, base_date: NaiveDate) -> QuickParseResult {
    let mut scanner = Scanner::new(raw);
    let mut warnings = Vec::new();

    let date = scan_date(&mut scanner, base_date, &mut warnings);
    let time = scan_time(&mut scanner, &mut warnings);
    let duration = scan_duration(&mut scanner);
    let title = scanner.remaining_title();

    let mut missing_fields = Vec::new();
    if title.is_none() {
        missing_fields.push("任务标题".to_string());
    }

    // 出现了任意一个时间块字段，就按「时间块任务」理解，并提示补齐其余字段。
    let schedule_intent = date.is_some() || time.is_some() || duration.is_some();
    if schedule_intent {
        if date.is_none() {
            missing_fields.push("执行日期".to_string());
        }
        if time.is_none() {
            missing_fields.push("开始时间".to_string());
        }
        if duration.is_none() {
            missing_fields.push("预计时长".to_string());
        }
    }

    QuickParseResult {
        raw_text: raw.trim().to_string(),
        title,
        date,
        start_time: time,
        duration_minutes: duration,
        missing_fields,
        warnings,
    }
}

/// 命令层入口：基准日期由前端传入本地日期，非法基准日期直接报校验错误。
pub fn parse_with_base_date(raw: &str, base_date: &str) -> Result<QuickParseResult, AppError> {
    let base = NaiveDate::parse_from_str(base_date.trim(), "%Y-%m-%d").map_err(|_| {
        AppError::Validation("基准日期必须是 YYYY-MM-DD 格式的本地日期".to_string())
    })?;
    Ok(parse(raw, base))
}

// ---------------------------------------------------------------------------
// 扫描器：用掩码记录已消费的字符，剩余字符就是任务标题。
// ---------------------------------------------------------------------------

struct Scanner {
    chars: Vec<char>,
    used: Vec<bool>,
}

impl Scanner {
    fn new(raw: &str) -> Self {
        let chars: Vec<char> = raw.chars().collect();
        let used = vec![false; chars.len()];
        Self { chars, used }
    }

    fn len(&self) -> usize {
        self.chars.len()
    }

    fn char_at(&self, index: usize) -> Option<char> {
        self.chars.get(index).copied()
    }

    fn available(&self, index: usize) -> bool {
        index < self.chars.len() && !self.used[index]
    }

    fn mark(&mut self, start: usize, end: usize) {
        let end = end.min(self.chars.len());
        for index in start..end {
            self.used[index] = true;
        }
    }

    fn token(&self, start: usize, end: usize) -> String {
        self.chars[start..end.min(self.chars.len())].iter().collect()
    }

    fn starts_with(&self, index: usize, word: &str) -> bool {
        let word: Vec<char> = word.chars().collect();
        if index + word.len() > self.chars.len() {
            return false;
        }
        self.chars[index..index + word.len()] == word[..]
    }

    fn skip_spaces(&self, mut index: usize) -> usize {
        while index < self.chars.len() && self.chars[index].is_whitespace() {
            index += 1;
        }
        index
    }

    /// 去掉空白与首尾分隔标点后的标题；只有标点时视为没有标题。
    fn remaining_title(&self) -> Option<String> {
        let mut text = String::new();
        for (index, ch) in self.chars.iter().enumerate() {
            if self.used[index] {
                text.push(' ');
            } else {
                text.push(*ch);
            }
        }

        let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let trimmed = collapsed.trim_matches(|ch: char| {
            ch.is_whitespace() || matches!(ch, ',' | '，' | '、' | ';' | '；' | ':' | '：' | '-' | '—' | '~' | '。' | '.')
        });

        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    }
}

// ---------------------------------------------------------------------------
// 日期
// ---------------------------------------------------------------------------

enum DateMatch {
    Full(u32, u32, u32),
    MonthDay(u32, u32),
}

const RELATIVE_DATES: [(&str, i64); 6] = [
    ("大后天", 3),
    ("后天", 2),
    ("明天", 1),
    ("明日", 1),
    ("今天", 0),
    ("今日", 0),
];

fn scan_date(
    scanner: &mut Scanner,
    base_date: NaiveDate,
    warnings: &mut Vec<String>,
) -> Option<String> {
    let mut index = 0;
    while index < scanner.len() {
        if !scanner.available(index) {
            index += 1;
            continue;
        }

        // 相对日期
        let mut relative: Option<(usize, i64)> = None;
        for (word, offset) in RELATIVE_DATES.iter() {
            if scanner.starts_with(index, word) {
                relative = Some((index + word.chars().count(), *offset));
                break;
            }
        }
        if let Some((end, offset)) = relative {
            let target = base_date.checked_add_days(Days::new(offset as u64));
            scanner.mark(index, end);
            return target.map(|date| date.format("%Y-%m-%d").to_string());
        }

        // 明确日期
        if let Some((end, matched)) = match_absolute_date(scanner, index) {
            let token = scanner.token(index, end);
            scanner.mark(index, end);

            let resolved = match matched {
                DateMatch::Full(year, month, day) => {
                    match NaiveDate::from_ymd_opt(year as i32, month, day) {
                        Some(date) => Some(date),
                        None => {
                            warnings.push(format!("日期「{token}」不存在，请修正后再填写执行日期"));
                            None
                        }
                    }
                }
                DateMatch::MonthDay(month, day) => {
                    match NaiveDate::from_ymd_opt(base_date.year(), month, day) {
                        Some(date) => {
                            if date < base_date {
                                warnings.push(format!(
                                    "「{token}」按 {} 年解释，早于今天，请确认",
                                    base_date.year()
                                ));
                            }
                            Some(date)
                        }
                        None => {
                            warnings.push(format!("日期「{token}」不存在，请修正后再填写执行日期"));
                            None
                        }
                    }
                }
            };

            return resolved.map(|date| date.format("%Y-%m-%d").to_string());
        }

        index += 1;
    }

    None
}

fn match_absolute_date(scanner: &Scanner, start: usize) -> Option<(usize, DateMatch)> {
    // 年-月-日 / 年/月/日 / 年月日
    if let Some((after_year, year, digits)) = digits_at(&scanner.chars, start, 4) {
        if digits == 4 {
            match scanner.char_at(after_year) {
                Some('年') => {
                    if let Some((end, month, day)) = month_day_at(scanner, after_year + 1) {
                        return Some((end, DateMatch::Full(year, month, day)));
                    }
                }
                Some(separator) if separator == '-' || separator == '/' => {
                    if let Some((after_month, month, _)) = digits_at(&scanner.chars, after_year + 1, 2)
                    {
                        if scanner.char_at(after_month) == Some(separator) {
                            if let Some((after_day, day, _)) =
                                digits_at(&scanner.chars, after_month + 1, 2)
                            {
                                return Some((after_day, DateMatch::Full(year, month, day)));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // 月日
    if let Some((end, month, day)) = month_day_at(scanner, start) {
        return Some((end, DateMatch::MonthDay(month, day)));
    }

    None
}

/// `M月D日` / `M月D号`，返回结束位置与月、日。
fn month_day_at(scanner: &Scanner, start: usize) -> Option<(usize, u32, u32)> {
    let (after_month, month, month_digits) = digits_at(&scanner.chars, start, 2)?;
    if month_digits == 0 || scanner.char_at(after_month) != Some('月') {
        return None;
    }
    let (after_day, day, day_digits) = digits_at(&scanner.chars, after_month + 1, 2)?;
    if day_digits == 0 {
        return None;
    }
    match scanner.char_at(after_day) {
        Some('日') | Some('号') => Some((after_day + 1, month, day)),
        _ => None,
    }
}

fn digits_at(chars: &[char], start: usize, max_len: usize) -> Option<(usize, u32, usize)> {
    let mut index = start;
    let mut value = 0u32;
    let mut count = 0usize;
    while index < chars.len() && count < max_len && chars[index].is_ascii_digit() {
        value = value * 10 + chars[index].to_digit(10)?;
        index += 1;
        count += 1;
    }
    Some((index, value, count))
}

// ---------------------------------------------------------------------------
// 时间
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Period {
    Plain,
    Noon,
    Afternoon,
    Evening,
}

const PERIOD_WORDS: [(&str, Period); 7] = [
    ("凌晨", Period::Plain),
    ("早上", Period::Plain),
    ("上午", Period::Plain),
    ("中午", Period::Noon),
    ("下午", Period::Afternoon),
    ("傍晚", Period::Evening),
    ("晚上", Period::Evening),
];

fn scan_time(scanner: &mut Scanner, warnings: &mut Vec<String>) -> Option<String> {
    let mut index = 0;
    let mut ambiguous_period: Option<String> = None;

    while index < scanner.len() {
        if !scanner.available(index) {
            index += 1;
            continue;
        }

        // 时段词 + 钟点，例如「下午2点」
        for (word, period) in PERIOD_WORDS.iter() {
            if !scanner.starts_with(index, word) {
                continue;
            }
            let period_end = index + word.chars().count();
            let clock_start = scanner.skip_spaces(period_end);

            if let Some((end, hour, minute, raw)) = match_clock(scanner, clock_start) {
                let token = format!("{word}{raw}");
                scanner.mark(index, end);
                return finalize_time(token, apply_period(*period, hour), minute, warnings);
            }

            // 只有时段词，无法确定具体钟点：不猜测，提示用户补充。
            scanner.mark(index, period_end);
            ambiguous_period = Some(word.to_string());
            index = period_end;
        }

        if let Some((end, hour, minute, raw)) = match_clock(scanner, index) {
            scanner.mark(index, end);
            return finalize_time(raw, hour, minute, warnings);
        }

        index += 1;
    }

    if let Some(word) = ambiguous_period {
        warnings.push(format!("「{word}」无法确定具体开始时间，请手动填写开始时间"));
    }

    None
}

fn apply_period(period: Period, hour: u32) -> u32 {
    match period {
        Period::Afternoon | Period::Evening if hour < 12 => hour + 12,
        _ => hour,
    }
}

fn finalize_time(
    token: String,
    hour: u32,
    minute: u32,
    warnings: &mut Vec<String>,
) -> Option<String> {
    if hour > 23 || minute > 59 {
        warnings.push(format!("时间「{token}」无效，请重新填写开始时间"));
        return None;
    }
    Some(format!("{hour:02}:{minute:02}"))
}

/// 匹配钟点，返回（结束位置、小时、分钟、原始文本）。
fn match_clock(scanner: &Scanner, start: usize) -> Option<(usize, u32, u32, String)> {
    let (after_hour, hour, hour_digits) = digits_at(&scanner.chars, start, 2)?;
    if hour_digits == 0 {
        return None;
    }

    match scanner.char_at(after_hour) {
        Some(':') | Some('：') => {
            let (after_minute, minute, minute_digits) =
                digits_at(&scanner.chars, after_hour + 1, 2)?;
            if minute_digits == 0 {
                return None;
            }
            let token = scanner.token(start, after_minute);
            Some((after_minute, hour, minute, token))
        }
        Some('点') | Some('时') | Some('時') => {
            let mut end = after_hour + 1;
            if scanner.char_at(end) == Some('半') {
                let token = scanner.token(start, end + 1);
                return Some((end + 1, hour, 30, token));
            }
            if let Some((after_minute, minute, minute_digits)) =
                digits_at(&scanner.chars, end, 2)
            {
                if minute_digits > 0 {
                    end = after_minute;
                    if matches!(scanner.char_at(end), Some('分')) {
                        end += 1;
                    }
                    let token = scanner.token(start, end);
                    return Some((end, hour, minute, token));
                }
            }
            let token = scanner.token(start, end);
            Some((end, hour, 0, token))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// 预计时长
// ---------------------------------------------------------------------------

fn scan_duration(scanner: &mut Scanner) -> Option<i64> {
    let mut index = 0;
    while index < scanner.len() {
        if !scanner.available(index) {
            index += 1;
            continue;
        }
        if let Some((end, minutes)) = match_duration(scanner, index) {
            scanner.mark(index, end);
            return Some(minutes);
        }
        index += 1;
    }
    None
}

fn match_duration(scanner: &Scanner, start: usize) -> Option<(usize, i64)> {
    // 半小时 / 半钟头
    for word in ["半小时", "半钟头"] {
        if scanner.starts_with(start, word) {
            return Some((start + word.chars().count(), 30));
        }
    }

    let (after_number, value) = match_number(scanner, start)?;
    let mut index = after_number;

    if scanner.starts_with(index, "个") {
        index += 1;
    }

    let mut half = false;
    if scanner.starts_with(index, "半") {
        half = true;
        index += 1;
    }

    for unit in ["小时", "钟头", "分钟", "分"] {
        if !scanner.starts_with(index, unit) {
            continue;
        }
        let end = index + unit.chars().count();
        let per_unit = if unit == "分钟" || unit == "分" { 1 } else { 60 };
        let mut minutes = value * per_unit;
        if half {
            if per_unit == 60 {
                minutes += 30;
            }
        } else if per_unit == 60 && scanner.char_at(end) == Some('半') {
            // 「两小时半」
            minutes += 30;
            return Some((end + 1, minutes));
        }
        return Some((end, minutes));
    }

    None
}

/// 阿拉伯数字（最多 3 位）或中文数字（一~九十九）。
fn match_number(scanner: &Scanner, start: usize) -> Option<(usize, i64)> {
    if let Some((end, value, digits)) = digits_at(&scanner.chars, start, 3) {
        if digits > 0 {
            return Some((end, value as i64));
        }
    }

    let mut index = start;
    let mut text = String::new();
    while index < scanner.len() && text.chars().count() < 4 {
        let ch = scanner.chars[index];
        if is_cn_number_char(ch) {
            text.push(ch);
            index += 1;
        } else {
            break;
        }
    }

    let value = parse_cn_number(&text)?;
    Some((index, value))
}

fn is_cn_number_char(ch: char) -> bool {
    matches!(ch, '一' | '二' | '两' | '三' | '四' | '五' | '六' | '七' | '八' | '九' | '十' | '零')
}

fn parse_cn_number(text: &str) -> Option<i64> {
    let mut total = 0i64;
    let mut current = 0i64;
    let mut seen = false;

    for ch in text.chars() {
        if ch == '十' {
            if current == 0 {
                current = 1;
            }
            total += current * 10;
            current = 0;
            seen = true;
            continue;
        }

        let digit = match ch {
            '零' => 0,
            '一' => 1,
            '二' | '两' => 2,
            '三' => 3,
            '四' => 4,
            '五' => 5,
            '六' => 6,
            '七' => 7,
            '八' => 8,
            '九' => 9,
            _ => return None,
        };
        current = digit;
        seen = true;
    }

    if !seen {
        return None;
    }
    Some(total + current)
}
