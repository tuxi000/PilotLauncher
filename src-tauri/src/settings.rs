//! 启动器设置（settings.json）与本地私密配置（config.local.json）。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths::Paths;
use crate::util::{read_json, write_json_atomic};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum DownloadSource {
    /// 只用 Mojang 官方源
    Official,
    /// BMCLAPI 镜像优先，镜像失败时再回退官方
    Bmclapi,
    /// 官方优先，失败自动切换到 BMCLAPI
    #[default]
    OfficialFirst,
}

/// 社区资源（Modrinth / CurseForge）的下载源策略：镜像为 MCIM（mod.mcimirror.top）
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CommunitySource {
    /// 官方优先，失败自动切换到 MCIM
    #[default]
    OfficialFirst,
    /// MCIM 镜像优先，失败回退官方
    MirrorFirst,
    /// 只用官方 API 与 CDN
    Official,
}

/// EasyTier 安装包的下载源（两处文件逐字节相同，失败时自动换另一个）
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum MpDownloadSource {
    /// GitHub Releases 优先，失败换 Gitee
    #[default]
    GithubFirst,
    /// Gitee（EasyTier 在 Gitee 上的仓库）优先，失败换 GitHub
    GiteeFirst,
}

/// 联机服务器（EasyTier 的 peer 节点）
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MpServer {
    pub id: String,
    pub name: String,
    /// 例如 tcp://example.com:11010
    pub url: String,
    pub enabled: bool,
}

/// 收藏的房间
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MpFavorite {
    pub id: String,
    pub name: String,
    /// 邀请码 PL-…
    pub code: String,
    pub note: String,
    pub created_at: u64,
}

