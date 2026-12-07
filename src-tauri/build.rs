fn main() {
    // 发布构建可通过环境变量内置 CurseForge API Key（GitHub Actions 从仓库 Secrets 注入）
    println!("cargo:rerun-if-env-changed=PILOT_CURSEFORGE_API_KEY");
    // 同样方式内置微软登录 Client ID（可选；本地未配置时退回 config.local.json）
    println!("cargo:rerun-if-env-changed=PILOT_MSA_CLIENT_ID");
    tauri_build::build()
}
