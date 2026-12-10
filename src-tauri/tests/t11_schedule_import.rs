// 粘贴时间表验收：全部使用独立临时文件数据库，不触碰用户数据目录。
// 覆盖：验收原文精确解析、备注归并、章节标题丢弃、非法行行号提示、
// 预览零写入、同一天重复标记、事务保存与失败回滚、修改预览后按修改值保存。

use chrono::Local;
use personal_life_hub_lib::db::models::TaskListFilter;
use personal_life_hub_lib::db::{tasks, Db};
use personal_life_hub_lib::schedule_import::{self, ScheduleImportItem};

const SAMPLE: &str = r#"第一阶段：游戏前的两小时
1. 13:00—14:00｜昨天六级题对答案
   - 把昨天做完的题全部对完。
   - 分析错题，尤其是阅读中的定位错误和词汇障碍。
   - 不需要重新做整套题。
2. 14:00—14:10｜休息
3. 14:10—15:00｜复习昨天整理的单词
   - 先遮住中文释义回忆单词。
   - 不熟悉的单词单独标记。
   - 对重点词汇回顾词性和常见搭配。
15:00—17:30 游戏时间

放松一下

今天的游戏时间已经安排好了，好好玩！17:30 左右回来就行。
第二阶段：游戏后的学习
1. 17:30—18:10｜六级小测
   19:00 前完成
   40 分钟完成小测和答案核对。
   
   今天这项任务有明确截止时间，回来先做它，不要先去看其他资料。
2. 18:10—18:25｜休息
3. 18:25—19:25｜英语语法学习
   
   今天安排一个小时。
   
   建议采用我们之前喜欢的学习方式：
   - 先尝试解释语法现象。
   - 通过例句理解结构。
   - 自己造句或分析句子。
   - 最后做少量专项练习。
   不要单纯看一小时语法视频。
4. 19:25—20:00｜晚饭及休息
5. 20:00—20:50｜C 语言复习
   
   重点回顾数组、指针、函数、内存等基础内容。
   
   以自己写代码验证为主，检查哪些知识已经熟悉，哪些还需要补。
6. 20:50—21:00｜休息
7. 21:00—22:00｜C++ 学习
   
   今天重点放在 C 与 C++ 的差异上。
   
   可以复习：
   - 引用与指针。
   - cin、cout。
   - string。
   - 基础函数与参数传递。
   不必一次学完，重点理解语言特有的内容。
8. 22:00—22:15｜今日复盘
   
   整理六级小测情况、语法收获，以及 C/C++ 中还不熟悉的知识点。
"#;

const DATE: &str = "2026-12-10";

fn database_file(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().join("data").join("personal_life_hub.db")
}

async fn open(dir: &tempfile::TempDir) -> Db {
    Db::connect(database_file(dir)).await.unwrap()
}

async fn count_tasks(pool: &sqlx::SqlitePool) -> i64 {
    sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tasks")
        .fetch_one(pool)
        .await
        .unwrap()
}

fn commit_items(items: &[personal_life_hub_lib::schedule_import::ScheduleItem]) -> Vec<ScheduleImportItem> {
    items
        .iter()
        .map(|item| ScheduleImportItem {
            start_time: item.start_time.clone(),
            end_time: item.end_time.clone(),
            title: item.title.clone(),
            note: if item.note.is_empty() {
                None
            } else {
                Some(item.note.clone())
            },
        })
        .collect()
}

