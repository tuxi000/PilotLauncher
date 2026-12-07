//! MC 百科（mcmod.cn）中文模组名联网查询：`src/modAliases.ts` 的静态表只收了最常见的
//! 二十多条，剩下的长尾模组靠这里兜底——查不到名字就查 MC 百科的搜索页，猜一个可能对应的
//! 英文关键词给前端拼进搜索词里。
//!
//! MC 百科没有公开 API，这里直接请求搜索页
//! `https://search.mcmod.cn/s?key=<关键词>&filter=0`，返回的文本里，搜索结果条目通常是
//! "中文名 (English Name)" 或 "[缩写] 中文名 (English Name)" 这种格式（例如
//! “沉浸工程 (Immersive Engineering)”、“[AE2] 应用能源2 (Applied Energistics 2)”）。
//! 用纯字符串扫描（不引入 html 解析 crate，也不引入 regex crate——没必要加新依赖）从文本里
//! 找形如 " (英文内容)" 的片段，取括号里长得像英文模组名的那一段。
//!
//! 这是纯粹"锦上添花"的兜底查询：网络错误、超时、非 2xx、没匹配到任何结果——任何一种失败都
//! 安静地返回空结果，不抛错、不让调用方卡住。调用方（`commands::lookup_mod_chinese_name`，
//! 以及更上层的 `CommunityBrowser.vue`）失败时直接退回用户原始输入去搜，和没发生过这次查询
//! 一样。
//!
//! 已知限制见模块末尾。

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::bail;
use crate::state::Core;

/// 单次请求的超时（连接 + 整体），故意设得短，绝不能拖慢前端的搜索体验
const SEARCH_TIMEOUT_SECS: u64 = 4;
/// 缓存有效期
const CACHE_TTL: Duration = Duration::from_secs(3600);
/// 最多返回几个候选英文关键词
const MAX_CANDIDATES: usize = 3;

/// 内存缓存：关键词 -> (查询时间, 候选英文名列表)。查不到的也会缓存一个空数组，
/// 避免同一个查不到结果的生僻词被反复请求。
pub struct McmodCache {
    entries: Mutex<HashMap<String, (Instant, Vec<String>)>>,
}

impl McmodCache {
    pub fn new() -> Self {
        Self { entries: Mutex::new(HashMap::new()) }
    }
}

impl Default for McmodCache {
    fn default() -> Self {
        Self::new()
    }
}

/// 查询一个中文关键词在 MC 百科搜索结果里对应的英文名候选（最多 3 个，按出现顺序去重）。
/// 任何失败都返回空数组，不报错——调用方按"查不到"处理即可。
pub async fn lookup(core: &Core, keyword: &str) -> Vec<String> {
    let key = keyword.trim();
    if key.is_empty() {
        return Vec::new();
    }
    if let Some(cached) = cache_get(core, key) {
        return cached;
    }
    let result = fetch_and_extract(core, key).await.unwrap_or_default();
    cache_put(core, key, result.clone());
    result
}

fn cache_get(core: &Core, key: &str) -> Option<Vec<String>> {
    let map = core.mcmod_cache.entries.lock().unwrap_or_else(|e| e.into_inner());
    let (at, v) = map.get(key)?;
    (at.elapsed() < CACHE_TTL).then(|| v.clone())
}

fn cache_put(core: &Core, key: &str, value: Vec<String>) {
    let mut map = core.mcmod_cache.entries.lock().unwrap_or_else(|e| e.into_inner());
    // 顺手清掉过期项，避免这张表随着搜索次数无限增长
    map.retain(|_, (at, _)| at.elapsed() < CACHE_TTL);
    map.insert(key.to_string(), (Instant::now(), value));
}

async fn fetch_and_extract(core: &Core, key: &str) -> anyhow::Result<Vec<String>> {
    let url = format!("https://search.mcmod.cn/s?key={}&filter=0", percent_encode(key));
    let resp = core
        .http
        .get(url.as_str())
        .timeout(Duration::from_secs(SEARCH_TIMEOUT_SECS))
        .send()
        .await?;
    if !resp.status().is_success() {
        bail!("MC 百科搜索返回 {}", resp.status());
    }
    let text = resp.text().await?;
    Ok(extract_candidates(&text))
}

/// 把字符串按 UTF-8 字节逐个百分号编码，不依赖额外的 url-encode crate。
/// 未保留字符全部转成 %XX；中文等多字节字符会被拆成多个 %XX（这正是 percent-encoding 的标准做法）。
fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// 从 MC 百科搜索页返回的文本里提取形如 " (English Name)" 的英文名候选。
/// 纯字符串扫描：找到 " (" 就往后找最近的 ")"，取中间内容，过滤掉明显不是模组名的内容
/// （中文说明、太长的句子等），按出现顺序去重，最多留 3 个。
fn extract_candidates(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i + 1 < bytes.len() {
        if bytes[i] == b' ' && bytes[i + 1] == b'(' {
            if let Some(close_rel) = text[i + 2..].find(')') {
                let inner = &text[i + 2..i + 2 + close_rel];
                if let Some(name) = normalize_candidate(inner) {
                    let dup = out.iter().any(|e: &String| e.eq_ignore_ascii_case(&name));
                    if !dup {
                        out.push(name);
                        if out.len() >= MAX_CANDIDATES {
                            break;
                        }
                    }
                }
                i += 2 + close_rel + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// 括号里的内容要"看起来像一个英文模组名"：以 ASCII 字母数字 / 空格 / 常见符号为主，
/// 不能太长、词数不能太多（太长、词数太多的基本是介绍文字，不是名字），必须包含英文字母
/// （纯数字、纯符号、纯中文都不算）。
fn normalize_candidate(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() || s.chars().count() > 50 {
        return None;
    }
    if !s.chars().any(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let allowed = |c: char| c.is_ascii_alphanumeric() || " '-:._&+!/".contains(c);
    if !s.chars().all(allowed) {
        return None;
    }
    if s.split_whitespace().count() > 8 {
        return None;
    }
    Some(s.to_string())
}

// ─────────────────────────── 已知限制 ───────────────────────────
// - MC 百科没有公开 API，这里依赖搜索页目前的文本格式（"中文名 (English Name)"）；
//   一旦 mcmod.cn 改版、改了结果条目的渲染方式（比如把中文名和英文名拆进不同的标签、
//   换了括号样式、变成全角括号），这里的字符串扫描会直接失效——但只是"安静地查不到"，
//   不会报错、不会崩，前端会照常退回用户原始输入去搜，搜索体验不受影响。
// - 没有做真正的 HTML 解析，是对原始响应文本做字节级扫描；如果候选英文名正好被 HTML 标签
//   打断（比如中间插了个 <b> 之类的标签），会匹配不到那一条，但不影响其它匹配到的候选。
// - 没有验证候选词和"当前搜索的中文词"真的是同一个模组——只是取页面里第一批长得像模组名的
//   括号内容，极端情况下可能命中页面上其它不相关的英文名（广告位、导航栏等），这属于
//   "尽力而为"的兜底查询，不追求 100% 准确。
