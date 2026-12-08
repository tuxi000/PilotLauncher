//! 邀请码：`PL-` + base64url（无填充）编码的 [ JSON 内容 + SHA-256 前 2 字节校验 ]。
//!
//! JSON 内容：`{"v":1,"r":房间名,"n":network-name,"s":network-secret,"p":[服务器地址…]}`。
//! 房客粘贴邀请码即可加入，不需要自己配置服务器。校验位用来识别复制时漏字、多字、改字。
//! 允许邀请码夹在一段文字中间（例如直接粘贴整条聊天消息）。

use anyhow::{anyhow, bail};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const PREFIX: &str = "PL-";
const VERSION: u32 = 1;
/// 房间名最长字符数
pub const ROOM_NAME_MAX: usize = 32;
const MAX_PEERS: usize = 8;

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
}

impl Invite {
    /// 新房间：随机生成网络名和密码
    pub fn new_room(room: &str, peers: Vec<String>) -> Self {
        let name = uuid::Uuid::new_v4().simple().to_string();
        let secret = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        Self {
            version: VERSION,
            room: room.to_string(),
            network_name: format!("pilot-{}", &name[..16]),
            network_secret: secret[..40].to_string(),
            peers,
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
    ["tcp", "udp", "ws", "wss", "quic", "wg"].contains(&scheme) && !rest.is_empty()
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

pub fn encode(inv: &Invite) -> String {
    let mut bytes = serde_json::to_vec(inv).unwrap_or_default();
    let digest = Sha256::digest(&bytes);
    bytes.extend_from_slice(&digest[..2]);
    format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes))
}

/// 从一段文字里找出邀请码（不含 PL- 前缀的部分）
pub fn extract(input: &str) -> Option<&str> {
    let start = input.find(PREFIX)? + PREFIX.len();
    let rest = &input[start..];
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .unwrap_or(rest.len());
    if end == 0 {
        None
    } else {
        Some(&rest[..end])
    }
}

/// 规范化：返回 `PL-xxxx` 形式（用于收藏、比较）
pub fn normalize(input: &str) -> Option<String> {
    extract(input).map(|body| format!("{PREFIX}{body}"))
}

pub fn decode(input: &str) -> anyhow::Result<Invite> {
    let body = extract(input).ok_or_else(|| anyhow!("没有找到邀请码（邀请码以 PL- 开头）"))?;
    let raw = URL_SAFE_NO_PAD
        .decode(body.as_bytes())
        .map_err(|_| anyhow!("邀请码不完整或含有错误的字符，请让房主重新复制一次"))?;
    if raw.len() < 8 {
        bail!("邀请码不完整，请让房主重新复制一次");
    }
    let (json, sum) = raw.split_at(raw.len() - 2);
    let digest = Sha256::digest(json);
    if &digest[..2] != sum {
        bail!("邀请码校验失败：可能复制时漏了或多了字符，请让房主重新复制一次");
    }
    let inv: Invite = serde_json::from_slice(json).map_err(|_| anyhow!("邀请码内容无法识别"))?;
    if inv.version != VERSION {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let inv = Invite::new_room("我的房间", vec!["tcp://example.com:11010".into()]);
        let code = encode(&inv);
        assert!(code.starts_with(PREFIX));
        assert_eq!(decode(&code).unwrap(), inv);
        // 夹在聊天消息里
        assert_eq!(decode(&format!("来玩：{code} 快点")).unwrap(), inv);
    }

    #[test]
    fn detects_typo() {
        let inv = Invite::new_room("room", vec!["tcp://example.com:11010".into()]);
        let code = encode(&inv);
        let mut chars: Vec<char> = code.chars().collect();
        let i = chars.len() / 2;
        chars[i] = if chars[i] == 'A' { 'B' } else { 'A' };
        let bad: String = chars.into_iter().collect();
        assert!(decode(&bad).is_err());
        assert!(decode(&code[..code.len() - 3]).is_err());
    }

    #[test]
    fn peer_urls() {
        assert!(valid_peer_url("tcp://1.2.3.4:11010"));
        assert!(valid_peer_url("wss://a.b/c"));
        assert!(!valid_peer_url("http://a.b"));
        assert!(!valid_peer_url("tcp://"));
    }
}
