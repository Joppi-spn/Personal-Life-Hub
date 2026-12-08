// T09 提醒后台调度（架构 5.11 / 8.x / UI/UX 第 14 章）。
//
// 应用驻留托盘期间调度线程继续运行；用户明确退出后进程结束，调度随之中止。
// 每次扫描先由数据层重新核对提醒状态与最新触发时间：改期后旧时间不再命中，
// 取消后不再发送，同一次提醒在正常运行中只触发一次。
// 通知调用失败时不消耗这次提醒：记录回退为 pending，冷却一段时间后重试，
// 同时把可理解的原因发给前端提示。

use std::collections::HashMap;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_notification::NotificationExt;

use crate::db::models::DueReminder;
use crate::db::validation::now_iso;
use crate::db::{reminders, AppError, Db};

/// 到期检查间隔：兼顾提醒及时性与后台开销。
const SCAN_INTERVAL: Duration = Duration::from_secs(10);
/// 通知调用失败后的重试冷却，避免每次扫描都重复失败。
const RETRY_COOLDOWN: Duration = Duration::from_secs(60);
/// 单次扫描最多处理的提醒数量，避免大量积压阻塞后台线程。
const SCAN_BATCH: i64 = 20;

/// 启动后台调度线程。线程随进程退出而结束，不需要额外的取消信号。
pub fn start<R: Runtime>(app: AppHandle<R>) {
    std::thread::spawn(move || {
        let mut retry_after: HashMap<String, Instant> = HashMap::new();

        loop {
            std::thread::sleep(SCAN_INTERVAL);

            if let Err(error) = tauri::async_runtime::block_on(scan_once(&app, &mut retry_after)) {
                eprintln!("[reminder] 提醒扫描失败：{error}");
            }
        }
    });
}

async fn scan_once<R: Runtime>(
    app: &AppHandle<R>,
    retry_after: &mut HashMap<String, Instant>,
) -> Result<(), AppError> {
    let Some(database) = app.try_state::<Db>() else {
        return Ok(());
    };
    let pool = database.pool().clone();
    let now = now_iso();

    let report = reminders::dispatch_due_at(
        &pool,
        &now,
        SCAN_BATCH,
        |item| {
            retry_after
                .get(&item.id)
                .map_or(true, |until| Instant::now() >= *until)
        },
        |item| send_notification(app, item),
    )
    .await?;

    for fired in report.fired {
        retry_after.remove(&fired.id);
        println!(
            "[reminder] 已触发提醒：{}（{}）",
            fired.task_title, fired.remind_at
        );
        let _ = app.emit("reminder-fired", fired);
    }

    for failed in report.failed {
        retry_after.insert(failed.id.clone(), Instant::now() + RETRY_COOLDOWN);
        eprintln!(
            "[reminder] 通知发送失败：{}（{}）：{}",
            failed.task_title, failed.remind_at, failed.message
        );
        let _ = app.emit("reminder-notify-failed", failed);
    }

    Ok(())
}

fn send_notification<R: Runtime>(app: &AppHandle<R>, item: &DueReminder) -> Result<(), String> {
    app.notification()
        .builder()
        .title("任务提醒")
        .body(format!("{}：该处理这件事了", item.task_title))
        .show()
        .map_err(|error| {
            format!("提醒已到期，但系统通知发送失败：{error}。请检查 Windows 通知与勿扰设置。")
        })
}
