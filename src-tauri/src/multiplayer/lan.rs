//! 局域网世界：房主侧发现与告知，房客侧广播与端口转发。
//!
//! Minecraft “对局域网开放”后，每 1.5 秒向组播地址 224.0.2.60:4445 发送一条
//! `[MOTD]世界描述[/MOTD][AD]端口[/AD]`。客户端的多人游戏列表收到后，把**数据包的来源 IP** 和 AD 里的端口
//! 拼成服务器地址（AD 里只能写端口，写 IP 会被拼坏）。所以：
//! - 房主：启动器在本机监听这个组播，只接受本机发出的公告，得到世界描述和端口；
//!   再在房主的虚拟 IP 上开一个很小的 HTTP 服务（固定端口），返回房间名和当前的局域网世界。
//! - 房客：启动器每 2 秒向房主虚拟 IP 查询一次；有世界时在本机开一个 TCP 端口，转发到 `房主虚拟IP:端口`，
//!   并每 1.5 秒在本机发同样格式的公告（AD 写本地转发端口）。公告的来源 IP 是本机地址，
//!   游戏会连到本机的转发端口，从而连上房主的世界。转发端口只接受本机发起的连接。

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::{LanWorld, HOST_IPV4, INFO_PORT};
use crate::state::Core;

pub const MC_GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 2, 60);
pub const MC_PORT: u16 = 4445;

fn between<'a>(s: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let i = s.find(start)? + start.len();
    let j = s[i..].find(end)? + i;
    Some(&s[i..j])
}

/// 解析局域网公告
pub fn parse_announcement(text: &str) -> Option<LanWorld> {
    let motd = between(text, "[MOTD]", "[/MOTD]")?;
    let ad = between(text, "[AD]", "[/AD]")?;
    let port: u16 = ad.trim().parse().ok()?;
    if port == 0 {
        return None;
    }
    Some(LanWorld {
        motd: motd.to_string(),
        port,
    })
}

/// 是否为本机地址（能绑定到这个地址说明它属于本机的某块网卡）
pub fn is_local_ip(ip: IpAddr) -> bool {
    ip.is_loopback() || std::net::UdpSocket::bind(SocketAddr::new(ip, 0)).is_ok()
}

// ───────────────────────── 房主：发现局域网世界 ─────────────────────────

fn bind_multicast() -> std::io::Result<tokio::net::UdpSocket> {
    use socket2::{Domain, Protocol, SockAddr, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    // 游戏的多人游戏页面也会监听 4445，需要端口复用
    s.set_reuse_address(true)?;
    let addr: SockAddr = SocketAddr::from((Ipv4Addr::UNSPECIFIED, MC_PORT)).into();
    s.bind(&addr)?;
    s.join_multicast_v4(&MC_GROUP, &Ipv4Addr::UNSPECIFIED)?;
    s.set_nonblocking(true)?;
    let std_sock: std::net::UdpSocket = s.into();
    tokio::net::UdpSocket::from_std(std_sock)
}

/// 监听本机的局域网公告（房主）
pub async fn host_listener(core: Arc<Core>, gen: u64) {
    let m = &core.multiplayer;
    let sock = loop {
        if !m.alive(gen) {
            return;
        }
        match bind_multicast() {
            Ok(s) => break s,
            Err(e) => {
                eprintln!("监听局域网公告失败（稍后重试）：{e}");
                tokio::time::sleep(Duration::from_secs(3)).await;
            }
        }
    };
    // 虚拟网卡就绪后再在它上面加入一次组播（默认网卡选到虚拟网卡时也能收到）
    let mut joined_vip = false;
    let mut buf = [0u8; 2048];
    loop {
        if !m.alive(gen) {
            return;
        }
        if !joined_vip {
            joined_vip = sock.join_multicast_v4(MC_GROUP, HOST_IPV4).is_ok();
        }
        match tokio::time::timeout(Duration::from_secs(1), sock.recv_from(&mut buf)).await {
            Ok(Ok((n, from))) => {
                if is_local_ip(from.ip()) {
                    let text = String::from_utf8_lossy(&buf[..n]).to_string();
                    if let Some(world) = parse_announcement(&text) {
                        m.set_host_world(&core, gen, world);
                    }
                }
            }
            Ok(Err(_)) => tokio::time::sleep(Duration::from_millis(500)).await,
            Err(_) => {}
        }
        m.expire_host_world(&core, gen);
    }
}

// ───────────────────────── 房主：房间信息服务 ─────────────────────────

/// 在房主虚拟 IP 上提供 `GET /pilot/room`，返回房间名与当前局域网世界
pub async fn info_server(core: Arc<Core>, gen: u64) {
    let m = &core.multiplayer;
    let addr = SocketAddr::from((HOST_IPV4, INFO_PORT));
    // 虚拟网卡拿到地址需要一点时间
    let listener = loop {
        if !m.alive(gen) {
            return;
        }
        match tokio::net::TcpListener::bind(addr).await {
            Ok(l) => break l,
            Err(_) => tokio::time::sleep(Duration::from_secs(1)).await,
        }
    };
    loop {
        if !m.alive(gen) {
            return;
        }
        let accepted = tokio::time::timeout(Duration::from_secs(1), listener.accept()).await;
        let Ok(Ok((stream, _))) = accepted else {
            continue;
        };
        let body = m.room_info_json();
        tauri::async_runtime::spawn(async move {
            let _ = serve_info(stream, body).await;
        });
    }
}

async fn serve_info(mut stream: tokio::net::TcpStream, body: String) -> std::io::Result<()> {
    let mut buf = vec![0u8; 2048];
    let mut n = 0usize;
    let read = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let r = stream.read(&mut buf[n..]).await?;
            if r == 0 {
                break;
            }
            n += r;
            if n >= buf.len() || buf[..n].windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }
        }
        Ok::<(), std::io::Error>(())
    })
    .await;
    if read.is_err() {
        return Ok(());
    }
    let head = String::from_utf8_lossy(&buf[..n]).to_string();
    let (status, body) = if head.starts_with("GET /pilot/room") {
        ("200 OK", body)
    } else {
        ("404 Not Found", "{}".to_string())
    };
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(resp.as_bytes()).await?;
    let _ = stream.shutdown().await;
    Ok(())
}

