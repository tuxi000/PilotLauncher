// 发布版本不弹出控制台窗口
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // 联机：以管理员身份托管 EasyTier 的辅助模式，不打开界面
    if let Some(code) = pilot_launcher_lib::run_helper_from_args() {
        std::process::exit(code);
    }
    pilot_launcher_lib::run();
}