/// 默认的联机服务器。
/// EasyTier 官方的 public.easytier.top 已无法解析（2026-12 查询为 NXDOMAIN，官方 GUI 也已不再预置公共服务器），
/// 这里预置的是 EasyTier 官方讨论区（GitHub Discussions #1848）里社区成员公开分享的节点，由社区提供、不保证稳定。
pub fn default_mp_servers() -> Vec<MpServer> {
    vec![MpServer {
        id: "community-et-hk".into(),
        name: "社区公共节点（香港）".into(),
        url: "tcp://et-hk.clickor.click:11010".into(),
        enabled: true,
    }]
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum MemoryMode {
    #[default]
    Auto,
    Manual,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub download_source: DownloadSource,
    /// 社区资源（Mod / 整合包 / 资源包 …）的源策略
    pub community_source: CommunitySource,
    /// 并发下载数（1~128）
    pub concurrency: usize,
    /// 每个文件的重试次数
    pub retries: u32,
    pub memory_mode: MemoryMode,
    /// 手动模式下的最大内存（MB）
    pub memory_mb: u32,
    /// 全局 Java 路径覆盖（为空则自动下载/选择官方运行时）
    pub java_path: Option<String>,
    /// system / light / dark
    pub theme: String,
    /// mica / acrylic / tabbed / none
    pub window_effect: String,
    /// 是否启用 SVG 位移折射（较耗性能）
    pub glass_refraction: bool,
    /// 自定义游戏根目录（为空使用默认 .minecraft）
    pub game_dir: Option<String>,
    pub selected_instance: Option<String>,
    pub selected_account: Option<String>,
    /// 全局附加 JVM 参数
    pub jvm_args: String,
    /// 全局附加游戏参数
    pub game_args: String,
    /// 游戏窗口大小，0 表示默认
    pub window_width: u32,
    pub window_height: u32,
    /// 自定义首页背景图（本地图片路径）
    pub background_image: Option<String>,
    /// 内置背景（未设置自定义背景图时显示）的配色：blue / mint / coral / dusk / amber / sakura / graphite
    #[serde(default = "default_background_palette")]
    pub background_palette: String,
    /// 内置背景的构图：0 光晕波浪（原背景）/ 1 柔光渐变 / 2 细线几何；旧设置文件没有这个字段时为 0
    #[serde(default)]
    pub background_style: u32,
    /// 内置背景是否缓慢流动（系统开启“减少动画”时前端会自动停止）
    #[serde(default = "default_true")]
    pub background_animation: bool,
    /// 界面动画（页面切换、列表入场、启动按钮等非必要动效）；关闭后只保留加载指示等必要动画
    #[serde(default = "default_true")]
    pub ui_animation: bool,
    /// 启动游戏后启动器的行为：keep / minimize
    pub launcher_visibility: String,
    /// 是否在启动后台自动检查一次更新（默认开启），手动点“检查更新”不受此开关影响
    #[serde(default = "default_true")]
    pub check_updates: bool,
    /// 收到后端“running”事件后，界面继续展示“启动中”文案的秒数，到点才切换为“运行中”
    /// （纯前端 UI 展示行为，不影响后端启动逻辑本身；0 = 不延迟，立刻显示运行中）
    #[serde(default = "default_running_state_delay_secs")]
    pub running_state_delay_secs: u32,
    /// 联机昵称（为空时使用当前账户名）
    pub mp_nickname: String,
    /// 联机服务器列表（创建房间时使用所有启用的服务器）
    #[serde(default = "default_mp_servers")]
    pub mp_servers: Vec<MpServer>,
    /// 收藏的房间
    pub mp_favorites: Vec<MpFavorite>,
    /// 关闭启动器时自动退出房间（默认开启）
    #[serde(default = "default_true")]
    pub mp_auto_leave: bool,
    /// EasyTier 下载源
    pub mp_download_source: MpDownloadSource,
}

/// 背景配色的合法取值
pub const BACKGROUND_PALETTES: &[&str] = &["blue", "mint", "coral", "dusk", "amber", "sakura", "graphite"];

/// 内置背景构图的数量（background_style 取值 0..BACKGROUND_STYLES）
pub const BACKGROUND_STYLES: u32 = 3;

fn default_background_palette() -> String {
    "blue".into()
}

fn default_true() -> bool {
    true
}

fn default_running_state_delay_secs() -> u32 {
    8
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            download_source: DownloadSource::OfficialFirst,
            community_source: CommunitySource::OfficialFirst,
            concurrency: 32,
            retries: 3,
            memory_mode: MemoryMode::Auto,
            memory_mb: 4096,
            java_path: None,
            theme: "system".into(),
            window_effect: "mica".into(),
            glass_refraction: true,
            game_dir: None,
            selected_instance: None,
            selected_account: None,
            jvm_args: String::new(),
            game_args: String::new(),
            window_width: 0,
            window_height: 0,
            background_image: None,
            background_palette: default_background_palette(),
            background_style: 0,
            background_animation: true,
            ui_animation: true,
            launcher_visibility: "keep".into(),
            check_updates: true,
            running_state_delay_secs: default_running_state_delay_secs(),
            mp_nickname: String::new(),
            mp_servers: default_mp_servers(),
            mp_favorites: Vec::new(),
            mp_auto_leave: true,
            mp_download_source: MpDownloadSource::GithubFirst,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        let mut s: Settings = read_json(path).unwrap_or_default();
        s.normalize();
        s
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        write_json_atomic(path, self)
    }

    /// 把非法取值修正到合理范围
    pub fn normalize(&mut self) {
        self.concurrency = self.concurrency.clamp(1, 128);
        self.retries = self.retries.min(10);
        self.memory_mb = self.memory_mb.clamp(512, 65536);
        if !["system", "light", "dark"].contains(&self.theme.as_str()) {
            self.theme = "system".into();
        }
        if !["mica", "acrylic", "tabbed", "none"].contains(&self.window_effect.as_str()) {
            self.window_effect = "mica".into();
        }
        if !["keep", "minimize"].contains(&self.launcher_visibility.as_str()) {
            self.launcher_visibility = "keep".into();
        }
        if !BACKGROUND_PALETTES.contains(&self.background_palette.as_str()) {
            self.background_palette = default_background_palette();
        }
        if self.background_style >= BACKGROUND_STYLES {
            self.background_style = 0;
        }
        // 延迟秒数做一个合理上限保护（避免被设成天文数字导致界面看起来“卡死”）；下限 0 由 u32 天然保证
        self.running_state_delay_secs = self.running_state_delay_secs.min(600);
        // 联机：昵称最长 32 个字；服务器与收藏去掉空地址、补全 id
        self.mp_nickname = self.mp_nickname.trim().chars().filter(|c| !c.is_control()).take(32).collect();
        self.mp_servers.retain(|s| !s.url.trim().is_empty());
        self.mp_servers.truncate(32);
        for s in &mut self.mp_servers {
            s.url = s.url.trim().to_string();
            s.name = s.name.trim().chars().take(40).collect();
            if s.name.is_empty() {
                s.name = s.url.clone();
            }
            if s.id.trim().is_empty() {
                s.id = uuid::Uuid::new_v4().simple().to_string();
            }
        }
        self.mp_favorites.retain(|f| !f.code.trim().is_empty());
        self.mp_favorites.truncate(200);
        for f in &mut self.mp_favorites {
            f.code = f.code.trim().to_string();
            f.name = f.name.trim().chars().take(40).collect();
            f.note = f.note.trim().chars().take(200).collect();
            if f.id.trim().is_empty() {
                f.id = uuid::Uuid::new_v4().simple().to_string();
            }
        }
        for opt in [&mut self.java_path, &mut self.game_dir, &mut self.background_image] {
            if opt.as_deref().map(|s| s.trim().is_empty()).unwrap_or(false) {
                *opt = None;
            }
        }
    }
}

