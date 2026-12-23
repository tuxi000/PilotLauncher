//! 多线程下载器：并发、重试、多源回退、SHA-1 校验、进度上报。

pub mod source;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context};
use futures_util::StreamExt;
use sha1::{Digest, Sha1};
use tokio::io::{AsyncSeekExt, AsyncWriteExt};

use crate::tasks::TaskHandle;
use crate::util::file_sha1;

/// 龟速切换：某个候选地址连续这么久的平均速度低于阈值，就放弃它换下一个地址
/// （前提是还有别的地址可以换——如果已经是最后一个候选，不会提前放弃，宁可耐心等）。
/// 这针对的是"镜像没有彻底断线、只是卡得像蜗牛爬"的情况：原来只有完全收不到数据
/// 30 秒才会判定失败，慢而不断的连接会被一直耐心等着，体感上就是"选了镜像还是很慢"。
const SLOW_CHECK_INTERVAL: Duration = Duration::from_secs(5);
const SLOW_MIN_BYTES_PER_SEC: f64 = 200.0 * 1024.0;

/// 分片并行下载的启用阈值：只有已知大小且超过这个值的文件才会尝试分片
/// （整合包里的大文件、光影包、资源包之类），小文件直接走原来的单流下载，
/// 没必要为了几百 KB、几 MB 的文件多开几条连接。
const RANGE_SPLIT_MIN_SIZE: u64 = 16 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct DownloadItem {
    /// 按优先级排列的候选地址
    pub urls: Vec<String>,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verify {
    /// 只检查存在与大小（启动前快速检查）
    Quick,
    /// 同时校验 SHA-1（安装 / 修复）
    Full,
}

#[derive(Clone, Copy, Debug)]
pub struct DownloadOptions {
    pub concurrency: usize,
    pub retries: u32,
    pub verify: Verify,
}

pub fn build_client() -> anyhow::Result<reqwest::Client> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("PilotLauncher/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .pool_max_idle_per_host(64)
        .build()
        .context("创建 HTTP 客户端失败")?;
    Ok(client)
}

/// 检查本地文件是否已经完整
pub async fn is_valid(item: &DownloadItem, verify: Verify) -> bool {
    let meta = match tokio::fs::metadata(&item.path).await {
        Ok(m) if m.is_file() => m,
        _ => return false,
    };
    if let Some(size) = item.size {
        if size > 0 && meta.len() != size {
            return false;
        }
    }
    if verify == Verify::Full {
        if let Some(expected) = &item.sha1 {
            return match file_sha1(&item.path).await {
                Ok(actual) => actual.eq_ignore_ascii_case(expected),
                Err(_) => false,
            };
        }
    }
    true
}

/// 过滤出需要下载的文件（不发起网络请求）
pub async fn filter_missing(items: Vec<DownloadItem>, verify: Verify) -> Vec<DownloadItem> {
    let mut out = Vec::new();
    for item in items {
        if !is_valid(&item, verify).await {
            out.push(item);
        }
    }
    out
}

fn dedupe(items: Vec<DownloadItem>) -> Vec<DownloadItem> {
    let mut seen = HashSet::new();
    items
        .into_iter()
        .filter(|i| seen.insert(i.path.to_string_lossy().to_lowercase()))
        .collect()
}

pub fn total_size(items: &[DownloadItem]) -> u64 {
    items.iter().map(|i| i.size.unwrap_or(0)).sum()
}

/// 并发下载全部文件。任何一个文件最终失败都会返回错误（其余文件仍会尽量下完）。
pub async fn download_all(
    client: &reqwest::Client,
    items: Vec<DownloadItem>,
    opts: DownloadOptions,
    task: &Arc<TaskHandle>,
) -> anyhow::Result<()> {
    let items = dedupe(items);
    let results: Vec<Result<(), String>> = futures_util::stream::iter(items.into_iter())
        .map(|item| {
            let client = client.clone();
            let task = task.clone();
            async move { process_item(&client, item, opts, &task).await }
        })
        .buffer_unordered(opts.concurrency.max(1))
        .collect()
        .await;

    if task.is_cancelled() {
        bail!("任务已取消");
    }
    let failures: Vec<String> = results.into_iter().filter_map(|r| r.err()).collect();
    if !failures.is_empty() {
        let preview: Vec<&str> = failures.iter().take(5).map(|s| s.as_str()).collect();
        bail!(
            "{} 个文件下载失败：\n{}{}",
            failures.len(),
            preview.join("\n"),
            if failures.len() > 5 { "\n……" } else { "" }
        );
    }
    Ok(())
}

async fn process_item(
    client: &reqwest::Client,
    item: DownloadItem,
    opts: DownloadOptions,
    task: &Arc<TaskHandle>,
) -> Result<(), String> {
    if task.is_cancelled() {
        return Err("已取消".into());
    }
    let size = item.size.unwrap_or(0);
    if is_valid(&item, opts.verify).await {
        task.add_progress(1, size);
        return Ok(());
    }
    if item.urls.is_empty() {
        return Err(format!("{}：没有可用的下载地址", item.path.display()));
    }
    let mut last_err = String::new();
    for attempt in 0..=opts.retries {
        let last_idx = item.urls.len().saturating_sub(1);
        for (idx, url) in item.urls.iter().enumerate() {
            let has_fallback = idx < last_idx;
            let mut counted = 0u64;
            match fetch_to_file(client, url, &item, task, &mut counted, has_fallback).await {
                Ok(()) => {
                    // 服务器未提供大小时，以实际下载量为准
                    if size > 0 && counted != size {
                        task.sub_bytes(counted);
                        task.add_bytes(size);
                    }
                    task.add_progress(1, 0);
                    return Ok(());
                }
                Err(e) => {
                    task.sub_bytes(counted);
                    last_err = format!("{url} → {e:#}");
                    if task.is_cancelled() {
                        return Err("已取消".into());
                    }
                }
            }
        }
        if attempt < opts.retries {
            tokio::time::sleep(Duration::from_millis(400 * (attempt as u64 + 1))).await;
        }
    }
    Err(format!("{}：{}", item.path.display(), last_err))
}

fn part_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(".part");
    PathBuf::from(s)
}

