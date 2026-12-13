//! 联机：启动器自己实现房间 / 邀请码 / 成员 / 局域网发现，网络层使用**未修改**的 EasyTier 官方程序
//! （运行时下载，以管理员身份作为子进程运行，见 `elevate.rs`）。
//!
//! - 房主：随机生成 network-name / network-secret，使用所有启用的服务器作为 peers，固定虚拟 IP `10.218.118.1/24`；
//! - 房客：用邀请码里的网络名、密码和服务器加入，虚拟 IP 由 EasyTier 的 DHCP 自动分配（同一网段）；
//! - 每个人用 `--hostname` 带上自己的昵称；成员列表来自 `easytier-cli peer list` 的 JSON 输出，每 2 秒刷新；
//! - 局域网世界的发现与转发见 `lan.rs`。
//!
//! 状态通过 `multiplayer-state` 事件推送给前端。

pub mod cli;
pub mod easytier;
pub mod elevate;
pub mod invite;
pub mod lan;

use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context};
use serde::{Deserialize, Serialize};
use tauri::async_runtime::JoinHandle;
use tauri::Emitter;

use crate::paths::Paths;
use crate::state::Core;
use crate::util::{now_ms, read_json, write_json_atomic};

pub const STATE_EVENT: &str = "multiplayer-state";

/// 房主的固定虚拟 IP（网段 10.218.118.0/24，避开 EasyTier 默认 DHCP 网段 10.126.126.0/24 和文档示例 10.144.144.0/24）
pub const HOST_IP: &str = "10.218.118.1";
pub const HOST_IPV4: Ipv4Addr = Ipv4Addr::new(10, 218, 118, 1);
const HOST_CIDR: &str = "10.218.118.1/24";
/// 房主的房间信息服务端口（只监听在房主虚拟 IP 上）
pub const INFO_PORT: u16 = 47110;
/// 等待 EasyTier 启动（RPC 可用）的时间
const START_TIMEOUT: Duration = Duration::from_secs(30);
/// 连续多少次查询失败认为 EasyTier 已经不在了
const MAX_CLI_FAILS: u32 = 5;
/// 房主侧：多久没收到局域网公告就认为世界已关闭
const WORLD_EXPIRE: Duration = Duration::from_secs(6);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Host,
    Guest,
}