#[test]
fn sample_text_parses_into_expected_blocks() {
    let parsed = schedule_import::parse_text(SAMPLE);

    assert!(
        parsed.errors.is_empty(),
        "验收原文不应有解析错误：{:?}",
        parsed.errors
    );
    assert_eq!(parsed.items.len(), 12, "应恰好识别 12 个时间块");

    let total: i64 = parsed.items.iter().map(|item| item.duration_minutes).sum();
    assert_eq!(total, 555, "12 个时间块合计应为 555 分钟");

    let game = parsed
        .items
        .iter()
        .find(|item| item.title == "游戏时间")
        .expect("应识别「游戏时间」");
    assert_eq!(game.start_time, "15:00");
    assert_eq!(game.end_time, "17:30");
    assert_eq!(game.duration_minutes, 150);
    assert!(game.note.contains("放松一下"), "备注：{:?}", game.note);
    assert!(
        game.note.contains("17:30 左右回来就行"),
        "正文中单独出现的时间应保留在备注：{:?}",
        game.note
    );

    let quiz = parsed
        .items
        .iter()
        .find(|item| item.title == "六级小测")
        .expect("应识别「六级小测」");
    assert_eq!(quiz.duration_minutes, 40);
    assert!(
        quiz.note.contains("19:00 前完成"),
        "截止说明应原样保留：{:?}",
        quiz.note
    );
    assert!(
        quiz.note.contains("40 分钟完成小测和答案核对"),
        "备注：{:?}",
        quiz.note
    );

    let rests: Vec<&str> = parsed
        .items
        .iter()
        .filter(|item| item.title == "休息")
        .map(|item| item.start_time.as_str())
        .collect();
    assert_eq!(rests, vec!["14:00", "18:10", "20:50"], "三个休息应分别保留");

    let cpp = parsed
        .items
        .iter()
        .find(|item| item.title == "C++ 学习")
        .expect("应识别「C++ 学习」");
    assert!(
        cpp.note.contains("引用与指针") && cpp.note.contains("cin、cout"),
        "多行备注应完整：{:?}",
        cpp.note
    );
    assert!(cpp.note.contains('\n'), "备注应保留换行：{:?}", cpp.note);

    assert!(
        !parsed
            .items
            .iter()
            .any(|item| item.title.contains("第二阶段")),
        "章节标题不应入库"
    );
}

#[test]
fn invalid_blocks_report_original_line_numbers() {
    let text = "第一阶段：检查\n\
                1. 25:00—26:00｜非法开始\n\
                2. 13:00—13:00｜结束不晚于开始\n\
                3. 14:00—15:00\n\
                正文不应归入任何任务";

    let parsed = schedule_import::parse_text(text);

    assert!(parsed.items.is_empty(), "非法行不应生成草稿");
    assert_eq!(parsed.errors.len(), 3);
    assert_eq!(
        parsed.errors.iter().map(|issue| issue.line_number).collect::<Vec<_>>(),
        vec![2, 3, 4]
    );
    assert!(parsed.errors[0].message.contains("非法"));
    assert!(parsed.errors[1].message.contains("不晚于"));
    assert!(parsed.errors[2].message.contains("缺少任务标题"));
    assert!(parsed.errors[0].raw_line.contains("25:00"));
}

#[test]
fn markdown_prefix_bold_and_alternative_separators_are_ignored() {
    let text = "**9:00—10:00｜晨读**\n   - 读英语\n\n- 10:10 - 10:20 | 休息";
    let parsed = schedule_import::parse_text(text);

    assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
    assert_eq!(parsed.items.len(), 2);

    assert_eq!(parsed.items[0].title, "晨读");
    assert_eq!(parsed.items[0].duration_minutes, 60);
    assert_eq!(parsed.items[0].note, "- 读英语", "项目符号应保留在备注中");

    assert_eq!(parsed.items[1].title, "休息");
    assert_eq!(parsed.items[1].duration_minutes, 10);
}

