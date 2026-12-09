//! 账户存储（accounts.json）。
//!
//! 安全存储：Yggdrasil / Microsoft 账户的敏感字段（`access_token` / `client_token` /
//! `ms_refresh_token`）在写盘前会被转存进 Windows 凭据管理器（见 `secure.rs`），磁盘上的
//! JSON 只留非敏感信息和一个 `secureStorage` 标记；读盘时再把这些字段从凭据管理器读回内存。
//! 凭据管理器不可用（或读写失败）时整体退回明文存储，不影响正常使用，只是不够安全——
//! 这时 `secureStorage` 为 false，前端可以据此在设置/关于里提示。
//! 离线账户没有真正的令牌，不参与这套机制。

use std::path::PathBuf;

use anyhow::bail;
use serde::{Deserialize, Serialize};

use super::secure;
use crate::util::{read_json, write_json_atomic};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AccountKind {
    Offline,
    Yggdrasil,
    /// 微软正版登录（设备码流程 + Xbox Live / XSTS / Minecraft Services）
    Microsoft,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// 本地唯一 id
    pub id: String,
    pub kind: AccountKind,
    /// 角色名
    pub name: String,
    /// 角色 UUID（无连字符）
    pub uuid: String,
    /// Yggdrasil：会话令牌；Microsoft：Minecraft access_token（约 24 小时有效）
    #[serde(default)]
    pub access_token: String,
    #[serde(default)]
    pub client_token: String,
    /// Yggdrasil API 根地址
    #[serde(default)]
    pub server_url: Option<String>,
    #[serde(default)]
    pub server_name: Option<String>,
    /// 登录用的邮箱 / 用户名
    #[serde(default)]
    pub username: Option<String>,
    /// 服务器元数据（base64），用于 -Dauthlibinjector.yggdrasil.prebuilt
    #[serde(default)]
    pub metadata_b64: Option<String>,
    #[serde(default)]
    pub created_at: u64,

    // ───────── 微软账户专用（其余类型留空）─────────
    /// 微软 refresh_token，用于续期；access_token 本身不久存
    #[serde(default)]
    pub ms_refresh_token: String,
    /// `access_token`（Minecraft access_token）的过期时间，毫秒时间戳；0 表示未知/不适用
    #[serde(default)]
    pub token_expires_at: u64,
    /// 微软账户资料接口直接给出的皮肤贴图 URL（和 v0.2.0 皮肤系统对接，见 `skin.rs`）
    #[serde(default)]
    pub skin_url: Option<String>,
    #[serde(default)]
    pub cape_url: Option<String>,
    /// 是否为纤细手臂（Alex）模型
    #[serde(default)]
    pub slim: bool,
    /// 上次刷新令牌失败（微软 refresh_token 失效），需要用户重新登录
    #[serde(default)]
    pub needs_relogin: bool,

    /// 敏感字段是否已经转移进凭据管理器；false 表示仍以明文形式存在上面几个字段里
    #[serde(default)]
    pub secure_storage: bool,
}

/// 发给前端的账户信息（不含令牌）
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub id: String,
    pub kind: AccountKind,
    pub name: String,
    pub uuid: String,
    pub server_url: Option<String>,
    pub server_name: Option<String>,
    pub username: Option<String>,
    /// 微软账户的登录状态已经失效，需要重新登录（刷新令牌失败后置位）
    pub needs_relogin: bool,
}