async fn fetch_to_file(
    client: &reqwest::Client,
    url: &str,
    item: &DownloadItem,
    task: &TaskHandle,
    counted: &mut u64,
    has_fallback: bool,
) -> anyhow::Result<()> {
    if let Some(parent) = item.path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let part = part_path(&item.path);
    let result = fetch_body_to_file(client, url, item, &part, task, counted, has_fallback).await;
    let digest = match result {
        Ok(d) => d,
        Err(e) => {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(e);
        }
    };
    if let Some(size) = item.size {
        if size > 0 && *counted != size {
            let _ = tokio::fs::remove_file(&part).await;
            bail!("文件大小不符（期望 {size}，实际 {}）", *counted);
        }
    }
    if let Some(expected) = &item.sha1 {
        if !digest.eq_ignore_ascii_case(expected) {
            let _ = tokio::fs::remove_file(&part).await;
            bail!("SHA-1 校验失败");
        }
    }
    if tokio::fs::metadata(&item.path).await.is_ok() {
        let _ = tokio::fs::remove_file(&item.path).await;
    }
    tokio::fs::rename(&part, &item.path)
        .await
        .with_context(|| format!("无法写入 {}", item.path.display()))?;
    Ok(())
}

/// 根据是否满足分片条件，决定走分片并行下载还是原来的单流下载。
/// 只负责把数据下到 `.part` 文件并返回整个文件的 SHA-1，文件大小/哈希校验、
/// 落盘改名等收尾逻辑仍然统一在 `fetch_to_file` 里做，不在这里重复。
async fn fetch_body_to_file(
    client: &reqwest::Client,
    url: &str,
    item: &DownloadItem,
    part: &Path,
    task: &TaskHandle,
    counted: &mut u64,
    has_fallback: bool,
) -> anyhow::Result<String> {
    if let Some(size) = item.size {
        if size > 0 && size >= RANGE_SPLIT_MIN_SIZE {
            if probe_range_supported(client, url).await {
                // 探测已经确认这个地址支持 Range，分片下载本身若失败就不再退回
                // 单流重试同一个地址——交给外层 process_item 的重试/换地址逻辑接管。
                return download_ranged_to_file(client, url, part, size, task, counted).await;
            }
            // 探测请求失败，或服务器没有返回 206（忽略了 Range / 报错），
            // 说明这个地址不支持分片，老老实实退回单流下载。
        }
    }
    stream_to_file(client, url, part, task, counted, has_fallback).await
}

