//! 账户令牌的安全存储：Windows 凭据管理器（keyring crate，Windows 原生后端）。
//!
//! 设计：`accounts.json` 本身只存非敏感信息；`AccountStore::save`（见 `store.rs`）在写盘前，
//! 把 Yggdrasil / Microsoft 账户的 `access_token` / `client_token` / `ms_refresh_token`
//! 推送进这里管理的凭据管理器条目，再把 JSON 里对应字段清空。`AccountStore::load` 反过来，
//! 把这些字段从凭据管理器读回内存里的 `Account`。
//!
//! 凭据管理器不可用时（例如被组策略禁用、或者将来跑在非 Windows 平台），所有函数单纯返回
//! `Err`，调用方据此退回明文存储——不会崩溃，只是不够安全（`accounts.json` 里会提示）。

use keyring::Entry;

/// 凭据管理器里统一用的服务名（Windows 凭据管理器里显示为"通用凭据"条目的名称前缀）
const SERVICE: &str = "PilotLauncher";

fn entry(account_id: &str, field: &str) -> anyhow::Result<Entry> {
    Entry::new(SERVICE, &format!("{account_id}:{field}"))
        .map_err(|e| anyhow::anyhow!("无法打开凭据管理器条目：{e}"))
}

/// 凭据管理器是否可用（第一次调用时探测一次并缓存结果）。
pub fn is_available() -> bool {
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVAILABLE.get_or_init(|| probe().is_ok())
}

fn probe() -> anyhow::Result<()> {
    let e = entry("__probe__", "probe")?;
    e.set_password("ok").map_err(|err| anyhow::anyhow!("{err}"))?;
    let _ = e.get_password();
    let _ = e.delete_credential();
    Ok(())
}

/// 写入一个字段；空字符串也会写入（代表"清空"），调用方自行判断是否需要跳过。
pub fn store(account_id: &str, field: &str, value: &str) -> anyhow::Result<()> {
    entry(account_id, field)?
        .set_password(value)
        .map_err(|e| anyhow::anyhow!("写入凭据管理器失败：{e}"))
}

/// 读取一个字段；条目不存在时返回 `Ok(None)`，不算错误。
pub fn load(account_id: &str, field: &str) -> anyhow::Result<Option<String>> {
    match entry(account_id, field)?.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(anyhow::anyhow!("读取凭据管理器失败：{e}")),
    }
}

/// 删除一个字段；条目不存在时视为成功。
pub fn delete(account_id: &str, field: &str) -> anyhow::Result<()> {
    match entry(account_id, field)?.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(anyhow::anyhow!("删除凭据管理器条目失败：{e}")),
    }
}
