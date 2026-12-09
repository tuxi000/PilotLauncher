//! 暴露给前端的 Tauri 命令。前端通过 `invoke('命令名', { 参数（camelCase） })` 调用。

use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, bail};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Serialize;
use tauri::{Emitter, State};

use crate::auth::offline::{offline_uuid, validate_offline_name};
use crate::auth::skin::{self, SkinView};
use crate::auth::{msa, secure};
use crate::auth::store::{Account, AccountKind, AccountView};
use crate::auth::yggdrasil::{self, GameProfile, ServerInfo};
use crate::cleanup::{self, CleanCtx, CleanupResult, CleanupScan};
use crate::community::local::LocalResource;
use crate::community::modpack::{ArchiveInfo, MissingFile};
use crate::community::{
    self, Category, InstallItem, PlanItem, Platform, ProjectDetail, ResourceKind, ResourceVersion, SearchPage,
    SearchQuery,
};
use crate::custom_download::{self, CustomDownloadTarget};
use crate::instance::{self, InstanceEdit, InstanceView};
use crate::java::{detect, JavaInfo};
use crate::launch;
use crate::mcmod_search;
use crate::minecraft::manifest::{get_manifest, VersionManifest};
use crate::modloader::{self, LoaderKind, LoaderSpec, LoaderVersion};
use crate::multiplayer::{self, MultiplayerView};
use crate::settings::Settings;
use crate::state::Core;
use crate::system;
use crate::tasks::{TaskHandle, TaskSnapshot};
use crate::update_check::{self, UpdateInfo};
use crate::util::{now_ms, CmdResult, IntoCmd};

type AppState<'a> = State<'a, Arc<Core>>;

// ───────────────────────── 窗口 ─────────────────────────

/// 应用 Windows 11 窗口材质（Mica / Acrylic / Tabbed）
pub fn apply_window_effect(win: &tauri::WebviewWindow, effect: &str, theme: &str) -> anyhow::Result<()> {
    use tauri::window::{Effect, EffectsBuilder};
    let e = match (effect, theme) {
        ("mica", "dark") => Some(Effect::MicaDark),
        ("mica", "light") => Some(Effect::MicaLight),
        ("mica", _) => Some(Effect::Mica),
        ("tabbed", "dark") => Some(Effect::TabbedDark),
        ("tabbed", "light") => Some(Effect::TabbedLight),
        ("tabbed", _) => Some(Effect::Tabbed),
        ("acrylic", _) => Some(Effect::Acrylic),
        _ => None,
    };
    let cfg = e.map(|e| EffectsBuilder::new().effect(e).build());
    win.set_effects(cfg).map_err(|e| anyhow!("设置窗口材质失败：{e}"))
}

// ───────────────────────── 设置 / 系统 ─────────────────────────

#[tauri::command]
pub async fn get_settings(core: AppState<'_>) -> CmdResult<Settings> {
    Ok(core.settings())
}

#[tauri::command]
pub async fn save_settings(core: AppState<'_>, settings: Settings) -> CmdResult<Settings> {
    let old = core.settings();
    let saved = core.save_settings(settings).cmd()?;
    if old.window_effect != saved.window_effect || old.theme != saved.theme {
        if let Some(win) = core.main_window() {
            if let Err(e) = apply_window_effect(&win, &saved.window_effect, &saved.theme) {
                eprintln!("{e:#}");
            }
        }
    }
    if old.game_dir != saved.game_dir {
        if let Some(dir) = &saved.game_dir {
            std::fs::create_dir_all(dir).map_err(|e| format!("无法创建游戏目录：{e}"))?;
        }
    }
    if old.mp_auto_leave != saved.mp_auto_leave {
        multiplayer::sync_keep_flag(&core);
    }
    if old.mp_download_source != saved.mp_download_source {
        // 联机页显示的下载源顺序跟着变
        core.multiplayer.emit(&core);
    }
    Ok(saved)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub version: String,
    pub data_dir: String,
    pub game_dir: String,
    pub total_memory_mb: u64,
    pub available_memory_mb: u64,
    pub auto_memory_mb: u32,
    pub curseforge_configured: bool,
    pub local_config_path: Option<String>,
    /// 微软登录（设备码流程）是否已配置 Client ID；没配置时账户面板的"添加微软账户"要禁用
    pub msa_configured: bool,
    /// Windows 凭据管理器是否可用；为 false 时账户令牌仍以明文存在 accounts.json 里
    pub secure_storage_available: bool,
    /// 旧默认目录（%APPDATA%）里还有版本、且当前使用的是新默认目录时给出，用于提示迁移
    pub legacy_game_dir: Option<String>,
}