// ───────────────────────── 房客：查询房主 ─────────────────────────

#[derive(Deserialize)]
struct HostInfo {
    #[serde(default)]
    world: Option<LanWorld>,
    /// 房间名（邀请码里不带房间名，房客从这里读取）
    #[serde(default)]
    room: String,
}

/// 每 2 秒向房主查询一次房间信息
pub async fn guest_poller(core: Arc<Core>, gen: u64) {
    let m = &core.multiplayer;
    let url = format!("http://{HOST_IPV4}:{INFO_PORT}/pilot/room");
    loop {
        if !m.alive(gen) {
            return;
        }
        let result: Option<(Option<LanWorld>, String)> = match m.http.get(&url).timeout(Duration::from_secs(3)).send().await {
            Ok(resp) if resp.status().is_success() => resp.json::<HostInfo>().await.ok().map(|info| (info.world, info.room)),
            _ => None,
        };
        m.apply_guest_poll(&core, gen, result);
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

// ───────────────────────── 房客：转发与公告 ─────────────────────────

/// 优先使用与房主相同的端口，被占用时随机
fn bind_forward(port: u16) -> std::io::Result<std::net::TcpListener> {
    std::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, port))
        .or_else(|_| std::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)))
}

/// 开始转发并广播，返回本地端口与后台任务
pub fn start_forward(world: &LanWorld) -> std::io::Result<(u16, Vec<tauri::async_runtime::JoinHandle<()>>)> {
    let std_listener = bind_forward(world.port)?;
    std_listener.set_nonblocking(true)?;
    let local_port = std_listener.local_addr()?.port();
    let listener = tokio::net::TcpListener::from_std(std_listener)?;
    let target = SocketAddr::from((HOST_IPV4, world.port));
    let motd = world.motd.clone();
    let forward = tauri::async_runtime::spawn(forward_loop(listener, target));
    let announce = tauri::async_runtime::spawn(announce_loop(motd, local_port));
    Ok((local_port, vec![forward, announce]))
}

async fn forward_loop(listener: tokio::net::TcpListener, target: SocketAddr) {
    loop {
        match listener.accept().await {
            Ok((mut inbound, peer)) => {
                if !is_local_ip(peer.ip()) {
                    continue;
                }
                tauri::async_runtime::spawn(async move {
                    let connected = tokio::time::timeout(Duration::from_secs(8), tokio::net::TcpStream::connect(target)).await;
                    if let Ok(Ok(mut outbound)) = connected {
                        let _ = inbound.set_nodelay(true);
                        let _ = outbound.set_nodelay(true);
                        let _ = tokio::io::copy_bidirectional(&mut inbound, &mut outbound).await;
                    }
                });
            }
            Err(_) => tokio::time::sleep(Duration::from_millis(200)).await,
        }
    }
}

async fn announce_loop(motd: String, local_port: u16) {
    let sock = match std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("无法发送局域网公告：{e}");
            return;
        }
    };
    let _ = sock.set_multicast_ttl_v4(1);
    let _ = sock.set_multicast_loop_v4(true);
    let msg = format!("[MOTD]{motd}[/MOTD][AD]{local_port}[/AD]");
    loop {
        let _ = sock.send_to(msg.as_bytes(), (MC_GROUP, MC_PORT));
        tokio::time::sleep(Duration::from_millis(1500)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn announcement() {
        let w = parse_announcement("[MOTD]Steve - 新的世界[/MOTD][AD]51234[/AD]").unwrap();
        assert_eq!(w.motd, "Steve - 新的世界");
        assert_eq!(w.port, 51234);
        assert!(parse_announcement("[MOTD]x[/MOTD][AD]abc[/AD]").is_none());
        assert!(parse_announcement("hello").is_none());
    }
}
