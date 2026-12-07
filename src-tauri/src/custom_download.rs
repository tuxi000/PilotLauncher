//! “更多”页里的自定义直链下载：把任意 http(s) 直链下载到某个实例的 mods / resourcepacks /
//! shaderpacks / 某个存档 / config 目录，复用现有下载器（`download::download_all`）和任务机制
//! （`tasks::TaskHandle`），进度照常显示在“下载 → 任务”卡片里。
//!
//! 安全检查：
//! - 只接受 http(s) 直链
//! - 文件名经过 `community::safe_file_name` 清洗（拒绝路径穿越、非法字符）
//! - 下载完成后比较实际扩展名和目标文件夹的“期望扩展名”（mods 期望 .jar，resourcepacks /
//!   shaderpacks 期望 .zip），不一致时只通过 `custom-download-warning` 事件提示一句话，
//!   不阻止下载、不删除已下载的文件——用户可能确实知道自己在做什么。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::bail;
use serde::{Deserialize, Serialize};
use tauri::Emitter;

use crate::community::safe_file_name;
use crate::download::{self, DownloadItem, DownloadOptions, Verify};
use crate::state::Core;
use crate::tasks::spawn_task;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CustomTargetKind {
    Mods,
    Resourcepacks,
    Shaderpacks,
    /// 某个存档文件夹本身（saves/<存档>/），不是 datapacks 子目录
    Save,
    Config,
}

impl CustomTargetKind {
    /// 目标文件夹“期望”的扩展名（小写，不含点）；空数组表示不做类型检查
    fn expected_exts(&self) -> &'static [&'static str] {
        match self {
            CustomTargetKind::Mods => &["jar"],
            CustomTargetKind::Resourcepacks => &["zip"],
            CustomTargetKind::Shaderpacks => &["zip"],
            CustomTargetKind::Save | CustomTargetKind::Config => &[],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CustomDownloadTarget {
    pub kind: CustomTargetKind,
    /// kind = Save 时必填：存档文件夹名
    #[serde(default)]
    pub save: Option<String>,
}

fn target_dir(instance_dir: &Path, target: &CustomDownloadTarget) -> anyhow::Result<PathBuf> {
    Ok(match target.kind {
        CustomTargetKind::Mods => instance_dir.join("mods"),
        CustomTargetKind::Resourcepacks => instance_dir.join("resourcepacks"),
        CustomTargetKind::Shaderpacks => instance_dir.join("shaderpacks"),
        CustomTargetKind::Config => instance_dir.join("config"),
        CustomTargetKind::Save => {
            let save = target.save.as_deref().unwrap_or("").trim();
            if save.is_empty() || save.contains(['/', '\\']) || save.contains("..") {
                bail!("请先选择一个存档");
            }
            instance_dir.join("saves").join(save)
        }
    })
}

/// 把百分号编码还原成普通字符；解析失败的字节原样保留，不会崩溃。
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// 从 URL 猜一个文件名：去掉查询串/锚点，取最后一段再做百分号解码
fn name_from_url(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let last = path.rsplit('/').find(|s| !s.is_empty()).unwrap_or("download");
    percent_decode(last)
}

/// 解析 `Content-Disposition` 响应头里的文件名（`filename="x.jar"` 或 `filename*=UTF-8''x.jar`）
fn filename_from_content_disposition(v: &str) -> Option<String> {
    for part in v.split(';') {
        let part = part.trim();
        if let Some(rest) = part.strip_prefix("filename*=") {
            let rest = rest.trim_start_matches("UTF-8''").trim_start_matches("utf-8''");
            return Some(percent_decode(rest.trim_matches('"')));
        }
        if let Some(rest) = part.strip_prefix("filename=") {
            let name = rest.trim_matches('"').trim();
            if !name.is_empty() {
                return Some(name.to_string());
            }
        }
    }
    None
}

/// 发起自定义下载，立即返回任务 id；进度和最终结果都走现有的任务机制。
pub async fn start(
    core: &Arc<Core>,
    instance: String,
    url: String,
    target: CustomDownloadTarget,
    filename_override: Option<String>,
) -> anyhow::Result<String> {
    let url = url.trim().to_string();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        bail!("只支持 http(s) 直链");
    }
    let instance_dir = core.game_dirs().instance_dir(&instance);
    if !instance_dir.is_dir() {
        bail!("实例不存在：{instance}");
    }
    let dir = target_dir(&instance_dir, &target)?;
    std::fs::create_dir_all(&dir)?;

    // 用 HEAD 读一下 Content-Disposition / Content-Length；请求失败完全不影响后续下载，只是没有这些提示信息
    let mut guessed = filename_override.filter(|s| !s.trim().is_empty());
    let mut size: Option<u64> = None;
    if let Ok(resp) = core.http.head(url.as_str()).send().await {
        if guessed.is_none() {
            if let Some(cd) = resp.headers().get("content-disposition").and_then(|v| v.to_str().ok()) {
                guessed = filename_from_content_disposition(cd);
            }
        }
        size = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok());
    }
    let fallback = name_from_url(&url);
    let filename = safe_file_name(guessed.as_deref().unwrap_or(fallback.as_str()))?;
    let path = dir.join(&filename);

    let item = DownloadItem { urls: vec![url], path, sha1: None, size };
    let retries = core.settings().retries;
    let opts = DownloadOptions { concurrency: 1, retries, verify: Verify::Quick };

    let task = core.tasks.create(format!("下载 {filename}"), "custom_download");
    let task_id = task.id.clone();
    let core2 = core.clone();
    let expect = target.kind.expected_exts();
    let filename2 = filename.clone();
    spawn_task(task.clone(), move |t| async move {
        t.set_stage(0, 1, "下载中", 1, size.unwrap_or(0));
        download::download_all(&core2.http, vec![item], opts, &t).await?;
        if !expect.is_empty() {
            let ext = Path::new(&filename2)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !expect.contains(&ext.as_str()) {
                let want: Vec<String> = expect.iter().map(|e| format!(".{e}")).collect();
                let message =
                    format!("{filename2} 的扩展名和目标文件夹通常用的类型（{}）不一致，已按你的选择下载完成，请自行确认", want.join(" / "));
                let _ = core2.app.emit("custom-download-warning", serde_json::json!({
                    "taskId": t.id.clone(),
                    "message": message,
                }));
            }
        }
        Ok(())
    });
    Ok(task_id)
}
