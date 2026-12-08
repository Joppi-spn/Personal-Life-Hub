// T06 本地快速输入解析验证：全部使用固定基准日期，不读取系统时间、不写数据库。
// 覆盖：相对日期跨月/跨年、明确年月日与仅月日、无空格中文输入、模糊时段、
// 缺失标题、非法日期与非法时间、常见时长的多种写法。

use chrono::NaiveDate;
use personal_life_hub_lib::quick_input::{parse, parse_with_base_date, QuickParseResult};

fn base(date: &str) -> NaiveDate {
    NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap()
}

fn parse_at(base_date: &str, raw: &str) -> QuickParseResult {
    parse(raw, base(base_date))
}

fn assert_missing(result: &QuickParseResult, field: &str) {
    assert!(
        result.missing_fields.iter().any(|item| item == field),
        "缺少字段提示中没有「{field}」：{:?}",
        result.missing_fields
    );
}

fn assert_warning_contains(result: &QuickParseResult, keyword: &str) {
    assert!(
        result.warnings.iter().any(|item| item.contains(keyword)),
        "提示中没有包含「{keyword}」的内容：{:?}",
        result.warnings
    );
}

#[test]
fn relative_dates_use_base_date() {
    let result = parse_at("2026-12-07", "今天 复习 Java");
    assert_eq!(result.date.as_deref(), Some("2026-12-07"));
    assert_eq!(result.title.as_deref(), Some("复习 Java"));

    let result = parse_at("2026-12-07", "明天 14:00 复习 Java 两小时");
    assert_eq!(result.date.as_deref(), Some("2026-12-08"));
    assert_eq!(result.start_time.as_deref(), Some("14:00"));
    assert_eq!(result.duration_minutes, Some(120));
    assert_eq!(result.title.as_deref(), Some("复习 Java"));

    let result = parse_at("2026-12-07", "后天 整理网络实验笔记");
    assert_eq!(result.date.as_deref(), Some("2026-12-09"));
    assert_eq!(result.title.as_deref(), Some("整理网络实验笔记"));

    let result = parse_at("2026-12-30", "大后天 复习");
    assert_eq!(result.date.as_deref(), Some("2027-01-02"));
}

#[test]
fn relative_dates_cross_month_and_year() {
    // 跨月：1 月 31 日的明天与后天都在 2 月。
    assert_eq!(
        parse_at("2026-01-31", "明天 复习").date.as_deref(),
        Some("2026-02-01")
    );
    assert_eq!(
        parse_at("2026-01-31", "后天 复习").date.as_deref(),
        Some("2026-02-02")
    );
    // 闰年边界。
    assert_eq!(
        parse_at("2028-02-28", "明天 复习").date.as_deref(),
        Some("2028-02-29")
    );
    // 跨年：12 月 31 日的明天是次年 1 月 1 日。
    assert_eq!(
        parse_at("2026-12-31", "明天 复习").date.as_deref(),
        Some("2027-01-01")
    );
    assert_eq!(
        parse_at("2026-12-31", "后天 复习").date.as_deref(),
        Some("2027-01-02")
    );
}

#[test]
fn absolute_dates_are_supported() {
    for raw in [
        "2026年12月25日 复习 Java",
        "2026-12-25 复习 Java",
        "2026/12/25 复习 Java",
    ] {
        let result = parse_at("2026-12-07", raw);
        assert_eq!(result.date.as_deref(), Some("2026-12-25"), "输入：{raw}");
        assert_eq!(result.title.as_deref(), Some("复习 Java"), "输入：{raw}");
    }

    // 仅月日：按基准日期所在年份解释。
    let result = parse_at("2026-12-07", "12月25号 复习");
    assert_eq!(result.date.as_deref(), Some("2026-12-25"));
    assert_eq!(result.title.as_deref(), Some("复习"));

    // 仅月日且早于今天：保留解析结果，但提示用户确认，不擅自跨年。
    let result = parse_at("2026-12-07", "3月5日 复习");
    assert_eq!(result.date.as_deref(), Some("2026-03-05"));
    assert_warning_contains(&result, "早于今天");
}

#[test]
fn invalid_dates_are_reported_not_rolled() {
    let result = parse_at("2026-12-07", "2026-02-30 复习");
    assert_eq!(result.date, None);
    assert_warning_contains(&result, "不存在");
    assert_eq!(result.title.as_deref(), Some("复习"));

    let result = parse_at("2026-12-07", "2月30日 复习");
    assert_eq!(result.date, None);
    assert_warning_contains(&result, "不存在");

    // 13 月这类明显非法写法同样不会被滚动到另一天。
    let result = parse_at("2026-12-07", "2026年13月1日 复习");
    assert_eq!(result.date, None);
    assert_warning_contains(&result, "不存在");
}