#[tauri::command]
pub async fn get_system_info(core: AppState<'_>) -> CmdResult<SystemInfo> {
    Ok(SystemInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        data_dir: core.paths.data_dir.display().to_string(),
        game_dir: core.game_dirs().root.display().to_string(),
        total_memory_mb: system::total_memory_mb(),
        available_memory_mb: system::available_memory_mb(),
        auto_memory_mb: system::auto_memory_mb(),
        curseforge_configured: core.local_config.curseforge_api_key.is_some(),
        local_config_path: core.local_config.loaded_from.clone(),
        msa_configured: core.local_config.msa_client_id.is_some(),
        secure_storage_available: secure::is_available(),
        legacy_game_dir: {
            let legacy = core.paths.legacy_game_dir();
            let has_versions = std::fs::read_dir(legacy.join("versions"))
                .map(|mut d| d.next().is_some())
                .unwrap_or(false);
            (core.settings().game_dir.is_none() && core.game_dirs().root != legacy && has_versions)
                .then(|| legacy.display().to_string())
        },
    })
}

/// 实时内存状态（设置页 / 实例设置的内存条每秒轮询）
#[tauri::command]
pub async fn get_memory_status() -> CmdResult<system::MemoryStatus> {
    Ok(system::memory_status())
}

// ───────────────────────── 版本 / 实例 ─────────────────────────

#[tauri::command]
pub async fn get_version_manifest(core: AppState<'_>, force: Option<bool>) -> CmdResult<VersionManifest> {
    get_manifest(&core, force.unwrap_or(false)).await.cmd()
}

#[tauri::command]
pub async fn list_instances(core: AppState<'_>) -> CmdResult<Vec<InstanceView>> {
    Ok(instance::list(&core))
}

#[tauri::command]
pub async fn create_instance(
    core: AppState<'_>,
    name: String,
    mc_version: String,
    loaders: Option<Vec<LoaderSpec>>,
    addons: Option<Vec<InstallItem>>,
) -> CmdResult<String> {
    instance::create(&core, name, mc_version, loaders.unwrap_or_default(), addons.unwrap_or_default()).cmd()
}

#[tauri::command]
pub async fn rename_instance(core: AppState<'_>, old_name: String, new_name: String) -> CmdResult<()> {
    instance::rename(&core, &old_name, &new_name).cmd()
}

#[tauri::command]
pub async fn delete_instance(core: AppState<'_>, name: String) -> CmdResult<()> {
    instance::delete(&core, &name).cmd()
}

#[tauri::command]
pub async fn update_instance(core: AppState<'_>, name: String, edit: InstanceEdit) -> CmdResult<InstanceView> {
    instance::update(&core, &name, edit).cmd()
}

#[tauri::command]
pub async fn repair_instance(core: AppState<'_>, name: String) -> CmdResult<String> {
    instance::repair(&core, name).cmd()
}

#[tauri::command]
pub async fn select_instance(core: AppState<'_>, name: Option<String>) -> CmdResult<Settings> {
    core.update_settings(|s| s.selected_instance = name).cmd()
}

#[tauri::command]
pub async fn list_saves(core: AppState<'_>, name: String) -> CmdResult<Vec<String>> {
    Ok(instance::list_saves(&core, &name))
}

