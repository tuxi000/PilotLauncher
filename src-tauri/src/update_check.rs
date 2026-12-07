//! 更新检查：请求 GitHub Releases API，只做提示，不自动下载安装。
//!
//! 走项目已有的 `core.http`（`download::build_client` 生成，带 UA 与超时配置）。公开仓库的公开接口，
//! 不需要认证 token；GitHub 对匿名请求有限流（403/429），这里安静失败，调用方按“自动检查”还是
//! “手动点击检查更新”决定是否把错误展示给用户（见 `commands::check_for_update` 与前端 `SettingsPage.vue`）。

use anyhow::{anyhow, bail};
use serde::{Deserialize, Serialize};

use crate::state::Core;

/// 固定指向项目自己的仓库；仓库改名/迁移时只需要改这一处。
const RELEASES_API: &str = "https://api.github.com/repos/tuxi000/PilotLauncher/releases/latest";

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub html_url: String,
    /// Release 的发布说明（Markdown），前端复用资源详情页已有的 markdown 渲染
    pub body: String,
}

/// 极简的语义化版本号比较，只处理 `x.y.z` 这种形式（可以有 `v` 前缀、`-beta` 等后缀，后缀直接忽略）。
/// 不引入 semver crate：段数不一致时缺的按 0 补齐；非数字字符会被截断到第一个非数字处再解析。
/// 返回 true 表示 a 比 b 新。
pub fn version_gt(a: &str, b: &str) -> bool {
    fn parts(v: &str) -> Vec<u64> {
        v.trim()
            .trim_start_matches(['v', 'V'])
            .split(['.', '-', '+'])
            .map(|seg| seg.chars().take_while(|c| c.is_ascii_digit()).collect::<String>())
            .map(|seg| seg.parse::<u64>().unwrap_or(0))
            .collect()
    }
    let (pa, pb) = (parts(a), parts(b));
    for i in 0..pa.len().max(pb.len()) {
        let x = pa.get(i).copied().unwrap_or(0);
        let y = pb.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

/// 请求 GitHub 最新 release 并与当前版本比较。
/// 403 / 429（限流）或任何网络错误都原样返回 Err，由调用方决定是“安静跳过”还是“提示用户重试”。
pub async fn check(core: &Core) -> anyhow::Result<UpdateInfo> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let resp = core
        .http
        .get(RELEASES_API)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .await
        .map_err(|e| anyhow!("请求 GitHub 失败：{e}"))?;
    let status = resp.status();
    if status.as_u16() == 403 || status.as_u16() == 429 {
        bail!("GitHub API 限流（HTTP {status}）");
    }
    if !status.is_success() {
        bail!("GitHub API 返回 HTTP {status}");
    }
    let rel: GhRelease = resp.json().await.map_err(|e| anyhow!("解析更新信息失败：{e}"))?;
    if rel.draft || rel.prerelease {
        bail!("最新 release 是草稿或预发布版本，跳过本次检查");
    }
    let latest = rel.tag_name.trim_start_matches(['v', 'V']).to_string();
    let has_update = version_gt(&latest, &current);
    Ok(UpdateInfo {
        current_version: current,
        latest_version: latest,
        has_update,
        html_url: rel.html_url,
        body: rel.body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(version_gt("0.3.0", "0.2.0"));
        assert!(!version_gt("0.2.0", "0.2.0"));
        assert!(version_gt("0.2.1", "0.2.0"));
        assert!(!version_gt("0.2.0", "0.2.1"));
        assert!(version_gt("1.0.0", "0.9.9"));
        assert!(version_gt("v0.3.0", "0.2.9"));
        assert!(!version_gt("0.3.0-beta", "0.3.0"));
        assert!(version_gt("0.3", "0.2.9"));
    }
}
