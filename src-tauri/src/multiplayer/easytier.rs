//! EasyTier 官方程序：固定版本、下载、校验与解压。
//!
//! 版本与哈希来自 GitHub Releases API（`/repos/EasyTier/EasyTier/releases/latest`，v2.6.4，2026-05-12 发布）
//! 的 `digest` 字段，并已人工下载核对：GitHub 与 Gitee（EasyTier 组织在 Gitee 上的同名仓库）两处的
//! `easytier-windows-x86_64-v2.6.4.zip` 逐字节相同。包内各文件的大小与 SHA-256 由解压后实测得到。
//!
//! 安装位置：`<数据目录>/easytier/<版本>/`。文件原样写出，**不做任何修改**（LGPL-3.0）。
//! 包里的 easytier-web / easytier-web-embed（自建 Web 控制台用）不需要，不解压。

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use anyhow::{anyhow, bail, Context};
use sha2::{Digest, Sha256};

use crate::download::{download_all, DownloadItem, DownloadOptions, Verify};
use crate::paths::Paths;
use crate::settings::MpDownloadSource;
use crate::state::Core;
use crate::tasks::{spawn_task, TaskHandle};

pub const VERSION: &str = "2.6.4";
pub const PACKAGE_NAME: &str = "easytier-windows-x86_64-v2.6.4.zip";
/// 安装包大小（字节）
pub const PACKAGE_SIZE: u64 = 32_657_720;
pub const PACKAGE_SHA256: &str = "27af91e270e554709b048bd32327fefd2dfce5062ae1e8701af7550c6f525f84";
/// 压缩包里所有文件都在这个文件夹下
const ZIP_PREFIX: &str = "easytier-windows-x86_64/";

pub const CORE_EXE: &str = "easytier-core.exe";
pub const CLI_EXE: &str = "easytier-cli.exe";
/// easytier-core.exe 的 SHA-256（提权辅助进程启动前会再核对一次）
pub const CORE_SHA256: &str = "da7eb2d24b5416f3d3407636949e964a0750e3f9dc53a828cb6799a57ead445d";