/// 打开实例目录（versions/<实例名>/）；`sub` 为子目录（资源管理里的“打开 mods 文件夹”等）
#[tauri::command]
pub async fn open_instance_dir(core: AppState<'_>, name: String, sub: Option<String>) -> CmdResult<()> {
    let mut dir = core.game_dirs().instance_dir(&name);
    if let Some(s) = sub.filter(|s| !s.is_empty()) {
        if s.contains("..") || s.contains(':') {
            return Err("非法的子目录".into());
        }
        dir = dir.join(s);
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    open_in_explorer(&dir.display().to_string())
}

// ───────────────────────── 任务 ─────────────────────────

#[tauri::command]
pub async fn list_tasks(core: AppState<'_>) -> CmdResult<Vec<TaskSnapshot>> {
    Ok(core.tasks.list())
}

#[tauri::command]
pub async fn cancel_task(core: AppState<'_>, id: String) -> CmdResult<()> {
    match core.tasks.get(&id) {
        Some(t) => {
            t.cancel();
            Ok(())
        }
        None => Err("任务不存在".into()),
    }
}

#[tauri::command]
pub async fn clear_finished_tasks(core: AppState<'_>) -> CmdResult<Vec<TaskSnapshot>> {
    core.tasks.clear_finished();
    Ok(core.tasks.list())
}

// ───────────────────────── 账户 ─────────────────────────

/// 没有正版资格时添加离线 / 外置登录账户的报错（权威检查在后端，前端只做提示）
const GENUINE_REQUIRED_TO_ADD: &str = "请先登录一个拥有 Minecraft Java 版的微软账户，才能添加离线账户或外置登录账户";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountList {
    pub accounts: Vec<AccountView>,
    pub selected: Option<String>,
    /// 是否有正版资格（至少一个登录状态有效的微软账户，见 `AccountStore::genuine_verified`）；
    /// 为 false 时前端禁用“离线账户 / 外置登录”入口，并给已有的离线 / 外置账户标上“需要正版验证”
    pub genuine_verified: bool,
}

#[tauri::command]
pub async fn list_accounts(core: AppState<'_>) -> CmdResult<AccountList> {
    let store = core.accounts.lock().await;
    let accounts = store.views();
    let genuine_verified = store.genuine_verified();
    drop(store);
    Ok(AccountList { accounts, selected: core.settings().selected_account, genuine_verified })
}

#[tauri::command]
pub async fn add_offline_account(core: AppState<'_>, name: String) -> CmdResult<AccountView> {
    if !core.accounts.lock().await.genuine_verified() {
        return Err(GENUINE_REQUIRED_TO_ADD.into());
    }
    let name = name.trim().to_string();
    validate_offline_name(&name).cmd()?;
    let account = Account {
        id: uuid::Uuid::new_v4().simple().to_string(),
        kind: AccountKind::Offline,
        uuid: offline_uuid(&name),
        name,
        access_token: uuid::Uuid::new_v4().simple().to_string(),
        client_token: String::new(),
        server_url: None,
        server_name: None,
        username: None,
        metadata_b64: None,
        created_at: now_ms(),
        ms_refresh_token: String::new(),
        token_expires_at: 0,
        skin_url: None,
        cape_url: None,
        slim: false,
        needs_relogin: false,
        secure_storage: false,
    };
    let saved = core.accounts.lock().await.upsert(account).cmd()?;
    let id = saved.id.clone();
    core.update_settings(|s| s.selected_account = Some(id)).cmd()?;
    Ok(AccountView::from(&saved))
}

#[tauri::command]
pub async fn check_auth_server(core: AppState<'_>, url: String) -> CmdResult<ServerInfo> {
    yggdrasil::resolve_server(&core.http, &url).await.cmd()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YggLoginResult {
    /// ok / choose_profile
    pub status: String,
    pub account: Option<AccountView>,
    pub profiles: Vec<GameProfile>,
}

async fn yggdrasil_login(
    core: &Core,
    server: &str,
    username: &str,
    password: &str,
    profile_id: Option<String>,
) -> anyhow::Result<YggLoginResult> {
    let info = yggdrasil::resolve_server(&core.http, server).await?;
    let root = info.api_root.clone();
    let token = uuid::Uuid::new_v4().simple().to_string();
    let r = yggdrasil::authenticate(&core.http, &root, username, password, &token).await?;
    let client_token = r.client_token.clone().unwrap_or(token);

    let (profile, access_token) = match r.selected_profile.clone() {
        Some(p) if profile_id.as_deref().map(|id| id == p.id).unwrap_or(true) => (p, r.access_token.clone()),
        _ => {
            if r.available_profiles.is_empty() {
                bail!("该账户下还没有角色，请先到认证服务器网站创建角色");
            }
            let chosen = match &profile_id {
                Some(id) => r.available_profiles.iter().find(|p| &p.id == id).cloned(),
                None if r.available_profiles.len() == 1 => r.available_profiles.first().cloned(),
                None => None,
            };
            match chosen {
                Some(p) => {
                    let rr = yggdrasil::refresh(&core.http, &root, &r.access_token, &client_token, Some(&p)).await?;
                    (rr.selected_profile.unwrap_or(p), rr.access_token)
                }
                None => {
                    return Ok(YggLoginResult {
                        status: "choose_profile".into(),
                        account: None,
                        profiles: r.available_profiles.clone(),
                    })
                }
            }
        }
    };

    let account = Account {
        id: uuid::Uuid::new_v4().simple().to_string(),
        kind: AccountKind::Yggdrasil,
        name: profile.name,
        uuid: profile.id,
        access_token,
        client_token,
        server_url: Some(root),
        server_name: info.server_name.clone(),
        username: Some(username.to_string()),
        metadata_b64: Some(info.metadata_b64.clone()),
        created_at: now_ms(),
        ms_refresh_token: String::new(),
        token_expires_at: 0,
        skin_url: None,
        cape_url: None,
        slim: false,
        needs_relogin: false,
        secure_storage: false,
    };
    let saved = core.accounts.lock().await.upsert(account)?;
    let id = saved.id.clone();
    core.update_settings(|s| s.selected_account = Some(id))?;
    Ok(YggLoginResult {
        status: "ok".into(),
        account: Some(AccountView::from(&saved)),
        profiles: Vec::new(),
    })
}

#[tauri::command]
pub async fn add_yggdrasil_account(
    core: AppState<'_>,
    server: String,
    username: String,
    password: String,
    profile_id: Option<String>,
) -> CmdResult<YggLoginResult> {
    if !core.accounts.lock().await.genuine_verified() {
        return Err(GENUINE_REQUIRED_TO_ADD.into());
    }
    if username.trim().is_empty() || password.is_empty() {
        return Err("请输入账号和密码".into());
    }
    yggdrasil_login(&core, &server, username.trim(), &password, profile_id).await.cmd()
}

#[tauri::command]
pub async fn remove_account(core: AppState<'_>, id: String) -> CmdResult<AccountList> {
    // 删除最后一个微软账户也允许：不级联删除离线 / 外置账户，它们之后只是被锁住（genuine_verified 变为 false）
    let mut store = core.accounts.lock().await;
    store.remove(&id).cmd()?;
    let next = store.accounts.first().map(|a| a.id.clone());
    let accounts = store.views();
    let genuine_verified = store.genuine_verified();
    drop(store);
    let selected = if core.settings().selected_account.as_deref() == Some(id.as_str()) {
        core.update_settings(|s| s.selected_account = next).cmd()?.selected_account
    } else {
        core.settings().selected_account
    };
    Ok(AccountList { accounts, selected, genuine_verified })
}

#[tauri::command]
pub async fn select_account(core: AppState<'_>, id: String) -> CmdResult<Settings> {
    if core.accounts.lock().await.get(&id).is_none() {
        return Err("账户不存在".into());
    }
    core.update_settings(|s| s.selected_account = Some(id)).cmd()
}

/// 账户皮肤（外置登录从认证服务器获取并缓存；离线账户返回空，前端显示默认皮肤）
#[tauri::command]
pub async fn get_account_skin(core: AppState<'_>, id: String, force: Option<bool>) -> CmdResult<SkinView> {
    let account = core.accounts.lock().await.get(&id).cloned();
    let Some(account) = account else {
        return Err("账户不存在".into());
    };
    let core = core.inner().clone();
    Ok(skin::account_skin(&core, &account, force.unwrap_or(false)).await)
}

// ───────────────────────────────────────────── 微软正版登录 ─────────────────────────────────────────────
//
// 设备码流程：前端先调用 start_msa_login 拿到一个任务 id，之后的每一步进度都通过 "msa-login"
// 事件（按 taskId 过滤）推给前端；取消直接复用已有的 cancel_task(taskId)。

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct MsaLoginEvent {
    pub task_id: String,
    /// device_code / waiting / xbox / minecraft / profile / success / error
    pub stage: String,
    pub user_code: Option<String>,
    pub verification_uri: Option<String>,
    pub expires_in: Option<u64>,
    pub interval: Option<u64>,
    pub message: Option<String>,
    pub account: Option<AccountView>,
}

impl MsaLoginEvent {
    fn new(task_id: &str, stage: &str) -> Self {
        Self { task_id: task_id.to_string(), stage: stage.to_string(), ..Default::default() }
    }
}

fn emit_msa(core: &Core, ev: MsaLoginEvent) {
    let _ = core.app.emit("msa-login", ev);
}

/// 尝试自动打开一次系统默认浏览器；失败不算错误（用户还能手动点"打开浏览器登录"）
fn open_verification_uri(url: &str) {
    if let Err(e) = tauri_plugin_opener::open_url(url, None::<&str>) {
        eprintln!("自动打开浏览器失败，稍后用户可手动打开：{e}");
        let _ = open_in_explorer(url);
    }
}

/// 轮询直到微软 access_token 下发、超时或被取消
async fn poll_until_done(
    core: &Core,
    task: &TaskHandle,
    client_id: &str,
    device: &msa::DeviceCodeResponse,
) -> anyhow::Result<msa::MsTokenResponse> {
    let mut interval = device.interval.max(1);
    let deadline = std::time::Instant::now() + Duration::from_secs(device.expires_in.max(30));
    loop {
        if task.is_cancelled() {
            bail!("用户取消了登录");
        }
        if std::time::Instant::now() >= deadline {
            bail!("登录代码已过期，请重新开始登录");
        }
        tokio::time::sleep(Duration::from_secs(interval)).await;
        if task.is_cancelled() {
            bail!("用户取消了登录");
        }
        match msa::poll_device_token(&core.http, client_id, &device.device_code).await {
            Ok(msa::PollOutcome::Success(t)) => return Ok(t),
            Ok(msa::PollOutcome::Pending) => continue,
            Ok(msa::PollOutcome::SlowDown) => {
                interval += 5;
                continue;
            }
            Err(e) => return Err(e),
        }
    }
}

async fn run_msa_login(core: &Arc<Core>, task: &TaskHandle, client_id: &str) -> anyhow::Result<AccountView> {
    task.set_stage(0, 6, "正在准备登录", 0, 0);
    emit_msa(core, MsaLoginEvent::new(&task.id, "device_code"));
    let device = msa::request_device_code(&core.http, client_id).await?;

    task.set_stage(1, 6, "等待在浏览器里完成登录", 0, 0);
    let mut waiting = MsaLoginEvent::new(&task.id, "waiting");
    waiting.user_code = Some(device.user_code.clone());
    waiting.verification_uri = Some(device.verification_uri.clone());
    waiting.expires_in = Some(device.expires_in);
    waiting.interval = Some(device.interval.max(1));
    emit_msa(core, waiting);
    open_verification_uri(&device.verification_uri);

    let ms_token = poll_until_done(core, task, client_id, &device).await?;

    task.set_stage(2, 6, "登录 Xbox Live", 0, 0);
    emit_msa(core, MsaLoginEvent::new(&task.id, "xbox"));
    let xbl = msa::xbl_authenticate(&core.http, &ms_token.access_token).await?;

    task.set_stage(3, 6, "获取 XSTS 票据", 0, 0);
    let xsts = msa::xsts_authorize(&core.http, &xbl.token).await?;

    task.set_stage(4, 6, "登录 Minecraft", 0, 0);
    emit_msa(core, MsaLoginEvent::new(&task.id, "minecraft"));
    let mc = msa::mc_login_with_xbox(&core.http, &xsts.uhs, &xsts.token).await?;

    if !msa::mc_check_entitlement(&core.http, &mc.access_token).await? {
        bail!("这个账户没有购买 Minecraft Java 版，请先在 minecraft.net 购买后再试");
    }

    task.set_stage(5, 6, "读取游戏档案", 0, 0);
    emit_msa(core, MsaLoginEvent::new(&task.id, "profile"));
    let profile = msa::mc_profile(&core.http, &mc.access_token).await?;

    let skin = profile.skins.iter().find(|s| s.state == "ACTIVE");
    let cape = profile.capes.iter().find(|c| c.state == "ACTIVE");

    let account = Account {
        id: uuid::Uuid::new_v4().simple().to_string(),
        kind: AccountKind::Microsoft,
        name: profile.name.clone(),
        uuid: profile.id.clone(),
        access_token: mc.access_token.clone(),
        client_token: String::new(),
        server_url: None,
        server_name: None,
        username: None,
        metadata_b64: None,
        created_at: now_ms(),
        ms_refresh_token: ms_token.refresh_token.clone().unwrap_or_default(),
        token_expires_at: now_ms() + mc.expires_in.max(1).saturating_mul(1000),
        skin_url: skin.map(|s| s.url.clone()),
        cape_url: cape.map(|c| c.url.clone()),
        slim: skin.map(|s| s.variant.as_deref() == Some("SLIM")).unwrap_or(false),
        needs_relogin: false,
        secure_storage: false,
    };

    // 预取并缓存皮肤贴图，失败不影响登录本身
    let _ = skin::account_skin(core, &account, false).await;

    let saved = core.accounts.lock().await.upsert(account)?;
    let id = saved.id.clone();
    core.update_settings(|s| s.selected_account = Some(id))?;
    Ok(AccountView::from(&saved))
}

/// 开始微软正版登录（设备码流程）。立即返回一个任务 id：
/// - 进度和设备码通过 "msa-login" 事件（payload 带 taskId）推给前端
/// - 取消用已有的 cancel_task(taskId)
/// - 最终结果也能从 "task-update" 事件里看到该任务的 success / failed / cancelled
#[tauri::command]
pub async fn start_msa_login(core: AppState<'_>) -> CmdResult<String> {
    let core = core.inner().clone();
    let client_id = core
        .local_config
        .msa_client_id
        .clone()
        .ok_or_else(|| "未配置微软登录 Client ID，暂不能使用微软账户登录".to_string())?;
    let task = core.tasks.create("微软账户登录", "msa_login");
    let task_id = task.id.clone();
    let core2 = core.clone();
    let task2 = task.clone();
    tauri::async_runtime::spawn(async move {
        let result = run_msa_login(&core2, &task2, &client_id).await;
        match &result {
            Ok(view) => emit_msa(&core2, {
                let mut ev = MsaLoginEvent::new(&task2.id, "success");
                ev.account = Some(view.clone());
                ev
            }),
            Err(e) => {
                if !task2.is_cancelled() {
                    let mut ev = MsaLoginEvent::new(&task2.id, "error");
                    ev.message = Some(format!("{:#}", e));
                    emit_msa(&core2, ev);
                }
            }
        }
        task2.finish(&result.map(|_| ()));
    });
    Ok(task_id)
}

// ───────────────────────── Java ─────────────────────────

#[tauri::command]
pub async fn list_java(core: AppState<'_>) -> CmdResult<Vec<JavaInfo>> {
    let paths = core.paths.clone();
    tokio::task::spawn_blocking(move || detect::scan(&paths))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn inspect_java(path: String) -> CmdResult<JavaInfo> {
    detect::inspect(&path, "自定义").ok_or_else(|| "找不到 javaw.exe / java.exe".to_string())
}

// ───────────────────────── 启动 ─────────────────────────

#[tauri::command]
pub async fn launch_game(core: AppState<'_>, name: String) -> CmdResult<()> {
    let core = core.inner().clone();
    launch::launch(core, name).await.cmd()
}

#[tauri::command]
pub async fn kill_game(core: AppState<'_>, name: String) -> CmdResult<()> {
    launch::kill(&core, &name).cmd()
}

#[tauri::command]
pub async fn get_game_log(core: AppState<'_>, name: String) -> CmdResult<Vec<String>> {
    Ok(launch::get_log(&core, &name))
}

#[tauri::command]
pub async fn running_games(core: AppState<'_>) -> CmdResult<Vec<String>> {
    Ok(core.running_instances())
}

// ───────────────────────── 清理 ─────────────────────────

/// 扫描可清理的内容（只统计，不删除）
#[tauri::command]
pub async fn scan_cleanup(core: AppState<'_>) -> CmdResult<CleanupScan> {
    let ctx = CleanCtx::from_core(&core);
    tokio::task::spawn_blocking(move || cleanup::scan(&ctx))
        .await
        .map_err(|e| e.to_string())
}

/// 清理所选类别（cache / logs / crash / components）。目标由后端重新计算，失败的文件只计数
#[tauri::command]
pub async fn run_cleanup(core: AppState<'_>, categories: Vec<String>) -> CmdResult<CleanupResult> {
    let ctx = CleanCtx::from_core(&core);
    tokio::task::spawn_blocking(move || cleanup::run(&ctx, &categories))
        .await
        .map_err(|e| e.to_string())?
        .cmd()
}

// ───────────────────────── 杂项 ─────────────────────────

fn open_in_explorer(target: &str) -> CmdResult<()> {
    std::process::Command::new("explorer")
        .arg(target)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("无法打开：{e}"))
}

#[tauri::command]
pub async fn open_path(path: String) -> CmdResult<()> {
    if !std::path::Path::new(&path).exists() {
        return Err("路径不存在".into());
    }
    open_in_explorer(&path)
}

#[tauri::command]
pub async fn open_url(url: String) -> CmdResult<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("只能打开 http(s) 链接".into());
    }
    // 优先用 tauri-plugin-opener（Tauri 官方、跨平台更规范），失败时退回 explorer 兜底
    if tauri_plugin_opener::open_url(&url, None::<&str>).is_ok() {
        return Ok(());
    }
    open_in_explorer(&url)
}

