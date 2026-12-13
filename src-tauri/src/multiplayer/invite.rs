//! 邀请码。
//!
//! **v2（当前）**：`PL-` + 分组的 Base32（Crockford 字母表，不区分大小写、不含易混的 I/L/O/U），
//! 例如 `PL-8F3K-2M9Q-...`。内容是一段紧凑的二进制：
//!   `[版本=2][10 字节随机种子][服务器列表][SHA-256 前 2 字节校验]`
//! - 网络名和密码都由随机种子派生（SHA-256），不用把两串长字符分别写进邀请码；
//! - 服务器列表里，内置的公共节点只占 1 个字节（见 KNOWN_PEERS，只能往后追加，不能改顺序）；
//!   自定义服务器写成 [协议+标志][长度][地址]，默认端口 11010 省略；
//! - 房间名不放进邀请码：房客连上后从房主的房间信息服务（`/pilot/room`）读取。
//! 只用内置节点时邀请码是 `PL-` 加 24 个字符。
//!
//! **v1（旧版，只读兼容）**：`PL-` + base64url 编码的 [ JSON + 校验 ]，JSON 以 `{"` 开头，
//! 编码后总是以 `eyJ` 开头，据此区分。
//!
//! 允许邀请码夹在一段文字中间（例如直接粘贴整条聊天消息）。

use anyhow::{anyhow, bail};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const PREFIX: &str = "PL-";
const VERSION_V1: u32 = 1;
const VERSION_V2: u8 = 2;
/// 房间名最长字符数
pub const ROOM_NAME_MAX: usize = 32;
const MAX_PEERS: usize = 8;
const SEED_LEN: usize = 10;
/// 房客在读到房主的房间名之前显示的名字
pub const GUEST_PLACEHOLDER_NAME: &str = "联机房间";

/// 内置服务器表：邀请码里只写下标。**只能往后追加**，否则旧邀请码会指向错误的服务器。
const KNOWN_PEERS: &[&str] = &["tcp://et-hk.clickor.click:11010"];
const SCHEMES: &[&str] = &["tcp", "udp", "ws", "wss", "quic", "wg"];
const DEFAULT_PORT_SUFFIX: &str = ":11010";
/// 服务器条目首字节：最高位 = 内置节点（低 7 位是下标）；否则低 4 位是协议，0x40 = 省略了默认端口
const FLAG_KNOWN: u8 = 0x80;
const FLAG_DEFAULT_PORT: u8 = 0x40;

const B32: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Invite {
    #[serde(rename = "v")]
    pub version: u32,
    #[serde(rename = "r")]
    pub room: String,
    #[serde(rename = "n")]
    pub network_name: String,
    #[serde(rename = "s")]
    pub network_secret: String,
    #[serde(rename = "p")]
    pub peers: Vec<String>,
    /// v2 的随机种子（网络名和密码由它派生）
    #[serde(skip)]
    pub seed: Option<Vec<u8>>,
}

fn derive(seed: &[u8]) -> (String, String) {
    let mut h = Sha256::new();
    h.update(b"PL2-name");
    h.update(seed);
    let name = hex::encode(h.finalize());
    let mut h = Sha256::new();
    h.update(b"PL2-secret");
    h.update(seed);
    let secret = hex::encode(h.finalize());
    (format!("pilot-{}", &name[..16]), secret[..40].to_string())
}

impl Invite {
    /// 新房间：随机种子派生网络名和密码
    pub fn new_room(room: &str, peers: Vec<String>) -> Self {
        let mut seed = uuid::Uuid::new_v4().as_bytes().to_vec();
        seed.truncate(SEED_LEN);
        let (network_name, network_secret) = derive(&seed);
        Self {
            version: VERSION_V2 as u32,
            room: room.to_string(),
            network_name,
            network_secret,
            peers,
            seed: Some(seed),
        }
    }
}

/// 允许的服务器协议（EasyTier 的 peer URL）
pub fn valid_peer_url(url: &str) -> bool {
    let url = url.trim();
    if url.is_empty() || url.len() > 200 || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    SCHEMES.contains(&scheme) && !rest.is_empty()
}

pub fn clean_room_name(input: &str) -> anyhow::Result<String> {
    let name: String = input.trim().chars().filter(|c| !c.is_control()).collect();
    if name.is_empty() {
        bail!("请填写房间名");
    }
    if name.chars().count() > ROOM_NAME_MAX {
        bail!("房间名不能超过 {ROOM_NAME_MAX} 个字");
    }
    Ok(name)
}

// ───────────── Base32 ─────────────