impl From<&Account> for AccountView {
    fn from(a: &Account) -> Self {
        Self {
            id: a.id.clone(),
            kind: a.kind,
            name: a.name.clone(),
            uuid: a.uuid.clone(),
            server_url: a.server_url.clone(),
            server_name: a.server_name.clone(),
            username: a.username.clone(),
            needs_relogin: a.needs_relogin,
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct StoreFile {
    #[serde(default)]
    accounts: Vec<Account>,
}

/// 需要安全存储的敏感字段名（对应凭据管理器里的条目后缀）
const SENSITIVE_FIELDS: &[&str] = &["access_token", "client_token", "ms_refresh_token"];

fn sensitive_value<'a>(a: &'a Account, field: &str) -> &'a str {
    match field {
        "access_token" => &a.access_token,
        "client_token" => &a.client_token,
        "ms_refresh_token" => &a.ms_refresh_token,
        _ => "",
    }
}

fn set_sensitive_value(a: &mut Account, field: &str, value: String) {
    match field {
        "access_token" => a.access_token = value,
        "client_token" => a.client_token = value,
        "ms_refresh_token" => a.ms_refresh_token = value,
        _ => {}
    }
}

/// 该类型账户是否需要走安全存储（离线账户没有真正的令牌，不参与）
fn wants_secure_storage(kind: AccountKind) -> bool {
    matches!(kind, AccountKind::Yggdrasil | AccountKind::Microsoft)
}

pub struct AccountStore {
    path: PathBuf,
    pub accounts: Vec<Account>,
}

impl AccountStore {
    pub fn load(path: PathBuf) -> Self {
        let file: StoreFile = read_json(&path).unwrap_or_default();
        let mut accounts = file.accounts;
        // 把已经迁移过的账户，从凭据管理器读回明文字段（仅存在内存里，不回写磁盘）
        for a in &mut accounts {
            if a.secure_storage && secure::is_available() {
                for field in SENSITIVE_FIELDS {
                    if let Ok(Some(v)) = secure::load(&a.id, field) {
                        set_sensitive_value(a, field, v);
                    }
                }
            }
        }
        let mut store = Self { path, accounts };
        // 一次性迁移：旧版本 accounts.json 里如果还有明文令牌字段，且凭据管理器可用，
        // 立刻迁移进去并清空磁盘上的明文（内存里的值不受影响，仍然可用）。
        let needs_migration = secure::is_available()
            && store.accounts.iter().any(|a| {
                wants_secure_storage(a.kind)
                    && !a.secure_storage
                    && SENSITIVE_FIELDS.iter().any(|f| !sensitive_value(a, f).is_empty())
            });
        if needs_migration {
            let _ = store.save();
        }
        store
    }

    /// 写盘：敏感字段尽量转存进凭据管理器，磁盘上只留非敏感信息。
    /// 凭据管理器不可用或写入失败时，该账户整体退回明文写盘（`secureStorage=false`）。
    pub fn save(&mut self) -> anyhow::Result<()> {
        let mut to_write = self.accounts.clone();
        let available = secure::is_available();
        for a in &mut to_write {
            if available && wants_secure_storage(a.kind) {
                let ok = SENSITIVE_FIELDS
                    .iter()
                    .all(|field| secure::store(&a.id, field, sensitive_value(a, field)).is_ok());
                if ok {
                    a.secure_storage = true;
                    for field in SENSITIVE_FIELDS {
                        set_sensitive_value(a, field, String::new());
                    }
                } else {
                    a.secure_storage = false;
                }
            } else {
                a.secure_storage = false;
            }
        }
        write_json_atomic(&self.path, &StoreFile { accounts: to_write.clone() })?;
        // 同步内存里的 secure_storage 标记（敏感字段本身保持明文，内存状态不受影响）
        for (mem, disk) in self.accounts.iter_mut().zip(to_write.iter()) {
            mem.secure_storage = disk.secure_storage;
        }
        Ok(())
    }

    pub fn views(&self) -> Vec<AccountView> {
        self.accounts.iter().map(AccountView::from).collect()
    }

    /// 是否有“正版资格”：账户列表里至少有一个登录状态有效（`needs_relogin == false`）的微软账户。
    /// 微软账户只会在登录流程通过 entitlement 检查（确认持有 Minecraft Java 版）之后才会被保存，
    /// 见 `commands.rs` 的 `run_msa_login`。添加离线 / 外置登录账户、用它们启动游戏都以此为前提。
    pub fn genuine_verified(&self) -> bool {
        self.accounts
            .iter()
            .any(|a| a.kind == AccountKind::Microsoft && !a.needs_relogin)
    }

    pub fn get(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    /// 新增或替换（同类型、同服务器、同 UUID 视为同一账户）
    pub fn upsert(&mut self, mut account: Account) -> anyhow::Result<Account> {
        if let Some(existing) = self.accounts.iter_mut().find(|a| {
            a.kind == account.kind && a.uuid == account.uuid && a.server_url == account.server_url
        }) {
            account.id = existing.id.clone();
            account.created_at = existing.created_at;
            *existing = account.clone();
        } else {
            self.accounts.push(account.clone());
        }
        self.save()?;
        Ok(account)
    }

    pub fn update(&mut self, account: Account) -> anyhow::Result<()> {
        match self.accounts.iter_mut().find(|a| a.id == account.id) {
            Some(a) => *a = account,
            None => bail!("账户不存在"),
        }
        self.save()
    }

    pub fn remove(&mut self, id: &str) -> anyhow::Result<()> {
        if let Some(a) = self.accounts.iter().find(|a| a.id == id) {
            if a.secure_storage {
                for field in SENSITIVE_FIELDS {
                    let _ = secure::delete(&a.id, field);
                }
            }
        }
        self.accounts.retain(|a| a.id != id);
        self.save()
    }
}