/// 读取本地图片并转为 data URL（用于自定义背景，无需开启 asset 协议）
#[tauri::command]
pub async fn read_image_data_url(path: String) -> CmdResult<String> {
    let p = std::path::PathBuf::from(path.trim().trim_matches('"'));
    let ext = p
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        _ => return Err("只支持 png / jpg / webp / gif / bmp 图片".into()),
    };
    let meta = tokio::fs::metadata(&p).await.map_err(|_| "图片不存在".to_string())?;
    if meta.len() > 25 * 1024 * 1024 {
        return Err("图片不能超过 25 MB".into());
    }
    let bytes = tokio::fs::read(&p).await.map_err(|e| e.to_string())?;
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

// ───────────────────────── 模组加载器 ─────────────────────────

#[tauri::command]
pub async fn list_loader_versions(
    core: AppState<'_>,
    kind: LoaderKind,
    mc_version: String,
    force: Option<bool>,
) -> CmdResult<Vec<LoaderVersion>> {
    modloader::list_versions(&core, kind, &mc_version, force.unwrap_or(false)).await.cmd()
}

/// 为已有实例安装 / 更换加载器，返回任务 id。`addons` 为随加载器安装的前置模组（Fabric API / QFAPI）
#[tauri::command]
pub async fn install_loader(
    core: AppState<'_>,
    name: String,
    loaders: Vec<LoaderSpec>,
    addons: Option<Vec<InstallItem>>,
) -> CmdResult<String> {
    modloader::start_install(core.inner(), name, loaders, addons.unwrap_or_default()).cmd()
}