fn b32_encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut buf: u32 = 0;
    let mut bits = 0;
    for &b in bytes {
        buf = (buf << 8) | b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(B32[((buf >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(B32[((buf << (5 - bits)) & 31) as usize] as char);
    }
    out
}

fn b32_value(c: char) -> Option<u32> {
    let c = match c.to_ascii_uppercase() {
        'O' => '0',
        'I' | 'L' => '1',
        x => x,
    };
    B32.iter().position(|&x| x as char == c).map(|i| i as u32)
}

fn b32_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf: u32 = 0;
    let mut bits = 0;
    for c in s.chars() {
        if c == '-' {
            continue;
        }
        buf = (buf << 5) | b32_value(c)?;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

/// 每 4 个字符一组，用 `-` 连接
fn group(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    chars.chunks(4).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join("-")
}

// ───────────── 编码 / 解码 ─────────────

fn encode_peer(url: &str, out: &mut Vec<u8>) {
    if let Some(i) = KNOWN_PEERS.iter().position(|k| *k == url) {
        out.push(FLAG_KNOWN | i as u8);
        return;
    }
    let (scheme, rest) = url.split_once("://").unwrap_or(("tcp", url));
    let mut head = SCHEMES.iter().position(|s| *s == scheme).unwrap_or(0) as u8;
    let mut rest = rest;
    if let Some(r) = rest.strip_suffix(DEFAULT_PORT_SUFFIX) {
        head |= FLAG_DEFAULT_PORT;
        rest = r;
    }
    let bytes = rest.as_bytes();
    let len = bytes.len().min(255);
    out.push(head);
    out.push(len as u8);
    out.extend_from_slice(&bytes[..len]);
}

pub fn encode(inv: &Invite) -> String {
    match inv.seed.as_deref() {
        Some(seed) => {
            let mut bytes = vec![VERSION_V2];
            bytes.extend_from_slice(seed);
            let peers = &inv.peers[..inv.peers.len().min(MAX_PEERS)];
            bytes.push(peers.len() as u8);
            for p in peers {
                encode_peer(p, &mut bytes);
            }
            let digest = Sha256::digest(&bytes);
            bytes.extend_from_slice(&digest[..2]);
            format!("{PREFIX}{}", group(&b32_encode(&bytes)))
        }
        // 没有种子（旧版房间恢复）：沿用 v1 格式
        None => {
            let mut bytes = serde_json::to_vec(inv).unwrap_or_default();
            let digest = Sha256::digest(&bytes);
            bytes.extend_from_slice(&digest[..2]);
            format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes))
        }
    }
}

/// 从一段文字里找出邀请码（不含 PL- 前缀的部分）
pub fn extract(input: &str) -> Option<&str> {
    let start = input.find(PREFIX)? + PREFIX.len();
    let rest = &input[start..];
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .unwrap_or(rest.len());
    let body = rest[..end].trim_end_matches('-');
    if body.is_empty() {
        None
    } else {
        Some(body)
    }
}

fn is_v1(body: &str) -> bool {
    body.starts_with("eyJ")
}

/// 规范化：返回统一的 `PL-xxxx` 形式（用于收藏、比较）
pub fn normalize(input: &str) -> Option<String> {
    let body = extract(input)?;
    if is_v1(body) {
        return Some(format!("{PREFIX}{body}"));
    }
    let mut clean = String::new();
    for c in body.chars().filter(|c| *c != '-') {
        let v = b32_value(c)?;
        clean.push(B32[v as usize] as char);
    }
    Some(format!("{PREFIX}{}", group(&clean)))
}

fn bad() -> anyhow::Error {
    anyhow!("邀请码不完整或有错字，请让房主重新复制一次")
}

fn decode_v2(body: &str) -> anyhow::Result<Invite> {
    let raw = b32_decode(body).ok_or_else(bad)?;
    if raw.len() < 1 + SEED_LEN + 1 + 2 {
        return Err(bad());
    }
    let (data, sum) = raw.split_at(raw.len() - 2);
    if &Sha256::digest(data)[..2] != sum {
        bail!("邀请码校验失败：可能复制时漏了或多了字符，请让房主重新复制一次");
    }
    if data[0] != VERSION_V2 {
        bail!("这个邀请码来自不同版本的 PilotLauncher，请双方都更新到最新版本");
    }
    let seed = data[1..1 + SEED_LEN].to_vec();
    let mut i = 1 + SEED_LEN;
    let count = *data.get(i).ok_or_else(bad)? as usize;
    i += 1;
    let mut peers = Vec::new();
    for _ in 0..count {
        let head = *data.get(i).ok_or_else(bad)?;
        i += 1;
        if head & FLAG_KNOWN != 0 {
            let idx = (head & !FLAG_KNOWN) as usize;
            let url = KNOWN_PEERS
                .get(idx)
                .ok_or_else(|| anyhow!("邀请码里的服务器需要更新版本的 PilotLauncher 才能识别，请更新后再试"))?;
            peers.push(url.to_string());
            continue;
        }
        let scheme = SCHEMES.get((head & 0x0f) as usize).ok_or_else(bad)?;
        let len = *data.get(i).ok_or_else(bad)? as usize;
        i += 1;
        let rest = data.get(i..i + len).ok_or_else(bad)?;
        i += len;
        let rest = std::str::from_utf8(rest).map_err(|_| bad())?;
        let port = if head & FLAG_DEFAULT_PORT != 0 { DEFAULT_PORT_SUFFIX } else { "" };
        peers.push(format!("{scheme}://{rest}{port}"));
    }
    if i != data.len() {
        return Err(bad());
    }
    if peers.is_empty() || peers.len() > MAX_PEERS || !peers.iter().all(|p| valid_peer_url(p)) {
        bail!("邀请码里的服务器地址无效");
    }
    let (network_name, network_secret) = derive(&seed);
    Ok(Invite {
        version: VERSION_V2 as u32,
        room: GUEST_PLACEHOLDER_NAME.to_string(),
        network_name,
        network_secret,
        peers,
        seed: Some(seed),
    })
}

fn decode_v1(body: &str) -> anyhow::Result<Invite> {
    let raw = URL_SAFE_NO_PAD.decode(body.as_bytes()).map_err(|_| bad())?;
    if raw.len() < 8 {
        return Err(bad());
    }
    let (json, sum) = raw.split_at(raw.len() - 2);
    if &Sha256::digest(json)[..2] != sum {
        bail!("邀请码校验失败：可能复制时漏了或多了字符，请让房主重新复制一次");
    }
    let inv: Invite = serde_json::from_slice(json).map_err(|_| anyhow!("邀请码内容无法识别"))?;
    if inv.version != VERSION_V1 {
        bail!("这个邀请码来自不同版本的 PilotLauncher，请双方都更新到最新版本");
    }
    if inv.network_name.trim().is_empty() || inv.network_secret.trim().is_empty() {
        bail!("邀请码内容不完整");
    }
    if inv.peers.is_empty() || inv.peers.len() > MAX_PEERS || !inv.peers.iter().all(|p| valid_peer_url(p)) {
        bail!("邀请码里的服务器地址无效");
    }
    clean_room_name(&inv.room)?;
    Ok(inv)
}

pub fn decode(input: &str) -> anyhow::Result<Invite> {
    let body = extract(input).ok_or_else(|| anyhow!("没有找到邀请码（邀请码以 PL- 开头）"))?;
    if is_v1(body) {
        decode_v1(body)
    } else {
        decode_v2(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same_network(a: &Invite, b: &Invite) {
        assert_eq!(a.network_name, b.network_name);
        assert_eq!(a.network_secret, b.network_secret);
        assert_eq!(a.peers, b.peers);
    }

    #[test]
    fn short_with_known_peer() {
        let inv = Invite::new_room("我的房间", vec![KNOWN_PEERS[0].into()]);
        let code = encode(&inv);
        // PL- + 24 个字符 + 5 个分隔符
        assert_eq!(code.len(), PREFIX.len() + 24 + 5);
        same_network(&decode(&code).unwrap(), &inv);
        // 夹在聊天消息里、小写、去掉分隔符都能识别
        same_network(&decode(&format!("来玩：{code} 快点")).unwrap(), &inv);
        let lower = format!("{PREFIX}{}", code[PREFIX.len()..].to_lowercase());
        same_network(&decode(&lower).unwrap(), &inv);
        same_network(&decode(&code.replace('-', "").replacen("PL", "PL-", 1)).unwrap(), &inv);
        assert_eq!(normalize(&lower).unwrap(), code);
    }

    #[test]
    fn custom_peers() {
        let peers = vec![
            "tcp://example.com:11010".to_string(),
            "udp://1.2.3.4:22020".to_string(),
            "wss://a.b/c".to_string(),
        ];
        let inv = Invite::new_room("room", peers);
        same_network(&decode(&encode(&inv)).unwrap(), &inv);
    }

    #[test]
    fn detects_typo() {
        let inv = Invite::new_room("room", vec![KNOWN_PEERS[0].into()]);
        let code = encode(&inv);
        let mut chars: Vec<char> = code.chars().collect();
        let i = PREFIX.len() + 2;
        chars[i] = if chars[i] == 'A' { 'B' } else { 'A' };
        let bad: String = chars.into_iter().collect();
        assert!(decode(&bad).is_err());
        assert!(decode(&code[..code.len() - 3]).is_err());
    }

    #[test]
    fn v1_still_decodes() {
        let inv = Invite {
            version: VERSION_V1,
            room: "旧房间".into(),
            network_name: "pilot-0123456789abcdef".into(),
            network_secret: "s".repeat(40),
            peers: vec!["tcp://example.com:11010".into()],
            seed: None,
        };
        let code = encode(&inv);
        assert!(code.starts_with("PL-eyJ"));
        assert_eq!(decode(&code).unwrap(), inv);
    }

    #[test]
    fn peer_urls() {
        assert!(valid_peer_url("tcp://1.2.3.4:11010"));
        assert!(valid_peer_url("wss://a.b/c"));
        assert!(!valid_peer_url("http://a.b"));
        assert!(!valid_peer_url("tcp://"));
    }
}