#[test]
fn explicit_times_are_parsed() {
    let result = parse_at("2026-12-07", "明天 9:05 复习");
    assert_eq!(result.start_time.as_deref(), Some("09:05"));

    let result = parse_at("2026-12-07", "明天 下午2点 复习");
    assert_eq!(result.start_time.as_deref(), Some("14:00"));

    let result = parse_at("2026-12-07", "明天 晚上8点 复习");
    assert_eq!(result.start_time.as_deref(), Some("20:00"));

    let result = parse_at("2026-12-07", "明天 14点30分 复习");
    assert_eq!(result.start_time.as_deref(), Some("14:30"));

    let result = parse_at("2026-12-07", "明天 9点半 复习");
    assert_eq!(result.start_time.as_deref(), Some("09:30"));
    assert_eq!(result.title.as_deref(), Some("复习"));
}

#[test]
fn invalid_times_are_reported() {
    let result = parse_at("2026-12-07", "明天 25:00 复习");
    assert_eq!(result.start_time, None);
    assert_warning_contains(&result, "无效");
    assert_missing(&result, "开始时间");
}

#[test]
fn vague_period_keeps_other_fields_and_asks_for_time() {
    let result = parse_at("2026-12-07", "明天下午复习 Java 两小时");
    assert_eq!(result.date.as_deref(), Some("2026-12-08"));
    assert_eq!(result.start_time, None);
    assert_eq!(result.duration_minutes, Some(120));
    assert_eq!(result.title.as_deref(), Some("复习 Java"));
    assert_missing(&result, "开始时间");
    assert_warning_contains(&result, "下午");
    assert_eq!(result.raw_text, "明天下午复习 Java 两小时");
}

#[test]
fn no_space_chinese_input_is_supported() {
    let result = parse_at("2026-12-07", "明天14:00复习Java两小时");
    assert_eq!(result.date.as_deref(), Some("2026-12-08"));
    assert_eq!(result.start_time.as_deref(), Some("14:00"));
    assert_eq!(result.duration_minutes, Some(120));
    assert_eq!(result.title.as_deref(), Some("复习Java"));
    assert!(result.warnings.is_empty(), "不应有提示：{:?}", result.warnings);
}

#[test]
fn durations_support_common_forms() {
    for (raw, minutes) in [
        ("复习 两小时", 120),
        ("复习 2小时", 120),
        ("复习 2个小时", 120),
        ("复习 90分钟", 90),
        ("复习 30分", 30),
        ("复习 半小时", 30),
        ("复习 一个半小时", 90),
        ("复习 两小时半", 150),
    ] {
        let result = parse_at("2026-12-07", raw);
        assert_eq!(result.duration_minutes, Some(minutes), "输入：{raw}");
        assert_eq!(result.title.as_deref(), Some("复习"), "输入：{raw}");
    }
}

#[test]
fn title_only_input_stays_inbox() {
    let result = parse_at("2026-12-07", "整理网络实验笔记");
    assert_eq!(result.title.as_deref(), Some("整理网络实验笔记"));
    assert_eq!(result.date, None);
    assert_eq!(result.start_time, None);
    assert_eq!(result.duration_minutes, None);
    assert!(result.missing_fields.is_empty(), "{:?}", result.missing_fields);
    assert!(result.warnings.is_empty(), "{:?}", result.warnings);
}

#[test]
fn schedule_fields_are_prompted_when_incomplete() {
    // 只有日期：需要补充开始时间与预计时长。
    let result = parse_at("2026-12-07", "明天 复习");
    assert_eq!(result.date.as_deref(), Some("2026-12-08"));
    assert_missing(&result, "开始时间");
    assert_missing(&result, "预计时长");

    // 只有时长：需要补充执行日期与开始时间。
    let result = parse_at("2026-12-07", "复习 Java 两小时");
    assert_eq!(result.duration_minutes, Some(120));
    assert_missing(&result, "执行日期");
    assert_missing(&result, "开始时间");
}

#[test]
fn missing_title_is_reported() {
    let result = parse_at("2026-12-07", "明天 14:00 两小时");
    assert_eq!(result.title, None);
    assert_missing(&result, "任务标题");
    assert_eq!(result.date.as_deref(), Some("2026-12-08"));
    assert_eq!(result.start_time.as_deref(), Some("14:00"));
    assert_eq!(result.duration_minutes, Some(120));
}