pub struct BundleFile {
    pub name: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

/// 需要解压的文件（逐个校验 SHA-256）
pub const FILES: &[BundleFile] = &[
    BundleFile {
        name: CORE_EXE,
        size: 24_395_776,
        sha256: CORE_SHA256,
    },
    BundleFile {
        name: CLI_EXE,
        size: 9_973_248,
        sha256: "d8783e851e944b44a9b71b39fd02f227ec0a2a82b3165c55ead5dd32dcde53a1",
    },
    BundleFile {
        name: "wintun.dll",
        size: 427_552,
        sha256: "e5da8447dc2c320edc0fc52fa01885c103de8c118481f683643cacc3220dafce",
    },
    BundleFile {
        name: "Packet.dll",
        size: 220_032,
        sha256: "c7c03a87eac7243ccbe331554624b18803010b740e311fc8cfddb573096eacac",
    },
    BundleFile {
        name: "WinDivert64.sys",
        size: 94_144,
        sha256: "8da085332782708d8767bcace5327a6ec7283c17cfb85e40b03cd2323a90ddc2",
    },
];

pub const GITHUB_URL: &str =
    "https://github.com/EasyTier/EasyTier/releases/download/v2.6.4/easytier-windows-x86_64-v2.6.4.zip";
pub const GITEE_URL: &str =
    "https://gitee.com/EasyTier/EasyTier/releases/download/v2.6.4/easytier-windows-x86_64-v2.6.4.zip";

pub const REPO_URL: &str = "https://github.com/EasyTier/EasyTier";
pub const LICENSE_URL: &str = "https://github.com/EasyTier/EasyTier/blob/main/LICENSE";

/// 按联机设置里的下载源生成 (名称, 地址) 列表，失败时自动换下一个
pub fn sources(source: MpDownloadSource) -> Vec<(String, String)> {
    let github = ("GitHub".to_string(), GITHUB_URL.to_string());
    let gitee = ("Gitee".to_string(), GITEE_URL.to_string());
    match source {
        MpDownloadSource::GithubFirst => vec![github, gitee],
        MpDownloadSource::GiteeFirst => vec![gitee, github],
    }
}

pub fn source_labels(source: MpDownloadSource) -> Vec<String> {
    sources(source).into_iter().map(|(label, _)| label).collect()
}

pub fn root_dir(paths: &Paths) -> PathBuf {
    paths.easytier_dir()
}

pub fn bundle_dir(paths: &Paths) -> PathBuf {
    root_dir(paths).join(VERSION)
}

/// 运行时文件（启动参数、日志、停止标记、会话记录）
pub fn run_dir(paths: &Paths) -> PathBuf {
    root_dir(paths).join("run")
}

pub fn core_path(paths: &Paths) -> PathBuf {
    bundle_dir(paths).join(CORE_EXE)
}

pub fn cli_path(paths: &Paths) -> PathBuf {
    bundle_dir(paths).join(CLI_EXE)
}

/// 快速检查：文件都在且大小正确（进入房间前会再做一次完整的 SHA-256 校验）
pub fn is_installed(paths: &Paths) -> bool {
    let dir = bundle_dir(paths);
    FILES.iter().all(|f| {
        std::fs::metadata(dir.join(f.name))
            .map(|m| m.is_file() && m.len() == f.size)
            .unwrap_or(false)
    })
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// 完整校验已安装的文件（阻塞，约 35 MB）
pub fn verify_installed(paths: &Paths) -> anyhow::Result<()> {
    let dir = bundle_dir(paths);
    for f in FILES {
        let bytes = std::fs::read(dir.join(f.name)).with_context(|| format!("无法读取 EasyTier 文件 {}", f.name))?;
        if !sha256_hex(&bytes).eq_ignore_ascii_case(f.sha256) {
            bail!("EasyTier 文件 {} 校验失败（可能已损坏或被修改），请在联机 → 设置里重新安装", f.name);
        }
    }
    Ok(())
}

/// 开始安装，返回任务 id
pub fn start_install(core: &Arc<Core>) -> anyhow::Result<String> {
    if core.multiplayer.in_session() {
        bail!("请先退出房间，再重新安装 EasyTier");
    }
    if core.multiplayer.installing.swap(true, Ordering::SeqCst) {
        bail!("EasyTier 正在安装中");
    }
    let task = core.tasks.create(format!("安装联机组件 EasyTier {VERSION}"), "easytier");
    let id = task.id.clone();
    core.multiplayer.emit(core);
    let core2 = core.clone();
    spawn_task(task, move |task| async move {
        let result = install(&core2, &task).await;
        core2.multiplayer.installing.store(false, Ordering::SeqCst);
        core2.multiplayer.verified.store(false, Ordering::SeqCst);
        core2.multiplayer.emit(&core2);
        result
    });
    Ok(id)
}

async fn install(core: &Arc<Core>, task: &Arc<TaskHandle>) -> anyhow::Result<()> {
    let settings = core.settings();
    let archive = core.paths.cache_dir().join(PACKAGE_NAME);
    let labels = source_labels(settings.mp_download_source);
    task.set_stage(
        1,
        2,
        format!("下载 EasyTier {VERSION}（{}）", labels.join(" → ")),
        1,
        PACKAGE_SIZE,
    );
    // 之前留下的同名缓存：大小对但内容不对时删掉重下
    if archive.is_file() && !archive_ok(&archive).await {
        let _ = tokio::fs::remove_file(&archive).await;
    }
    let item = DownloadItem {
        urls: sources(settings.mp_download_source).into_iter().map(|(_, url)| url).collect(),
        path: archive.clone(),
        sha1: None,
        size: Some(PACKAGE_SIZE),
    };
    let opts = DownloadOptions {
        concurrency: 1,
        retries: settings.retries,
        verify: Verify::Full,
    };
    if let Err(e) = download_all(&core.http, vec![item], opts, task).await {
        if task.is_cancelled() {
            return Err(e);
        }
        bail!(
            "{e:#}\n下载 EasyTier 失败。可以在 联机 → 设置 里切换下载源后重试，\n也可以手动从 {} 下载 {PACKAGE_NAME} 放到 {} 后再点安装",
            GITHUB_URL,
            core.paths.cache_dir().display()
        );
    }
    if !archive_ok(&archive).await {
        let _ = tokio::fs::remove_file(&archive).await;
        bail!("安装包 SHA-256 校验失败（文件损坏或下载源返回了错误的内容），请重试或在 联机 → 设置 里切换下载源");
    }

    if task.is_cancelled() {
        bail!("任务已取消");
    }
    task.set_stage(2, 2, "校验并解压 EasyTier", 0, 0);
    let paths = core.paths.clone();
    let archive2 = archive.clone();
    tokio::task::spawn_blocking(move || extract(&paths, &archive2))
        .await
        .map_err(|e| anyhow!("解压任务异常：{e}"))??;
    let _ = tokio::fs::remove_file(&archive).await;
    cleanup_old_versions(&core.paths);
    Ok(())
}

/// 整个安装包的大小与 SHA-256 都要一致
async fn archive_ok(path: &Path) -> bool {
    let p = path.to_path_buf();
    tokio::task::spawn_blocking(move || -> bool {
        match std::fs::read(&p) {
            Ok(bytes) => (bytes.len() as u64) == PACKAGE_SIZE && sha256_hex(&bytes).eq_ignore_ascii_case(PACKAGE_SHA256),
            Err(_) => false,
        }
    })
    .await
    .unwrap_or(false)
}

/// 逐个取出需要的文件并校验，写到临时目录
fn write_files(zip: &mut zip::ZipArchive<std::fs::File>, tmp: &Path) -> anyhow::Result<()> {
    for f in FILES {
        let name = format!("{ZIP_PREFIX}{}", f.name);
        let mut entry = zip
            .by_name(&name)
            .map_err(|_| anyhow!("安装包中缺少 {}", f.name))?;
        let mut body: Vec<u8> = Vec::with_capacity(f.size as usize);
        entry
            .read_to_end(&mut body)
            .with_context(|| format!("解压 {} 失败", f.name))?;
        if (body.len() as u64) != f.size || !sha256_hex(&body).eq_ignore_ascii_case(f.sha256) {
            bail!("{} 的 SHA-256 校验失败", f.name);
        }
        std::fs::write(tmp.join(f.name), &body).with_context(|| format!("写入 {} 失败", f.name))?;
    }
    Ok(())
}

/// 解压到临时目录并逐个校验，全部通过后再替换正式目录
fn extract(paths: &Paths, archive: &Path) -> anyhow::Result<()> {
    let file = std::fs::File::open(archive).context("读取安装包失败")?;
    let mut zip = zip::ZipArchive::new(file).context("安装包已损坏（不是有效的 zip 文件）")?;

    let root = root_dir(paths);
    std::fs::create_dir_all(&root)?;
    let tmp = root.join(format!(".install-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&tmp)?;
    if let Err(e) = write_files(&mut zip, &tmp) {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(e);
    }

    let target = bundle_dir(paths);
    if target.exists() {
        let old = root.join(format!(".old-{}", uuid::Uuid::new_v4().simple()));
        if let Err(e) = std::fs::rename(&target, &old) {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(anyhow!("无法替换旧的 EasyTier 文件（可能仍在运行，请先退出房间）：{e}"));
        }
        let _ = std::fs::remove_dir_all(&old);
    }
    std::fs::rename(&tmp, &target).with_context(|| format!("无法写入 {}", target.display()))?;
    Ok(())
}

/// 旧版本目录或安装残留（当前版本与 run/ 以外、名字以数字开头或是 .old- / .install- 的目录）
pub fn is_stale_dir_name(name: &str) -> bool {
    if name == VERSION || name == "run" {
        return false;
    }
    let looks_like_version = name.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false);
    looks_like_version || name.starts_with(".old-") || name.starts_with(".install-")
}

/// 删除旧版本目录和残留的临时目录
fn cleanup_old_versions(paths: &Paths) {
    let Ok(dir) = std::fs::read_dir(root_dir(paths)) else {
        return;
    };
    for entry in dir.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        if is_dir && is_stale_dir_name(&name) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_names() {
        assert!(!is_stale_dir_name(VERSION));
        assert!(!is_stale_dir_name("run"));
        assert!(is_stale_dir_name("2.5.0"));
        assert!(is_stale_dir_name(".install-abc"));
        assert!(!is_stale_dir_name("notes"));
    }
}