// ───────────────────────── 社区资源 ─────────────────────────

#[tauri::command]
pub async fn community_search(core: AppState<'_>, query: SearchQuery) -> CmdResult<SearchPage> {
    community::search(&core, &query).await.cmd()
}

#[tauri::command]
pub async fn community_categories(
    core: AppState<'_>,
    platform: Platform,
    kind: ResourceKind,
) -> CmdResult<Vec<Category>> {
    community::categories(&core, platform, kind).await.cmd()
}

#[tauri::command]
pub async fn community_project(
    core: AppState<'_>,
    platform: Platform,
    id: String,
    kind: ResourceKind,
) -> CmdResult<ProjectDetail> {
    community::project(&core, platform, &id, kind).await.cmd()
}

#[tauri::command]
pub async fn community_versions(
    core: AppState<'_>,
    platform: Platform,
    project_id: String,
    mc_version: Option<String>,
    loaders: Option<Vec<String>>,
) -> CmdResult<Vec<ResourceVersion>> {
    let mc = mc_version.filter(|m| !m.trim().is_empty());
    community::versions(&core, platform, &project_id, mc.as_deref(), &loaders.unwrap_or_default())
        .await
        .cmd()
}

/// 安装前的计划：所选版本 + 必需依赖（已安装的会标记）
#[tauri::command]
pub async fn community_plan(
    core: AppState<'_>,
    instance: String,
    kind: ResourceKind,
    title: String,
    icon_url: Option<String>,
    version: ResourceVersion,
) -> CmdResult<Vec<PlanItem>> {
    community::plan_install(&core, &instance, kind, title, icon_url, version).await.cmd()
}

