pub mod db;
mod commands;
pub mod quick_input;
mod reminder_scheduler;
pub mod schedule_import;
mod tray;

use tauri::{Manager, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            tray::create_tray(app.handle())?;

            // T02：打开应用数据目录中的 SQLite，执行迁移并初始化默认分类。
            let database = tauri::async_runtime::block_on(db::init(app.handle()))
                .map_err(|error| format!("数据库初始化失败：{error}"))?;
            println!("[db] 数据库已就绪：{}", database.path().display());

            // T08：上次异常退出时仍为 running 的 Session 转入 needs_review，
            // 临时关闭开放 Focus 并标记 provisional，等待用户核对。
            match tauri::async_runtime::block_on(db::timer_service::recover_on_startup(
                database.pool(),
            )) {
                Ok(0) => {}
                Ok(count) => println!("[timer] 检测到 {count} 条异常中断记录，已转入待核对"),
                Err(error) => eprintln!("[timer] 异常中断检查失败：{error}"),
            }

            // T09：退出期间已过期但仍为 pending 的提醒标记为 missed，启动后不补弹旧通知；
            // 未来到期的提醒保持 pending，交给后台调度线程继续检查。
            let startup_now = db::validation::now_iso();
            let startup_reminders =
                db::reminders::mark_overdue_as_missed(database.pool(), &startup_now);
            match tauri::async_runtime::block_on(startup_reminders) {
                Ok(0) => {}
                Ok(count) => {
                    println!("[reminder] 检测到 {count} 条退出期间已过期的提醒，已标记为 missed")
                }
                Err(error) => eprintln!("[reminder] 过期提醒检查失败：{error}"),
            }

            app.manage(database);

            // 托盘驻留期间提醒调度持续运行；明确退出后进程结束，调度随之中止。
            reminder_scheduler::start(app.handle().clone());

            Ok(())
        })
        .on_window_event(|window, event| {
            // 关闭主窗口时隐藏到系统托盘，由托盘菜单决定是否真正退出
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_ping,
            commands::get_app_info,
            commands::send_test_notification,
            commands::task_create,
            commands::task_update,
            commands::task_get,
            commands::task_list,
            commands::task_set_status,
            commands::task_delete,
            commands::category_list,
            commands::learning_topic_list,
            commands::project_create,
            commands::project_update,
            commands::project_get,
            commands::project_list,
            commands::project_archive,
            commands::project_phase_create,
            commands::project_phase_update,
            commands::project_phase_delete,
            commands::project_phase_reorder,
            commands::project_phase_list,
            commands::learning_topic_create,
            commands::learning_topic_update,
            commands::learning_topic_archive,
            commands::learning_goal_create,
            commands::learning_goal_update,
            commands::learning_goal_archive,
            commands::learning_goal_list,
            commands::learning_milestone_create,
            commands::learning_milestone_update,
            commands::learning_milestone_delete,
            commands::learning_milestone_list,
            commands::recurrence_create,
            commands::recurrence_update,
            commands::recurrence_list,
            commands::recurrence_set_active,
            commands::dashboard_get_summary,
            commands::quick_parse_input,
            commands::schedule_import_preview,
            commands::schedule_import_commit,
            commands::timer_start,
            commands::timer_pause,
            commands::timer_resume,
            commands::timer_stop,
            commands::timer_get_state,
            commands::timer_resolve_recovery,
            commands::timer_history,
            commands::timer_focus_totals,
            commands::reminder_create,
            commands::reminder_list_for_task,
            commands::reminder_reschedule,
            commands::reminder_cancel,
            commands::stats_get_summary,
            commands::stats_list_records
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