/// 探测服务器是否支持 HTTP Range：发一个只要 1 字节的 `bytes=0-0` 请求，
/// 看返回状态码是不是 206 Partial Content。用 GET 而不是 HEAD，是因为部分
/// 镜像/CDN 对 HEAD 支持不好，或者不会在 HEAD 响应里带 Accept-Ranges。
/// 探测请求本身网络失败（超时、连接错误）也当作"不支持"处理，直接退回
/// 单流下载，不把这种沉没成本当成致命错误往上抛。
async fn probe_range_supported(client: &reqwest::Client, url: &str) -> bool {
    let resp = client
        .get(url)
        .header(reqwest::header::RANGE, "bytes=0-0")
        .timeout(Duration::from_secs(15))
        .send()
        .await;
    match resp {
        Ok(r) => r.status() == reqwest::StatusCode::PARTIAL_CONTENT,
        Err(_) => false,
    }
}

/// 分片数量：文件越大，分片数越多，但封顶 8 片——避免对单个镜像地址
/// 一下子开太多并发连接，可能触发对方的限流。64MB 以下用 4 片就够，
/// 再大的文件（光影包、整合包大资源）用 8 片榨一下并行带宽。
fn pick_chunk_count(size: u64) -> usize {
    const SIZE_64MB: u64 = 64 * 1024 * 1024;
    if size < SIZE_64MB {
        4
    } else {
        8
    }
}

/// 把 `[0, size)` 切成 `n` 段左闭右闭区间 `(start, end)`，供 Range 请求使用。
/// 最后一段吸收除不尽的余数。
fn chunk_ranges(size: u64, n: usize) -> Vec<(u64, u64)> {
    let n = (n.max(1)) as u64;
    let base = size / n;
    let mut ranges = Vec::new();
    let mut start: u64 = 0;
    for i in 0..n {
        let end = if i == n - 1 { size - 1 } else { start + base - 1 };
        ranges.push((start, end));
        start = end + 1;
    }
    ranges
}

/// 分片并行下载：预分配 `.part` 文件大小，并发对同一个 url 发多个
/// 带 Range 头的请求，各自写到文件里不重叠的区间，最后统一算一遍整个
/// 文件的 SHA-1 返回（大小/SHA-1 具体校验仍由调用方 `fetch_to_file` 做）。
/// 任意一个分片彻底失败就整体判定失败，不在这里做"单个分片慢就切换"
/// 的精细逻辑——那是单流下载里"龟速切换"管的事。
async fn download_ranged_to_file(
    client: &reqwest::Client,
    url: &str,
    part: &Path,
    size: u64,
    task: &TaskHandle,
    counted: &mut u64,
) -> anyhow::Result<String> {
    {
        let file = tokio::fs::File::create(part)
            .await
            .context("创建分片临时文件失败")?;
        file.set_len(size).await.context("预分配文件大小失败")?;
    }

    let chunk_count = pick_chunk_count(size);
    let ranges = chunk_ranges(size, chunk_count);
    let total_written = Arc::new(std::sync::atomic::AtomicU64::new(0));

    let results: Vec<anyhow::Result<()>> = futures_util::stream::iter(ranges.into_iter())
        .map(|(start, end)| {
            let total_written = total_written.clone();
            async move {
                download_chunk(client, url, part, start, end, task, &total_written).await
            }
        })
        .buffer_unordered(chunk_count.max(1))
        .collect()
        .await;

    for r in results {
        r?;
    }

    *counted = total_written.load(std::sync::atomic::Ordering::Relaxed);
    file_sha1(part).await
}