#[tauri::command]
pub async fn community_install(
    core: AppState<'_>,
    instance: String,
    kind: ResourceKind,
    save: Option<String>,
    items: Vec<InstallItem>,
) -> CmdResult<String> {
    community::start_install(core.inner(), instance, kind, save, items).cmd()
}

#[tauri::command]
pub async fn community_install_modpack(
    core: AppState<'_>,
    version: ResourceVersion,
    name: String,
    title: String,
) -> CmdResult<String> {
    community::modpack::start_remote(core.inner(), version, name, title).cmd()
}

/// 识别本地压缩包：mrpack / curseforge / world / unknown
#[tauri::command]
pub async fn inspect_archive(path: String) -> CmdResult<ArchiveInfo> {
    let p = std::path::PathBuf::from(path.trim().trim_matches('"'));
    if !p.is_file() {
        return Err("文件不存在".into());
    }
    tokio::task::spawn_blocking(move || community::modpack::inspect(&p))
        .await
        .map_err(|e| e.to_string())?
        .cmd()
}

#[tauri::command]
pub async fn import_modpack(core: AppState<'_>, path: String, name: String) -> CmdResult<String> {
    community::modpack::start_import(core.inner(), path, name).cmd()
}

#[tauri::command]
pub async fn import_world(core: AppState<'_>, path: String, instance: String) -> CmdResult<String> {
    community::world::start_import(core.inner(), path, instance).cmd()
}

