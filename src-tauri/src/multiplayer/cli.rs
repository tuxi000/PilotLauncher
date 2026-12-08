//! 通过官方 easytier-cli 查询节点信息。
//!
//! 命令：`easytier-cli -p 127.0.0.1:<RPC 端口> -o json peer list`（参数以 v2.6.4 源码 `easytier/src/easytier-cli.rs` 为准）。
//! 只有一个网络实例时输出一个 JSON 数组，每项字段：
//! `cidr, ipv4, hostname, cost, lat_ms, loss_rate, rx_bytes, tx_bytes, tunnel_proto, nat_type, id, version`。
//! 本机那一项的 cost 为 `Local`；其余为 `p2p`（直连）或 `relay(n)`（经 n 跳中继）。
//! 公共服务器没有虚拟 IP（ipv4 为空，hostname 以 `PublicServer_` 开头）。
//! 有多个实例时输出 `[{instance_id, instance_name, result: [...]}]`，这里两种都兼容。

use std::process::Stdio;
use std::time::Duration;

use anyhow::{anyhow, bail};
use serde::Deserialize;

use super::easytier;
use crate::paths::Paths;

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct PeerItem {
    pub ipv4: String,
    pub hostname: String,
    pub cost: String,
    pub lat_ms: String,
    pub tunnel_proto: String,
    pub nat_type: String,
    pub id: String,
}

pub async fn peer_list(paths: &Paths, rpc_port: u16) -> anyhow::Result<Vec<PeerItem>> {
    let exe = easytier::cli_path(paths);
    let mut cmd = tokio::process::Command::new(&exe);
    cmd.arg("-p")
        .arg(format!("127.0.0.1:{rpc_port}"))
        .arg("-o")
        .arg("json")
        .arg("peer")
        .arg("list")
        .current_dir(easytier::bundle_dir(paths))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        // CREATE_NO_WINDOW
        cmd.creation_flags(0x0800_0000);
    }
    let out = tokio::time::timeout(Duration::from_secs(6), cmd.output())
        .await
        .map_err(|_| anyhow!("easytier-cli 没有响应"))??;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!("easytier-cli 查询失败：{}", err.trim());
    }
    parse_peer_list(&out.stdout)
}

pub fn parse_peer_list(bytes: &[u8]) -> anyhow::Result<Vec<PeerItem>> {
    let text = String::from_utf8_lossy(bytes);
    let start = text.find('[').ok_or_else(|| anyhow!("easytier-cli 输出格式不正确"))?;
    let v: serde_json::Value = serde_json::from_str(&text[start..])?;
    let arr = v.as_array().ok_or_else(|| anyhow!("easytier-cli 输出格式不正确"))?;
    let mut out: Vec<PeerItem> = Vec::new();
    for x in arr {
        if let Some(inner) = x.get("result").and_then(|r| r.as_array()) {
            for y in inner {
                if let Ok(p) = serde_json::from_value::<PeerItem>(y.clone()) {
                    out.push(p);
                }
            }
        } else if let Ok(p) = serde_json::from_value::<PeerItem>(x.clone()) {
            out.push(p);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_single_instance() {
        let json = br#"[
          {"cidr":"10.218.118.1/24","ipv4":"10.218.118.1","hostname":"Steve","cost":"Local","lat_ms":"-","loss_rate":"-",
           "rx_bytes":"-","tx_bytes":"-","tunnel_proto":"-","nat_type":"FullCone","id":"1","version":"2.6.4"},
          {"cidr":"","ipv4":"","hostname":"PublicServer_a","cost":"p2p","lat_ms":"30.10","loss_rate":"0.0%",
           "rx_bytes":"1 kB","tx_bytes":"1 kB","tunnel_proto":"tcp","nat_type":"Unknown","id":"2","version":"2.6.4"},
          {"cidr":"10.218.118.2/24","ipv4":"10.218.118.2","hostname":"Alex","cost":"relay(2)","lat_ms":"80.00","loss_rate":"0.0%",
           "rx_bytes":"1 kB","tx_bytes":"1 kB","tunnel_proto":"","nat_type":"Symmetric","id":"3","version":"2.6.4"}
        ]"#;
        let items = parse_peer_list(json).unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].cost, "Local");
        assert_eq!(items[2].hostname, "Alex");
    }

    #[test]
    fn parse_multi_instance() {
        let json = br#"[{"instance_id":"x","instance_name":"a","result":[{"ipv4":"10.0.0.1","hostname":"h","cost":"Local"}]}]"#;
        let items = parse_peer_list(json).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].ipv4, "10.0.0.1");
    }
}
