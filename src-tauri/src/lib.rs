//! PilotLauncher 后端入口。

// 部分工具函数 / 字段只在特定流程中使用，避免 dead_code 警告刷屏
#![allow(dead_code)]

mod auth;
mod cleanup;
mod commands;
mod community;
mod custom_download;
mod download;
mod instance;
mod java;
mod launch;
mod minecraft;
mod mcmod_search;
mod modloader;
mod multiplayer;
mod paths;
mod settings;
mod state;
mod system;
mod tasks;
mod update_check;
mod util;

use std::sync::Arc;

use tauri::{Emitter, Manager};

/// 提权托管模式：启动器以管理员身份再启动自己，用来运行并看管 EasyTier（见 multiplayer/elevate.rs）。
/// 命令行是 `--pilot-easytier-host <启动参数文件>` 时返回 Some(退出码)，否则返回 None 照常启动界面。
pub fn run_helper_from_args() -> Option<i32> {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if args.is_empty() {
        return None;
    }
    log_startup_args(&args);
    let helper = multiplayer::elevate::HELPER_ARG;
    let clean = |a: &std::ffi::OsString| a.to_string_lossy().trim().trim_matches('"').to_string();
    for (i, a) in args.iter().enumerate() {
        let s = clean(a);
        // `--pilot-easytier-host <文件>`：参数在任何位置都认
        if s.eq_ignore_ascii_case(helper) {
            return Some(match args.get(i + 1) {
                Some(spec) => multiplayer::elevate::run_helper(std::path::Path::new(&clean(spec))),
                None => 2,
            });
        }
        // `--pilot-easytier-host=<文件>`
        if let Some(rest) = s.strip_prefix(&format!("{helper}=")) {
            return Some(multiplayer::elevate::run_helper(std::path::Path::new(rest.trim_matches('"'))));
        }
    }
    // 兜底：任何 `--pilot-` 开头的内部参数都绝不打开启动器界面，避免开房时多出一个启动器窗口
    if args.iter().any(|a| clean(a).starts_with("--pilot-")) {
        return Some(2);
    }
    None
}

/// 记录带参数启动时收到的命令行（正常双击启动没有参数，不会写），方便排查“开房后多出一个启动器窗口”。
/// 写在 exe 同目录的 pilot-launcher-args.log，写不了就写到系统临时目录；超过 64 KB 自动清空。
fn log_startup_args(args: &[std::ffi::OsString]) {
    use std::io::Write;
    let path = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join("pilot-launcher-args.log")))
        .unwrap_or_else(|| std::env::temp_dir().join("pilot-launcher-args.log"));
    if std::fs::metadata(&path).map(|m| m.len() > 64 * 1024).unwrap_or(false) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{} {:?}", util::now_ms(), args);
    }
}

pub fn run() {
    let app = tauri::Builder::default()
        // 文件选择（导入本地整合包 / 地图）
        .plugin(tauri_plugin_dialog::init())
        // 用系统默认浏览器打开微软登录页面（设备码流程）
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let core = Arc::new(state::Core::init(app.handle().clone()).map_err(|e| format!("{e:#}"))?);
            let settings = core.settings();
            app.manage(core.clone());
            // 上次关闭启动器时没有退出房间：接管仍在运行的 EasyTier
            multiplayer::restore(&core);
            if let Some(win) = app.get_webview_window("main") {
                if let Err(e) = commands::apply_window_effect(&win, &settings.window_effect, &settings.theme) {
                    eprintln!("{e:#}");
                }
            }
            // 启动后延迟几秒检查一次更新，不阻塞启动；只在有新版本时通知前端，失败/限流安静跳过
            if settings.check_updates {
                let core2 = core.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
                    match update_check::check(&core2).await {
                        Ok(info) if info.has_update => {
                            let _ = core2.app.emit("update-available", info);
                        }
                        Ok(_) => {}
                        Err(e) => eprintln!("检查更新失败（已静默跳过）：{e:#}"),
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::get_system_info,
            commands::get_memory_status,
            commands::get_version_manifest,
            commands::list_instances,
            commands::create_instance,
            commands::rename_instance,
            commands::delete_instance,
            commands::update_instance,
            commands::repair_instance,
            commands::select_instance,
            commands::list_saves,
            commands::open_instance_dir,
            commands::list_tasks,
            commands::cancel_task,
            commands::clear_finished_tasks,
            commands::list_accounts,
            commands::add_offline_account,
            commands::check_auth_server,
            commands::add_yggdrasil_account,
            commands::remove_account,
            commands::select_account,
            commands::get_account_skin,
            commands::start_msa_login,
            commands::scan_cleanup,
            commands::run_cleanup,
            commands::list_java,
            commands::inspect_java,
            commands::launch_game,
            commands::kill_game,
            commands::get_game_log,
            commands::running_games,
            commands::open_path,
            commands::open_url,
            commands::read_image_data_url,
            commands::list_loader_versions,
            commands::install_loader,
            commands::community_search,
            commands::community_categories,
            commands::community_project,
            commands::community_versions,
            commands::community_plan,
            commands::community_install,
            commands::community_install_modpack,
            commands::inspect_archive,
            commands::import_modpack,
            commands::import_world,
            commands::get_missing_files,
            commands::dismiss_missing_files,
            commands::list_instance_resources,
            commands::set_resource_enabled,
            commands::delete_instance_resource,
            commands::reveal_instance_resource,
            commands::mp_status,
            commands::mp_install,
            commands::mp_create_room,
            commands::mp_join_room,
            commands::mp_leave_room,
            commands::mp_test_servers,
            commands::check_for_update,
            commands::download_custom_file,
            commands::lookup_mod_chinese_name,
        ])
        .build(tauri::generate_context!())
        .expect("PilotLauncher 启动失败");

    app.run(|handle, event| {
        // 启动器退出时按“关闭启动器时自动退出房间”设置结束 EasyTier（关闭时保留房间则下次启动接管）
        if let tauri::RunEvent::Exit = event {
            if let Some(core) = handle.try_state::<Arc<state::Core>>() {
                core.multiplayer.shutdown_blocking(&core);
            }
        }
    });
}