/// 下载 `[start, end]`（闭区间）这一段分片，写入 `.part` 文件对应偏移处。
/// 每个分片任务单独打开一个文件句柄分别 seek+write，彼此区间不重叠，
/// 并发写是安全的。
async fn download_chunk(
    client: &reqwest::Client,
    url: &str,
    part: &Path,
    start: u64,
    end: u64,
    task: &TaskHandle,
    total_written: &Arc<std::sync::atomic::AtomicU64>,
) -> anyhow::Result<()> {
    let resp = client
        .get(url)
        .header(reqwest::header::RANGE, format!("bytes={start}-{end}"))
        .send()
        .await
        .context("分片请求失败")?;
    if resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
        bail!("分片下载服务器未返回 206（实际 {}）", resp.status());
    }

    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .open(part)
        .await
        .context("打开分片临时文件失败")?;
    file.seek(std::io::SeekFrom::Start(start))
        .await
        .context("定位分片写入位置失败")?;

    let expected = end - start + 1;
    let mut written: u64 = 0;
    let mut stream = resp.bytes_stream();
    loop {
        let next = tokio::time::timeout(Duration::from_secs(30), stream.next())
            .await
            .map_err(|_| anyhow!("分片读取超时"))?;
        let chunk = match next {
            Some(c) => c.context("分片读取失败")?,
            None => break,
        };
        if task.is_cancelled() {
            bail!("已取消");
        }
        file.write_all(&chunk).await.context("写入分片数据失败")?;
        written += chunk.len() as u64;
        total_written.fetch_add(chunk.len() as u64, std::sync::atomic::Ordering::Relaxed);
        task.add_bytes(chunk.len() as u64);
    }
    file.flush().await.context("刷新分片文件失败")?;

    if written != expected {
        bail!("分片大小不符（期望 {expected}，实际 {written}）");
    }
    Ok(())
}

async fn stream_to_file(
    client: &reqwest::Client,
    url: &str,
    part: &Path,
    task: &TaskHandle,
    counted: &mut u64,
    has_fallback: bool,
) -> anyhow::Result<String> {
    let resp = client.get(url).send().await?.error_for_status()?;
    let mut file = tokio::fs::File::create(part).await?;
    let mut hasher = Sha1::new();
    let mut stream = resp.bytes_stream();
    let mut last_check = Instant::now();
    let mut last_bytes: u64 = 0;
    loop {
        let next = tokio::time::timeout(Duration::from_secs(30), stream.next())
            .await
            .map_err(|_| anyhow!("读取超时"))?;
        let chunk = match next {
            Some(c) => c?,
            None => break,
        };
        if task.is_cancelled() {
            bail!("已取消");
        }
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
        *counted += chunk.len() as u64;
        task.add_bytes(chunk.len() as u64);
        // 龟速切换：连接没断、只是慢得像蜗牛爬时，光靠上面的"完全收不到数据才超时"
        // 检测不出来——每隔一段时间看一下这段时间内的实际速率，太低且还有别的地址可换
        // 就提前放弃，不用傻等到彻底卡死
        if has_fallback {
            let elapsed = last_check.elapsed();
            if elapsed >= SLOW_CHECK_INTERVAL {
                let delta = counted.saturating_sub(last_bytes);
                let rate = delta as f64 / elapsed.as_secs_f64();
                if rate < SLOW_MIN_BYTES_PER_SEC {
                    bail!("这个地址速度太低（约 {:.0} KB/s），换下一个地址试试", rate / 1024.0);
                }
                last_check = Instant::now();
                last_bytes = *counted;
            }
        }
    }
    file.flush().await?;
    drop(file);
    Ok(hex::encode(hasher.finalize()))
}

/// 下载小文件到内存并用 `parse` 校验/解析。依次尝试每个地址，失败重试。
pub async fn fetch_with<T, F>(
    client: &reqwest::Client,
    urls: &[String],
    retries: u32,
    parse: F,
) -> anyhow::Result<T>
where
    F: Fn(&[u8]) -> anyhow::Result<T>,
{
    let mut last: Option<anyhow::Error> = None;
    for attempt in 0..=retries {
        for url in urls {
            let resp = client
                .get(url)
                .timeout(Duration::from_secs(60))
                .send()
                .await
                .and_then(|r| r.error_for_status());
            match resp {
                Ok(resp) => match resp.bytes().await {
                    Ok(bytes) => match parse(&bytes) {
                        Ok(v) => return Ok(v),
                        Err(e) => last = Some(anyhow!("{url}：{e:#}")),
                    },
                    Err(e) => last = Some(anyhow!("{url}：{e}")),
                },
                Err(e) => last = Some(anyhow!("{url}：{e}")),
            }
        }
        if attempt < retries {
            tokio::time::sleep(Duration::from_millis(500 * (attempt as u64 + 1))).await;
        }
    }
    Err(last.unwrap_or_else(|| anyhow!("没有可用的下载地址")))
}

pub async fn fetch_bytes(client: &reqwest::Client, urls: &[String], retries: u32) -> anyhow::Result<Vec<u8>> {
    fetch_with(client, urls, retries, |b| Ok(b.to_vec())).await
}