/// 本地私密配置，不进入版本控制（见 .gitignore）。
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LocalConfig {
    /// CurseForge API Key
    pub curseforge_api_key: Option<String>,
    /// 微软登录（设备码流程）用的 Azure 应用 Client ID；未配置时账户面板里的"添加微软账户"禁用
    pub msa_client_id: Option<String>,
    /// 读取到配置的文件路径（仅用于展示）
    #[serde(skip_deserializing)]
    pub loaded_from: Option<String>,
}

impl LocalConfig {
    /// 依次在以下位置查找 config.local.json：
    /// 1. 可执行文件所在目录  2. 启动器数据目录  3. 开发模式下的项目根目录
    pub fn load(paths: &Paths) -> Self {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("config.local.json"));
            }
        }
        candidates.push(paths.data_dir.join("config.local.json"));
        if cfg!(debug_assertions) {
            candidates.push(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("..")
                    .join("config.local.json"),
            );
        }
        let mut found: Option<LocalConfig> = None;
        for path in candidates {
            if path.is_file() {
                if let Ok(mut cfg) = read_json::<LocalConfig>(&path) {
                    if cfg
                        .curseforge_api_key
                        .as_deref()
                        .map(|k| k.trim().is_empty() || k.contains("在此填写"))
                        .unwrap_or(false)
                    {
                        cfg.curseforge_api_key = None;
                    }
                    if cfg
                        .msa_client_id
                        .as_deref()
                        .map(|k| k.trim().is_empty() || k.contains("在此填写"))
                        .unwrap_or(false)
                    {
                        cfg.msa_client_id = None;
                    }
                    cfg.loaded_from = Some(path.display().to_string());
                    found = Some(cfg);
                    break;
                }
            }
        }
        let mut cfg = found.unwrap_or_default();
        // 本地文件里没有 Key 时，使用构建时内置的 Key（发布版由 GitHub Actions 注入，源码里不含真实 Key）
        if cfg.curseforge_api_key.is_none() {
            if let Some(key) = option_env!("PILOT_CURSEFORGE_API_KEY") {
                let key = key.trim();
                if !key.is_empty() {
                    cfg.curseforge_api_key = Some(key.to_string());
                    cfg.loaded_from = Some("构建时内置".to_string());
                }
            }
        }
        if cfg.msa_client_id.is_none() {
            if let Some(id) = option_env!("PILOT_MSA_CLIENT_ID") {
                let id = id.trim();
                if !id.is_empty() {
                    cfg.msa_client_id = Some(id.to_string());
                }
            }
        }
        cfg
    }
}