#[test]
fn chinese_number_times_are_supported() {
    // 中文数字小时：识别出的时间词不能残留在标题里。
    let result = parse_at("2026-12-07", "我十点要复习英语单词");
    assert_eq!(result.start_time.as_deref(), Some("10:00"));
    assert_eq!(result.title.as_deref(), Some("我要复习英语单词"));
    assert_missing(&result, "执行日期");

    // 时段 + 中文数字 + 「半」。
    let result = parse_at("2026-12-07", "明天下午三点半复习英语单词");
    assert_eq!(result.date.as_deref(), Some("2026-12-08"));
    assert_eq!(result.start_time.as_deref(), Some("15:30"));
    assert_eq!(result.title.as_deref(), Some("复习英语单词"));

    // 时段 + 中文数字 + 中文时长。
    let result = parse_at("2026-12-07", "后天晚上八点跑步半小时");
    assert_eq!(result.date.as_deref(), Some("2026-12-09"));
    assert_eq!(result.start_time.as_deref(), Some("20:00"));
    assert_eq!(result.duration_minutes, Some(30));
    assert_eq!(result.title.as_deref(), Some("跑步"));

    // 只有时段词：不臆造钟点，提示补充。
    let result = parse_at("2026-12-07", "下午整理笔记");
    assert_eq!(result.start_time, None);
    assert_eq!(result.title.as_deref(), Some("整理笔记"));
    assert_missing(&result, "开始时间");
    assert_warning_contains(&result, "下午");

    // 中午十二点按 12:00 解释。
    let result = parse_at("2026-12-07", "每天中午十二点吃饭");
    assert_eq!(result.start_time.as_deref(), Some("12:00"));
    let title = result.title.unwrap_or_default();
    assert!(!title.contains("十二点"), "标题仍残留时间词：{title}");
    assert!(title.contains("吃饭"), "标题不应被清空：{title}");
}

#[test]
fn chinese_number_clock_forms_are_supported() {
    for (raw, time) in [
        ("九点半 复习", "09:30"),
        ("八点一刻 复习", "08:15"),
        ("十二点三刻 复习", "12:45"),
        ("十点钟 复习", "10:00"),
        ("凌晨一点 复习", "01:00"),
        ("早上七点 复习", "07:00"),
        ("傍晚六点 复习", "18:00"),
        ("夜里十一点 复习", "23:00"),
        ("下午三点 复习", "15:00"),
        ("中午一点 复习", "13:00"),
    ] {
        let result = parse_at("2026-12-07", raw);
        assert_eq!(result.start_time.as_deref(), Some(time), "输入：{raw}");
        assert_eq!(result.title.as_deref(), Some("复习"), "输入：{raw}");
    }

    // 中文数字时长。
    let result = parse_at("2026-12-07", "复习 三刻钟");
    assert_eq!(result.duration_minutes, Some(45));
    assert_eq!(result.title.as_deref(), Some("复习"));
}

#[test]
fn arabic_and_chinese_numbers_are_equivalent() {
    let arabic = parse_at("2026-12-07", "12点复习");
    let chinese = parse_at("2026-12-07", "十二点复习");
    assert_eq!(arabic.start_time.as_deref(), Some("12:00"));
    assert_eq!(chinese.start_time.as_deref(), Some("12:00"));
    assert_eq!(arabic.title.as_deref(), Some("复习"));
    assert_eq!(chinese.title.as_deref(), Some("复习"));

    // 既有阿拉伯数字行为不回归。
    let result = parse_at("2026-12-07", "明天 下午2点 复习");
    assert_eq!(result.start_time.as_deref(), Some("14:00"));
    let result = parse_at("2026-12-07", "明天 9点半 复习");
    assert_eq!(result.start_time.as_deref(), Some("09:30"));
    // 「十分钟」是时长，不能被当成十点钟。
    let result = parse_at("2026-12-07", "复习 十分钟");
    assert_eq!(result.start_time, None);
    assert_eq!(result.duration_minutes, Some(10));
}

#[test]
fn invalid_base_date_is_rejected() {
    let error = parse_with_base_date("明天 复习", "2026-13-01").unwrap_err();
    assert_eq!(error.code(), "VALIDATION_ERROR");

    let ok = parse_with_base_date("明天 复习", "2026-12-07").unwrap();
    assert_eq!(ok.date.as_deref(), Some("2026-12-08"));
}