#[tauri::command]
pub async fn get_missing_files(core: AppState<'_>, name: String) -> CmdResult<Vec<MissingFile>> {
    Ok(community::modpack::read_missing(&core, &name))
}

#[tauri::command]
pub async fn dismiss_missing_files(core: AppState<'_>, name: String) -> CmdResult<()> {
    community::modpack::dismiss_missing(&core, &name).cmd()
}

// ───────────────────────── 实例内资源管理 ─────────────────────────

#[tauri::command]
pub async fn list_instance_resources(
    core: AppState<'_>,
    name: String,
    kind: ResourceKind,
) -> CmdResult<Vec<LocalResource>> {
    let core = core.inner().clone();
    tokio::task::spawn_blocking(move || community::local::list(&core, &name, kind))
        .await
        .map_err(|e| e.to_string())?
        .cmd()
}

#[tauri::command]
pub async fn set_resource_enabled(
    core: AppState<'_>,
    name: String,
    kind: ResourceKind,
    file: String,
    enabled: bool,
) -> CmdResult<String> {
    community::local::set_enabled(&core, &name, kind, &file, enabled).cmd()
}

#[tauri::command]
pub async fn delete_instance_resource(
    core: AppState<'_>,
    name: String,
    kind: ResourceKind,
    file: String,
) -> CmdResult<()> {
    community::local::delete(&core, &name, kind, &file).cmd()
}