#[tokio::test]
async fn preview_writes_nothing_and_marks_duplicates() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let preview = schedule_import::preview(database.pool(), SAMPLE, DATE)
        .await
        .unwrap();
    assert_eq!(preview.items.len(), 12);
    assert_eq!(preview.total_minutes, 555);
    assert!(preview.items.iter().all(|item| !item.duplicate));
    assert_eq!(count_tasks(database.pool()).await, 0, "预览不能写库");

    let created = schedule_import::commit(
        database.pool(),
        DATE,
        commit_items(&preview.items),
    )
    .await
    .unwrap();
    assert_eq!(created.len(), 12);
    assert_eq!(count_tasks(database.pool()).await, 12);

    let stored = tasks::list(
        database.pool(),
        TaskListFilter {
            include_completed: Some(true),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(
        stored
            .iter()
            .filter_map(|task| task.estimated_duration_minutes)
            .sum::<i64>(),
        555
    );

    let game = stored
        .iter()
        .find(|task| task.title == "游戏时间")
        .expect("已保存游戏时间");
    let local = chrono::DateTime::parse_from_rfc3339(
        game.scheduled_start_at.as_deref().unwrap(),
    )
    .unwrap()
    .with_timezone(&Local);
    assert_eq!(local.format("%Y-%m-%d %H:%M").to_string(), "2026-12-10 15:00");
    assert_eq!(game.estimated_duration_minutes, Some(150));
    assert!(
        game.description
            .as_deref()
            .unwrap_or_default()
            .contains("17:30 左右回来就行")
    );

    let again = schedule_import::preview(database.pool(), SAMPLE, DATE)
        .await
        .unwrap();
    assert_eq!(again.items.len(), 12);
    assert!(
        again.items.iter().all(|item| item.duplicate),
        "再次粘贴应全部标记为已存在"
    );

    let error = schedule_import::commit(database.pool(), DATE, Vec::new())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("至少选择一项"));
    assert_eq!(count_tasks(database.pool()).await, 12, "空选择不能新增任务");
}

#[tokio::test]
async fn commit_uses_modified_values_and_rolls_back_on_invalid_item() {
    let dir = tempfile::tempdir().unwrap();
    let database = open(&dir).await;

    let preview = schedule_import::preview(database.pool(), SAMPLE, DATE)
        .await
        .unwrap();

    // 只导入前两项，验证按勾选集合保存。
    let mut selected = commit_items(&preview.items[..2]);
    selected[0].title = "昨天六级题对答案（已修改）".to_string();
    selected[0].start_time = "13:05".to_string();
    selected[0].end_time = "14:05".to_string();
    selected[0].note = Some("修改后的备注".to_string());

    let created = schedule_import::commit(database.pool(), DATE, selected)
        .await
        .unwrap();
    assert_eq!(created.len(), 2);
    assert_eq!(count_tasks(database.pool()).await, 2);

    let stored = tasks::list(
        database.pool(),
        TaskListFilter {
            include_completed: Some(true),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let modified = stored
        .iter()
        .find(|task| task.title == "昨天六级题对答案（已修改）")
        .expect("应按修改后的标题保存");
    assert_eq!(modified.estimated_duration_minutes, Some(60));
    assert_eq!(modified.description.as_deref(), Some("修改后的备注"));

    // 部分导入后，再次预览只把已导入且未改动的项标记为已存在。
    let again = schedule_import::preview(database.pool(), SAMPLE, DATE)
        .await
        .unwrap();
    assert!(!again.items[0].duplicate, "修改过标题与时段的第一项不再匹配");
    assert!(again.items[1].duplicate);
    assert!(!again.items[2].duplicate);

    // 一项非法时整批回滚，不留下半份数据。
    let mut invalid = commit_items(&preview.items[2..4]);
    invalid[1].end_time = invalid[1].start_time.clone();
    let error = schedule_import::commit(database.pool(), DATE, invalid)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("结束时间必须晚于开始时间"));
    assert_eq!(count_tasks(database.pool()).await, 2, "失败后不能留下半份导入");

    let empty_title = vec![ScheduleImportItem {
        start_time: "15:00".to_string(),
        end_time: "16:00".to_string(),
        title: "   ".to_string(),
        note: None,
    }];
    let error = schedule_import::commit(database.pool(), DATE, empty_title)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("任务标题不能为空"));
    assert_eq!(count_tasks(database.pool()).await, 2);
}