#[derive(Clone, Debug, PartialEq)]
enum Phase {
    Idle,
    Starting,
    Running,
    Error(String),
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LanWorld {
    pub motd: String,
    pub port: u16,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub hostname: String,
    pub ip: String,
    pub latency_ms: Option<f64>,
    /// local（本机）/ p2p（直连）/ relay（中继）
    pub conn: String,
    pub is_host: bool,
    pub is_self: bool,
}

/// 房间会话（写入 easytier/run/session.json；关闭启动器时不退出房间的话，下次启动据此接管）
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub role: Role,
    pub name: String,
    pub invite_code: String,
    pub nickname: String,
    pub peers: Vec<String>,
    pub rpc_port: u16,
    pub stop_file: PathBuf,
    pub keep_file: PathBuf,
    pub log_file: PathBuf,
    pub started_at: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RoomView {
    pub role: Role,
    pub name: String,
    pub invite_code: String,
    pub nickname: String,
    pub self_ip: Option<String>,
    pub host_ip: String,
    pub members: Vec<Member>,
    /// 房主：本机识别到的局域网世界；房客：房主告知的局域网世界
    pub world: Option<LanWorld>,
    /// 房客：能否连上房主的房间信息服务
    pub host_online: bool,
    /// 房客：可手动输入的地址（房主虚拟IP:端口）
    pub connect_address: Option<String>,
    /// 房客：本机转发端口（多人游戏列表里的条目指向它）
    pub local_port: Option<u16>,
    pub started_at: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MultiplayerView {
    pub installed: bool,
    pub installing: bool,
    pub version: String,
    pub package_size: u64,
    pub sources: Vec<String>,
    pub install_dir: String,
    /// idle / starting / running / error
    pub phase: String,
    pub error: Option<String>,
    pub room: Option<RoomView>,
    pub repo_url: String,
    pub license_url: String,
}

struct Inner {
    phase: Phase,
    session: Option<Session>,
    members: Vec<Member>,
    self_ip: Option<String>,
    world: Option<LanWorld>,
    /// 房主侧：最近一次收到局域网公告的时间
    world_seen: Option<Instant>,
    host_online: bool,
    host_fails: u32,
    /// 房客侧：正在转发的世界与本地端口
    forward: Option<(LanWorld, u16)>,
    cli_fails: u32,
    helper: Option<elevate::HelperProcess>,
    tasks: Vec<JoinHandle<()>>,
    forward_tasks: Vec<JoinHandle<()>>,
}

impl Inner {
    fn reset_room(&mut self) {
        self.session = None;
        self.members.clear();
        self.self_ip = None;
        self.world = None;
        self.world_seen = None;
        self.host_online = false;
        self.host_fails = 0;
        self.forward = None;
        self.cli_fails = 0;
    }
}

pub struct Manager {
    inner: Mutex<Inner>,
    /// 进入 / 退出房间互斥
    op_lock: tokio::sync::Mutex<()>,
    pub(crate) installing: AtomicBool,
    /// 本次运行中是否已经完整校验过已安装的文件
    pub(crate) verified: AtomicBool,
    /// 会话代号：退出房间时加一，旧的后台任务看到代号变化就退出
    gen: AtomicU64,
    /// 只访问虚拟网络内的地址：不走系统代理，超时要短
    pub(crate) http: reqwest::Client,
}

impl Manager {
    pub fn new() -> anyhow::Result<Self> {
        let http = reqwest::Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(5))
            .build()
            .context("创建联机 HTTP 客户端失败")?;
        Ok(Self {
            inner: Mutex::new(Inner {
                phase: Phase::Idle,
                session: None,
                members: Vec::new(),
                self_ip: None,
                world: None,
                world_seen: None,
                host_online: false,
                host_fails: 0,
                forward: None,
                cli_fails: 0,
                helper: None,
                tasks: Vec::new(),
                forward_tasks: Vec::new(),
            }),
            op_lock: tokio::sync::Mutex::new(()),
            installing: AtomicBool::new(false),
            verified: AtomicBool::new(false),
            gen: AtomicU64::new(0),
            http,
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn alive(&self, gen: u64) -> bool {
        self.gen.load(Ordering::SeqCst) == gen
    }

    pub fn in_session(&self) -> bool {
        let g = self.lock();
        g.session.is_some() || g.phase == Phase::Starting
    }

    pub fn view(&self, core: &Core) -> MultiplayerView {
        let installed = easytier::is_installed(&core.paths);
        let source = core.settings().mp_download_source;
        let g = self.lock();
        let (phase, error) = match &g.phase {
            Phase::Idle => ("idle", None),
            Phase::Starting => ("starting", None),
            Phase::Running => ("running", None),
            Phase::Error(e) => ("error", Some(e.clone())),
        };
        let room = g.session.as_ref().map(|s| RoomView {
            role: s.role,
            name: s.name.clone(),
            invite_code: s.invite_code.clone(),
            nickname: s.nickname.clone(),
            self_ip: g.self_ip.clone(),
            host_ip: HOST_IP.to_string(),
            members: g.members.clone(),
            world: g.world.clone(),
            host_online: s.role == Role::Host || g.host_online,
            connect_address: match s.role {
                Role::Guest => g.world.as_ref().map(|w| format!("{HOST_IP}:{}", w.port)),
                Role::Host => None,
            },
            local_port: g.forward.as_ref().map(|f| f.1),
            started_at: s.started_at,
        });
        MultiplayerView {
            installed,
            installing: self.installing.load(Ordering::SeqCst),
            version: easytier::VERSION.to_string(),
            package_size: easytier::PACKAGE_SIZE,
            sources: easytier::source_labels(source),
            install_dir: easytier::bundle_dir(&core.paths).display().to_string(),
            phase: phase.to_string(),
            error,
            room,
            repo_url: easytier::REPO_URL.to_string(),
            license_url: easytier::LICENSE_URL.to_string(),
        }
    }

    pub fn emit(&self, core: &Core) {
        let v = self.view(core);
        let _ = core.app.emit(STATE_EVENT, v);
    }

    // ───────────── 局域网世界（lan.rs 调用）─────────────

    pub(crate) fn set_host_world(&self, core: &Core, gen: u64, world: LanWorld) {
        let changed = {
            let mut g = self.lock();
            if !self.alive(gen) {
                return;
            }
            g.world_seen = Some(Instant::now());
            if g.world.as_ref() != Some(&world) {
                g.world = Some(world);
                true
            } else {
                false
            }
        };
        if changed {
            self.emit(core);
        }
    }

    pub(crate) fn expire_host_world(&self, core: &Core, gen: u64) {
        let changed = {
            let mut g = self.lock();
            if !self.alive(gen) {
                return;
            }
            let expired = g.world_seen.map(|t| t.elapsed() > WORLD_EXPIRE).unwrap_or(false);
            if expired && g.world.is_some() {
                g.world = None;
                g.world_seen = None;
                true
            } else {
                false
            }
        };
        if changed {
            self.emit(core);
        }
    }

    /// 房主的房间信息（返回给房客）
    pub(crate) fn room_info_json(&self) -> String {
        let g = self.lock();
        let (room, host) = match g.session.as_ref() {
            Some(s) => (s.name.clone(), s.nickname.clone()),
            None => (String::new(), String::new()),
        };
        serde_json::json!({
            "app": "PilotLauncher",
            "room": room,
            "host": host,
            "world": g.world,
        })
        .to_string()
    }

    /// 房客：处理一次查询结果（None 表示没连上房主），并按需开始 / 停止转发
    pub(crate) fn apply_guest_poll(&self, core: &Core, gen: u64, result: Option<(Option<LanWorld>, String)>) {
        let mut changed = false;
        let mut start: Option<LanWorld> = None;
        let stop: Vec<JoinHandle<()>> = {
            let mut g = self.lock();
            if !self.alive(gen) {
                return;
            }
            match result {
                Some((world, room)) => {
                    g.host_fails = 0;
                    // 邀请码里不带房间名，以房主告知的为准
                    let room = room.trim().chars().take(invite::ROOM_NAME_MAX).collect::<String>();
                    if !room.is_empty() {
                        if let Some(s) = g.session.as_mut() {
                            if s.name != room {
                                s.name = room;
                                changed = true;
                            }
                        }
                    }
                    if !g.host_online {
                        g.host_online = true;
                        changed = true;
                    }
                    if g.world != world {
                        g.world = world;
                        changed = true;
                    }
                }
                None => {
                    g.host_fails += 1;
                    if g.host_fails >= 3 {
                        if g.host_online {
                            g.host_online = false;
                            changed = true;
                        }
                        if g.world.is_some() {
                            g.world = None;
                            changed = true;
                        }
                    }
                }
            }
            let current = g.forward.as_ref().map(|f| f.0.clone());
            if current != g.world {
                changed = true;
                g.forward = None;
                start = g.world.clone();
                std::mem::take(&mut g.forward_tasks)
            } else {
                Vec::new()
            }
        };
        for t in stop {
            t.abort();
        }
        if let Some(world) = start {
            match lan::start_forward(&world) {
                Ok((port, handles)) => {
                    let mut g = self.lock();
                    if self.alive(gen) && g.world.as_ref() == Some(&world) {
                        g.forward = Some((world, port));
                        g.forward_tasks = handles;
                    } else {
                        drop(g);
                        for t in handles {
                            t.abort();
                        }
                    }
                }
                Err(e) => eprintln!("无法开启局域网转发：{e}"),
            }
        }
        if changed {
            self.emit(core);
        }
    }

    // ───────────── 成员 ─────────────

    fn apply_peers(&self, core: &Core, gen: u64, items: Vec<cli::PeerItem>) {
        let mut members: Vec<Member> = Vec::new();
        let mut self_ip: Option<String> = None;
        for it in items {
            let ip = it.ipv4.trim().to_string();
            // 公共服务器没有虚拟 IP
            if ip.is_empty() {
                continue;
            }
            let local = it.cost == "Local";
            if local {
                self_ip = Some(ip.clone());
            }
            let conn = if local {
                "local"
            } else if it.cost == "p2p" {
                "p2p"
            } else {
                "relay"
            };
            members.push(Member {
                hostname: it.hostname.clone(),
                latency_ms: if local { None } else { it.lat_ms.trim().parse::<f64>().ok() },
                conn: conn.to_string(),
                is_host: ip == HOST_IP,
                is_self: local,
                ip,
            });
        }
        members.sort_by(|a, b| {
            b.is_host
                .cmp(&a.is_host)
                .then(b.is_self.cmp(&a.is_self))
                .then(a.ip.cmp(&b.ip))
        });
        let changed = {
            let mut g = self.lock();
            if !self.alive(gen) {
                return;
            }
            g.cli_fails = 0;
            let changed = g.members != members || g.self_ip != self_ip;
            g.members = members;
            g.self_ip = self_ip;
            changed
        };
        if changed {
            self.emit(core);
        }
    }

    /// 启动器退出时调用（同步）
    pub fn shutdown_blocking(&self, core: &Core) {
        let auto_leave = core.settings().mp_auto_leave;
        self.gen.fetch_add(1, Ordering::SeqCst);
        let (session, helper, tasks) = {
            let mut g = self.lock();
            let mut tasks = std::mem::take(&mut g.tasks);
            tasks.extend(std::mem::take(&mut g.forward_tasks));
            let session = g.session.clone();
            let helper = g.helper.take();
            g.reset_room();
            g.phase = Phase::Idle;
            (session, helper, tasks)
        };
        for t in tasks {
            t.abort();
        }
        let Some(session) = session else {
            return;
        };
        if auto_leave {
            let _ = std::fs::write(&session.stop_file, b"stop");
            if let Some(h) = helper {
                if !h.wait(3000) {
                    h.terminate();
                }
            }
            let _ = std::fs::remove_file(session_file(&core.paths));
        } else {
            // 保留房间：确保托管进程不会因为启动器退出而结束，下次启动时接管
            let _ = std::fs::write(&session.keep_file, b"keep");
        }
    }
}

fn session_file(paths: &Paths) -> PathBuf {
    easytier::run_dir(paths).join("session.json")
}

/// 联机昵称：设置里的昵称，没填时用当前账户名
async fn nickname(core: &Core) -> String {
    let s = core.settings();
    let n: String = s.mp_nickname.trim().chars().filter(|c| !c.is_control()).take(32).collect();
    if !n.is_empty() {
        return n;
    }
    if let Some(id) = s.selected_account {
        let store = core.accounts.lock().await;
        if let Some(a) = store.get(&id) {
            return a.name.clone();
        }
    }
    "玩家".to_string()
}

fn free_port() -> anyhow::Result<u16> {
    let l = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).context("无法分配本地端口")?;
    Ok(l.local_addr()?.port())
}

/// 去掉日志里的终端颜色控制符
fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                while let Some(&n) = chars.peek() {
                    chars.next();
                    if n.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// EasyTier 日志的最后几行（出错时附在提示里）
fn log_tail(path: &std::path::Path, lines: usize) -> String {
    let Ok(bytes) = std::fs::read(path) else {
        return String::new();
    };
    let text = strip_ansi(&String::from_utf8_lossy(&bytes));
    let all: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let start = all.len().saturating_sub(lines);
    all[start..].join("\n")
}

fn with_tail(msg: String, log: &std::path::Path) -> String {
    let tail = log_tail(log, 12);
    if tail.is_empty() {
        msg
    } else {
        format!("{msg}\n\nEasyTier 日志（最后几行）：\n{tail}")
    }
}

#[cfg(windows)]
fn main_hwnd(core: &Core) -> Option<usize> {
    let win = core.main_window()?;
    let h = win.hwnd().ok()?;
    Some(h.0 as usize)
}

#[cfg(not(windows))]
fn main_hwnd(_core: &Core) -> Option<usize> {
    None
}

/// 清掉上一次留下的运行时文件（只在没有会话时调用）
fn clear_run_dir(paths: &Paths) {
    let dir = easytier::run_dir(paths);
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in rd.flatten() {
        if entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

// ───────────────────────── 进入 / 退出房间 ─────────────────────────

/// 房主：创建房间
pub async fn create_room(core: &Arc<Core>, name: &str) -> anyhow::Result<()> {
    let name = invite::clean_room_name(name)?;
    let peers: Vec<String> = core
        .settings()
        .mp_servers
        .iter()
        .filter(|s| s.enabled && invite::valid_peer_url(&s.url))
        .map(|s| s.url.trim().to_string())
        .take(8)
        .collect();
    if peers.is_empty() {
        bail!("没有可用的服务器：请先在 联机 → 服务器 里添加并启用至少一个服务器");
    }
    let inv = invite::Invite::new_room(&name, peers);
    let code = invite::encode(&inv);
    start_session(core, Role::Host, inv, code).await
}

/// 房客：用邀请码加入
pub async fn join_room(core: &Arc<Core>, code: &str) -> anyhow::Result<()> {
    let inv = invite::decode(code)?;
    let code = invite::encode(&inv);
    start_session(core, Role::Guest, inv, code).await
}

async fn start_session(core: &Arc<Core>, role: Role, inv: invite::Invite, code: String) -> anyhow::Result<()> {
    let m = &core.multiplayer;
    let _op = m.op_lock.lock().await;
    if m.lock().session.is_some() {
        bail!("已经在房间里了，请先退出当前房间");
    }
    if m.installing.load(Ordering::SeqCst) {
        bail!("EasyTier 正在安装，请稍候");
    }
    if !easytier::is_installed(&core.paths) {
        bail!("EasyTier 尚未安装，请先安装联机组件");
    }
    if !m.verified.load(Ordering::SeqCst) {
        let paths = core.paths.clone();
        tokio::task::spawn_blocking(move || easytier::verify_installed(&paths))
            .await
            .map_err(|e| anyhow!("校验任务异常：{e}"))??;
        m.verified.store(true, Ordering::SeqCst);
    }
    let nick = nickname(core).await;
    let gen = m.gen.fetch_add(1, Ordering::SeqCst) + 1;
    {
        let mut g = m.lock();
        g.reset_room();
        g.phase = Phase::Starting;
    }
    m.emit(core);
    match launch(core, role, &inv, code, nick, gen).await {
        Ok(()) => Ok(()),
        Err(e) => {
            m.gen.fetch_add(1, Ordering::SeqCst);
            let (helper, stop_file, tasks) = {
                let mut g = m.lock();
                let stop_file = g.session.as_ref().map(|s| s.stop_file.clone());
                let mut tasks = std::mem::take(&mut g.tasks);
                tasks.extend(std::mem::take(&mut g.forward_tasks));
                g.reset_room();
                g.phase = Phase::Error(format!("{e:#}"));
                (g.helper.take(), stop_file, tasks)
            };
            for t in tasks {
                t.abort();
            }
            if let Some(f) = stop_file {
                let _ = std::fs::write(f, b"stop");
            }
            if let Some(h) = helper {
                let _ = tokio::task::spawn_blocking(move || {
                    if !h.wait(3000) {
                        h.terminate();
                    }
                })
                .await;
            }
            let _ = std::fs::remove_file(session_file(&core.paths));
            m.emit(core);
            Err(e)
        }
    }
}

async fn launch(
    core: &Arc<Core>,
    role: Role,
    inv: &invite::Invite,
    code: String,
    nick: String,
    gen: u64,
) -> anyhow::Result<()> {
    let m = &core.multiplayer;
    let paths = &core.paths;
    let run_dir = easytier::run_dir(paths);
    std::fs::create_dir_all(&run_dir).context("无法创建联机运行目录")?;
    clear_run_dir(paths);

    let id = uuid::Uuid::new_v4().simple().to_string();
    let spec_file = run_dir.join(format!("launch-{id}.json"));
    let stop_file = run_dir.join(format!("stop-{id}"));
    let keep_file = run_dir.join(format!("keep-{id}"));
    let log_file = run_dir.join(format!("easytier-{id}.log"));
    let rpc_port = free_port()?;

    // 参数以 v2.6.4 源码 easytier/src/core.rs 的命令行定义为准
    let mut args: Vec<String> = vec![
        "--network-name".into(),
        inv.network_name.clone(),
        "--network-secret".into(),
        inv.network_secret.clone(),
    ];
    for p in &inv.peers {
        args.push("--peers".into());
        args.push(p.clone());
    }
    match role {
        Role::Host => {
            args.push("--ipv4".into());
            args.push(HOST_CIDR.into());
        }
        Role::Guest => {
            args.push("--dhcp".into());
            args.push("true".into());
        }
    }
    args.extend([
        "--hostname".to_string(),
        nick.clone(),
        "--instance-name".to_string(),
        "PilotLauncher".to_string(),
        "--rpc-portal".to_string(),
        format!("127.0.0.1:{rpc_port}"),
    ]);

    if !core.settings().mp_auto_leave {
        let _ = std::fs::write(&keep_file, b"keep");
    }
    let spec = elevate::LaunchSpec {
        core: easytier::core_path(paths),
        args,
        cwd: easytier::bundle_dir(paths),
        parent_pid: std::process::id(),
        stop_file: stop_file.clone(),
        keep_file: keep_file.clone(),
        log_file: log_file.clone(),
    };
    write_json_atomic(&spec_file, &spec)?;

    let session = Session {
        role,
        name: inv.room.clone(),
        invite_code: code,
        nickname: nick,
        peers: inv.peers.clone(),
        rpc_port,
        stop_file,
        keep_file,
        log_file: log_file.clone(),
        started_at: now_ms(),
    };
    // 先记下会话（出错时据此写停止标记），界面上仍显示“正在进入房间”
    m.lock().session = Some(session.clone());

    let owner = main_hwnd(core);
    let spec_path = spec_file.clone();
    let helper = tokio::task::spawn_blocking(move || elevate::launch_helper(&spec_path, owner))
        .await
        .map_err(|e| anyhow!("启动任务异常：{e}"))??;
    m.lock().helper = Some(helper);

    // 等待 RPC 可用
    let deadline = Instant::now() + START_TIMEOUT;
    let items = loop {
        let exited = m.lock().helper.as_ref().and_then(|h| h.exit_code());
        if let Some(code) = exited {
            let reason = std::fs::read_to_string(elevate::error_file(&spec_file)).unwrap_or_default();
            let msg = if reason.trim().is_empty() {
                format!("EasyTier 启动后立即退出了（退出码 {code}）。可能被安全软件拦截，或虚拟网卡驱动加载失败")
            } else {
                format!("EasyTier 启动失败：{}", reason.trim())
            };
            bail!("{}", with_tail(msg, &log_file));
        }
        if let Ok(items) = cli::peer_list(paths, rpc_port).await {
            break items;
        }
        if Instant::now() > deadline {
            bail!("{}", with_tail("等待 EasyTier 启动超时（30 秒）".to_string(), &log_file));
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    };

    let _ = write_json_atomic(&session_file(paths), &session);
    m.lock().phase = Phase::Running;
    m.apply_peers(core, gen, items);
    start_tasks(core, role, gen);
    m.emit(core);
    Ok(())
}

fn start_tasks(core: &Arc<Core>, role: Role, gen: u64) {
    let mut handles: Vec<JoinHandle<()>> = Vec::new();
    let c = core.clone();
    handles.push(tauri::async_runtime::spawn(status_loop(c, gen)));
    match role {
        Role::Host => {
            handles.push(tauri::async_runtime::spawn(lan::host_listener(core.clone(), gen)));
            handles.push(tauri::async_runtime::spawn(lan::info_server(core.clone(), gen)));
        }
        Role::Guest => {
            handles.push(tauri::async_runtime::spawn(lan::guest_poller(core.clone(), gen)));
        }
    }
    let stale = {
        let mut g = core.multiplayer.lock();
        if core.multiplayer.alive(gen) {
            g.tasks.extend(handles);
            Vec::new()
        } else {
            handles
        }
    };
    for t in stale {
        t.abort();
    }
}

/// 每 2 秒检查一次托管进程并刷新成员
async fn status_loop(core: Arc<Core>, gen: u64) {
    let m = &core.multiplayer;
    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        if !m.alive(gen) {
            return;
        }
        let (port, exited, log_file) = {
            let g = m.lock();
            let Some(s) = g.session.as_ref() else {
                return;
            };
            (s.rpc_port, g.helper.as_ref().and_then(|h| h.exit_code()), s.log_file.clone())
        };
        if let Some(code) = exited {
            let msg = with_tail(format!("EasyTier 意外退出了（退出码 {code}），已离开房间"), &log_file);
            fail_session(&core, gen, msg);
            return;
        }
        match cli::peer_list(&core.paths, port).await {
            Ok(items) => m.apply_peers(&core, gen, items),
            Err(_) => {
                let give_up = {
                    let mut g = m.lock();
                    g.cli_fails += 1;
                    g.cli_fails >= MAX_CLI_FAILS
                };
                if give_up {
                    let msg = with_tail("EasyTier 没有响应，可能已经退出，已离开房间".to_string(), &log_file);
                    fail_session(&core, gen, msg);
                    return;
                }
            }
        }
    }
}

/// 会话异常结束：停掉后台任务、写停止标记，显示错误
fn fail_session(core: &Arc<Core>, gen: u64, msg: String) {
    let m = &core.multiplayer;
    let (session, tasks) = {
        let mut g = m.lock();
        if !m.alive(gen) {
            return;
        }
        m.gen.fetch_add(1, Ordering::SeqCst);
        let mut tasks = std::mem::take(&mut g.tasks);
        tasks.extend(std::mem::take(&mut g.forward_tasks));
        let session = g.session.clone();
        g.helper = None;
        g.reset_room();
        g.phase = Phase::Error(msg);
        (session, tasks)
    };
    if let Some(s) = session {
        let _ = std::fs::write(&s.stop_file, b"stop");
    }
    let _ = std::fs::remove_file(session_file(&core.paths));
    m.emit(core);
    // 最后再取消任务（可能包含当前任务本身）
    for t in tasks {
        t.abort();
    }
}

/// 退出房间（也用于清除错误提示）
pub async fn leave(core: &Arc<Core>) -> anyhow::Result<()> {
    let m = &core.multiplayer;
    let _op = m.op_lock.lock().await;
    m.gen.fetch_add(1, Ordering::SeqCst);
    let (session, helper, tasks) = {
        let mut g = m.lock();
        let mut tasks = std::mem::take(&mut g.tasks);
        tasks.extend(std::mem::take(&mut g.forward_tasks));
        let session = g.session.clone();
        let helper = g.helper.take();
        g.reset_room();
        g.phase = Phase::Idle;
        (session, helper, tasks)
    };
    for t in tasks {
        t.abort();
    }
    m.emit(core);
    if let Some(s) = session {
        let _ = std::fs::write(&s.stop_file, b"stop");
        match helper {
            Some(h) => {
                let _ = tokio::task::spawn_blocking(move || {
                    if !h.wait(5000) {
                        h.terminate();
                    }
                })
                .await;
            }
            None => {
                // 接管的会话没有进程句柄：等到 RPC 不再响应
                for _ in 0..12 {
                    if cli::peer_list(&core.paths, s.rpc_port).await.is_err() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
            }
        }
    }
    let _ = std::fs::remove_file(session_file(&core.paths));
    Ok(())
}

/// “关闭启动器时自动退出房间”变化时，同步托管进程的保留标记
pub fn sync_keep_flag(core: &Core) {
    let auto_leave = core.settings().mp_auto_leave;
    let g = core.multiplayer.lock();
    // 接管的会话（没有进程句柄）原启动器已经退出，保留标记不能去掉，退出时改为直接写停止标记
    if g.helper.is_none() {
        return;
    }
    if let Some(s) = g.session.as_ref() {
        if auto_leave {
            let _ = std::fs::remove_file(&s.keep_file);
        } else {
            let _ = std::fs::write(&s.keep_file, b"keep");
        }
    }
}

/// 启动时：如果上次关闭启动器时没有退出房间，接管仍在运行的 EasyTier
pub fn restore(core: &Arc<Core>) {
    let file = session_file(&core.paths);
    if !file.is_file() {
        return;
    }
    let core = core.clone();
    tauri::async_runtime::spawn(async move {
        let Ok(session) = read_json::<Session>(&file) else {
            let _ = std::fs::remove_file(&file);
            return;
        };
        let items = match cli::peer_list(&core.paths, session.rpc_port).await {
            Ok(items) => items,
            Err(_) => {
                let _ = std::fs::remove_file(&file);
                return;
            }
        };
        let m = &core.multiplayer;
        let _op = m.op_lock.lock().await;
        let gen = {
            let mut g = m.lock();
            if g.session.is_some() || g.phase == Phase::Starting {
                return;
            }
            let gen = m.gen.fetch_add(1, Ordering::SeqCst) + 1;
            g.reset_room();
            g.session = Some(session.clone());
            g.phase = Phase::Running;
            gen
        };
        m.apply_peers(&core, gen, items);
        start_tasks(&core, session.role, gen);
        m.emit(&core);
    });
}

// ───────────────────────── 服务器延迟 ─────────────────────────

/// TCP 连接耗时（毫秒）；UDP 类协议无法这样检测，返回 None
async fn tcp_latency(url: &str) -> Option<u32> {
    let u = reqwest::Url::parse(url.trim()).ok()?;
    if !["tcp", "ws", "wss"].contains(&u.scheme()) {
        return None;
    }
    let host = u.host_str()?.trim_matches(|c: char| c == '[' || c == ']').to_string();
    let port = u.port().unwrap_or(match u.scheme() {
        "ws" => 80,
        "wss" => 443,
        _ => 11010,
    });
    let resolved = tokio::time::timeout(Duration::from_secs(3), tokio::net::lookup_host((host.as_str(), port)))
        .await
        .ok()?
        .ok()?;
    let addrs: Vec<std::net::SocketAddr> = resolved.collect();
    let addr = addrs.iter().find(|a| a.is_ipv4()).or(addrs.first()).copied()?;
    let start = Instant::now();
    tokio::time::timeout(Duration::from_secs(3), tokio::net::TcpStream::connect(addr))
        .await
        .ok()?
        .ok()?;
    Some(start.elapsed().as_millis().min(u32::MAX as u128) as u32)
}

pub async fn test_servers(urls: Vec<String>) -> Vec<Option<u32>> {
    let futs = urls.into_iter().map(|u| async move { tcp_latency(&u).await });
    futures_util::future::join_all(futs).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ansi() {
        assert_eq!(strip_ansi("\u{1b}[32mINFO\u{1b}[0m ok"), "INFO ok");
    }
}