#[tauri::command]
pub async fn reveal_instance_resource(
    core: AppState<'_>,
    name: String,
    kind: ResourceKind,
    file: String,
) -> CmdResult<()> {
    community::local::reveal(&core, &name, kind, &file).cmd()
}

// ───────────────────────── 联机（EasyTier） ─────────────────────────
//
// 房间、邀请码、成员、局域网发现由启动器实现，网络层是以管理员身份运行的未修改 EasyTier 官方程序；
// 状态变化另外通过 `multiplayer-state` 事件推送。

#[tauri::command]
pub async fn mp_status(core: AppState<'_>) -> CmdResult<MultiplayerView> {
    Ok(core.multiplayer.view(&core))
}

/// 下载并安装 EasyTier，返回任务 id
#[tauri::command]
pub async fn mp_install(core: AppState<'_>) -> CmdResult<String> {
    multiplayer::easytier::start_install(core.inner()).cmd()
}

/// 房主：创建房间（会弹出 UAC）
#[tauri::command]
pub async fn mp_create_room(core: AppState<'_>, name: String) -> CmdResult<MultiplayerView> {
    let core = core.inner().clone();
    multiplayer::create_room(&core, &name).await.cmd()?;
    Ok(core.multiplayer.view(&core))
}

/// 房客：用邀请码加入（会弹出 UAC）
#[tauri::command]
pub async fn mp_join_room(core: AppState<'_>, code: String) -> CmdResult<MultiplayerView> {
    let core = core.inner().clone();
    multiplayer::join_room(&core, &code).await.cmd()?;
    Ok(core.multiplayer.view(&core))
}

/// 退出房间（也用于清除错误提示）
#[tauri::command]
pub async fn mp_leave_room(core: AppState<'_>) -> CmdResult<MultiplayerView> {
    let core = core.inner().clone();
    multiplayer::leave(&core).await.cmd()?;
    Ok(core.multiplayer.view(&core))
}

/// 检测服务器延迟（TCP 连接耗时，毫秒；无法检测时为 null）
#[tauri::command]
pub async fn mp_test_servers(urls: Vec<String>) -> CmdResult<Vec<Option<u32>>> {
    Ok(multiplayer::test_servers(urls).await)
}

// ──────────────────────────────── 更新检查 ────────────────────────────────

/// 请求 GitHub Releases API，和当前版本比较；只做提示，不自动下载安装。
/// 403 / 429（限流）等错误原样返回给前端——自动检查时前端会安静吞掉，手动点“检查更新”时会提示用户重试。
#[tauri::command]
pub async fn check_for_update(core: AppState<'_>) -> CmdResult<UpdateInfo> {
    update_check::check(&core).await.cmd()
}

// ──────────────────────────────── 更多 · 自定义下载 ────────────────────────────────

/// 把一个直链下载到某个实例的 mods / resourcepacks / shaderpacks / 某个存档 / config，返回任务 id
#[tauri::command]
pub async fn download_custom_file(
    core: AppState<'_>,
    instance: String,
    url: String,
    target: CustomDownloadTarget,
    filename: Option<String>,
) -> CmdResult<String> {
    let core = core.inner().clone();
    custom_download::start(&core, instance, url, target, filename).await.cmd()
}

// ─────────────────────────── 社区资源 · 中文名联网查询 ───────────────────────────

/// 中文模组名联网兜底查询：`src/modAliases.ts` 的静态表查不到时，去 MC 百科搜索页猜几个
/// 候选英文关键词。任何失败（网络、超时、没匹配到）都已经在 `mcmod_search::lookup` 里安静
/// 吞掉了，这里永远返回 Ok，前端据此决定要不要用这个结果——查不到就原样用用户输入去搜。
#[tauri::command]
pub async fn lookup_mod_chinese_name(core: AppState<'_>, keyword: String) -> CmdResult<Vec<String>> {
    Ok(mcmod_search::lookup(&core, &keyword).await)
}
