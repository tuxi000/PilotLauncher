//! 微软账户登录（Microsoft Identity Platform 公开客户端的设备码流程）+ Xbox Live / XSTS /
//! Minecraft Services 换证。
//!
//! 流程（面向个人微软账户 consumers 租户）：
//! 1. `request_device_code`：拿 `user_code` / `device_code` / `verification_uri`
//! 2. `poll_device_token`（按 `interval` 轮询）：拿微软 `access_token` / `refresh_token`
//! 3. `xbl_authenticate`：微软 access_token → Xbox Live token + uhs
//! 4. `xsts_authorize`：Xbox Live token → XSTS token（失败时解析 `XErr` 给出中文提示）
//! 5. `mc_login_with_xbox`：XSTS token → Minecraft access_token
//! 6. `mc_check_entitlement` / `mc_profile`：确认正版购买、取 UUID / 用户名 / 皮肤
//!
//! 参考：<https://learn.microsoft.com/azure/active-directory/develop/v2-oauth2-device-code>
//! 与非官方但广泛验证可用的 Xbox Live / Minecraft Services 认证链（HMCL、PCL 等launcher采用的流程一致）。

use std::time::Duration;

use anyhow::{anyhow, bail, Context};
use serde::Deserialize;
use serde_json::Value;

/// 个人账户（consumers）专用端点；企业/教育账户不在本功能范围内。
const AUTHORITY: &str = "https://login.microsoftonline.com/consumers";
const SCOPE: &str = "XboxLive.signin offline_access";

fn short(s: &str) -> String {
    s.chars().take(300).collect()
}

// ───────────────────────────── 设备码流程 ─────────────────────────────

#[derive(Debug, Clone, Deserialize)]
// 微软 / Minecraft 接口返回的是 snake_case 字段（device_code、access_token、expires_in…），不要加 camelCase 重命名
pub struct DeviceCodeResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    #[serde(default = "default_interval")]
    pub interval: u64,
    #[serde(default)]
    pub message: String,
}

fn default_interval() -> u64 {
    5
}

pub async fn request_device_code(http: &reqwest::Client, client_id: &str) -> anyhow::Result<DeviceCodeResponse> {
    let resp = http
        .post(format!("{AUTHORITY}/oauth2/v2.0/devicecode"))
        .form(&[("client_id", client_id), ("scope", SCOPE)])
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .context("无法连接到 Microsoft 登录服务")?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        bail!("请求登录代码失败（{}）：{}", status.as_u16(), short(&text));
    }
    serde_json::from_str(&text).context("登录代码响应格式错误")
}

#[derive(Debug, Clone, Deserialize)]
// 微软 / Minecraft 接口返回的是 snake_case 字段（device_code、access_token、expires_in…），不要加 camelCase 重命名
pub struct MsTokenResponse {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub expires_in: u64,
}

#[derive(Debug, Deserialize, Default)]
struct TokenError {
    #[serde(default)]
    error: String,
    #[serde(default)]
    error_description: String,
}

pub enum PollOutcome {
    Pending,
    SlowDown,
    Success(MsTokenResponse),
}

/// 按 `urn:ietf:params:oauth:grant-type:device_code` 轮询一次。
pub async fn poll_device_token(
    http: &reqwest::Client,
    client_id: &str,
    device_code: &str,
) -> anyhow::Result<PollOutcome> {
    let resp = http
        .post(format!("{AUTHORITY}/oauth2/v2.0/token"))
        .form(&[
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("client_id", client_id),
            ("device_code", device_code),
        ])
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .context("无法连接到 Microsoft 登录服务")?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if status.is_success() {
        return serde_json::from_str(&text)
            .map(PollOutcome::Success)
            .context("登录响应格式错误");
    }
    let err: TokenError = serde_json::from_str(&text).unwrap_or_default();
    match err.error.as_str() {
        "authorization_pending" => Ok(PollOutcome::Pending),
        "slow_down" => Ok(PollOutcome::SlowDown),
        "authorization_declined" => bail!("你在网页上拒绝了这次登录请求"),
        "expired_token" => bail!("登录代码已过期，请重新开始登录"),
        "bad_verification_code" => bail!("登录代码无效，请重新开始登录"),
        "" => bail!("Microsoft 登录失败（{}）：{}", status.as_u16(), short(&text)),
        other => bail!("Microsoft 登录失败（{other}）：{}", err.error_description),
    }
}

/// 用微软 refresh_token 直接换新的微软 access_token（跳过设备码，用于启动前的静默续期）。
/// 失败且错误码为 `invalid_grant` 时，返回的错误消息固定包含 `invalid_grant` 字样，方便调用方判断。
pub async fn refresh_ms_token(
    http: &reqwest::Client,
    client_id: &str,
    refresh_token: &str,
) -> anyhow::Result<MsTokenResponse> {
    let resp = http
        .post(format!("{AUTHORITY}/oauth2/v2.0/token"))
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", client_id),
            ("refresh_token", refresh_token),
            ("scope", SCOPE),
        ])
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .context("无法连接到 Microsoft 登录服务")?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if status.is_success() {
        return serde_json::from_str(&text).context("刷新登录状态的响应格式错误");
    }
    let err: TokenError = serde_json::from_str(&text).unwrap_or_default();
    if err.error == "invalid_grant" {
        bail!("invalid_grant：微软登录状态已失效，需要重新登录");
    }
    bail!("刷新 Microsoft 登录状态失败（{}）：{}", err.error, err.error_description);
}

// ───────────────────────────── Xbox Live / XSTS ─────────────────────────────

#[derive(Debug, Clone)]
pub struct XblToken {
    pub token: String,
    pub uhs: String,
}

fn parse_xui(v: &Value) -> anyhow::Result<(String, String)> {
    let token = v
        .get("Token")
        .and_then(|t| t.as_str())
        .ok_or_else(|| anyhow!("响应里缺少 Token 字段"))?
        .to_string();
    let uhs = v
        .get("DisplayClaims")
        .and_then(|d| d.get("xui"))
        .and_then(|x| x.as_array())
        .and_then(|a| a.first())
        .and_then(|f| f.get("uhs"))
        .and_then(|u| u.as_str())
        .ok_or_else(|| anyhow!("响应里缺少 uhs 字段"))?
        .to_string();
    Ok((token, uhs))
}

/// `POST https://user.auth.xboxlive.com/user/authenticate`
pub async fn xbl_authenticate(http: &reqwest::Client, ms_access_token: &str) -> anyhow::Result<XblToken> {
    let body = serde_json::json!({
        "Properties": {
            "AuthMethod": "RPS",
            "SiteName": "user.auth.xboxlive.com",
            "RpsTicket": format!("d={ms_access_token}"),
        },
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT",
    });
    let resp = http
        .post("https://user.auth.xboxlive.com/user/authenticate")
        .json(&body)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .context("无法连接 Xbox Live")?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        bail!("Xbox Live 认证失败（{}）：{}", status.as_u16(), short(&text));
    }
    let v: Value = serde_json::from_str(&text).context("Xbox Live 响应格式错误")?;
    let (token, uhs) = parse_xui(&v).context("Xbox Live 响应格式错误")?;
    Ok(XblToken { token, uhs })
}

#[derive(Debug, Clone)]
pub struct XstsToken {
    pub token: String,
    pub uhs: String,
}

/// 把 XSTS 返回的 `XErr` 错误码转成中文提示。
fn xerr_message(code: u64) -> String {
    match code {
        2148916233 => "此 Microsoft 账户没有 Xbox 档案，请先在 xbox.com 创建一个 Xbox 档案后再试".to_string(),
        2148916235 => "Xbox Live 在你所在的地区/国家不可用".to_string(),
        2148916236 | 2148916237 => "此账户需要完成成年验证（地区年龄限制），请到 Xbox 官网完成验证后再试".to_string(),
        2148916238 => "这是一个儿童账户，需要先被加入一个家庭组才能登录".to_string(),
        0 => "XSTS 授权被拒绝".to_string(),
        other => format!("XSTS 授权被拒绝（错误码 {other}）"),
    }
}

/// `POST https://xsts.auth.xboxlive.com/xsts/authorize`，RelyingParty 固定为 Minecraft 的。
pub async fn xsts_authorize(http: &reqwest::Client, xbl_token: &str) -> anyhow::Result<XstsToken> {
    let body = serde_json::json!({
        "Properties": {
            "SandboxId": "RETAIL",
            "UserTokens": [xbl_token],
        },
        "RelyingParty": "rp://api.minecraftservices.com/",
        "TokenType": "JWT",
    });
    let resp = http
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .json(&body)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .context("无法连接 XSTS 授权服务")?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if status.as_u16() == 401 {
        let v: Value = serde_json::from_str(&text).unwrap_or_default();
        let xerr = v.get("XErr").and_then(|x| x.as_u64()).unwrap_or(0);
        bail!("{}", xerr_message(xerr));
    }
    if !status.is_success() {
        bail!("XSTS 授权失败（{}）：{}", status.as_u16(), short(&text));
    }
    let v: Value = serde_json::from_str(&text).context("XSTS 响应格式错误")?;
    let (token, uhs) = parse_xui(&v).context("XSTS 响应格式错误")?;
    Ok(XstsToken { token, uhs })
}

// ───────────────────────────── Minecraft Services ─────────────────────────────

#[derive(Debug, Clone, Deserialize)]
// 微软 / Minecraft 接口返回的是 snake_case 字段（device_code、access_token、expires_in…），不要加 camelCase 重命名
pub struct McLoginResponse {
    pub access_token: String,
    #[serde(default)]
    pub expires_in: u64,
}

/// `POST https://api.minecraftservices.com/authentication/login_with_xbox`
pub async fn mc_login_with_xbox(http: &reqwest::Client, uhs: &str, xsts_token: &str) -> anyhow::Result<McLoginResponse> {
    let identity_token = format!("XBL3.0 x={uhs};{xsts_token}");
    let resp = http
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&serde_json::json!({ "identityToken": identity_token }))
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .context("无法连接 Minecraft 登录服务")?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if status.as_u16() == 403 || text.to_ascii_lowercase().contains("not approved") {
        bail!("此启动器使用的 Client ID 尚未获得 Mojang 批准用于登录 Minecraft，请稍后再试");
    }
    if !status.is_success() {
        bail!("Minecraft 登录失败（{}）：{}", status.as_u16(), short(&text));
    }
    serde_json::from_str(&text).context("Minecraft 登录响应格式错误")
}

/// `GET https://api.minecraftservices.com/entitlements/mcstore`：确认拥有 Java 版
pub async fn mc_check_entitlement(http: &reqwest::Client, mc_access_token: &str) -> anyhow::Result<bool> {
    let resp = http
        .get("https://api.minecraftservices.com/entitlements/mcstore")
        .bearer_auth(mc_access_token)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .context("无法查询游戏购买信息")?;
    if !resp.status().is_success() {
        bail!("查询游戏购买信息失败（{}）", resp.status().as_u16());
    }
    let v: Value = resp.json().await.context("购买信息响应格式错误")?;
    let has = v
        .get("items")
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter().any(|it| {
                matches!(
                    it.get("name").and_then(|n| n.as_str()),
                    Some("game_minecraft") | Some("product_minecraft")
                )
            })
        })
        .unwrap_or(false);
    Ok(has)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McTexture {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub state: String,
    pub url: String,
    #[serde(default)]
    pub variant: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub skins: Vec<McTexture>,
    #[serde(default)]
    pub capes: Vec<McTexture>,
}

/// `GET https://api.minecraftservices.com/minecraft/profile`；404 表示没有创建过档案
pub async fn mc_profile(http: &reqwest::Client, mc_access_token: &str) -> anyhow::Result<McProfile> {
    let resp = http
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(mc_access_token)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .context("无法获取游戏档案")?;
    let status = resp.status();
    if status.as_u16() == 404 {
        bail!("这个账户还没有创建过 Minecraft 档案，请先到 https://www.minecraft.net/msaprofile/mygames 创建");
    }
    let text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        bail!("获取游戏档案失败（{}）：{}", status.as_u16(), short(&text));
    }
    serde_json::from_str(&text).context("游戏档案响应格式错误")
}

// ───────────────────────────── 组合链 ─────────────────────────────

/// 微软 access_token → Xbox Live → XSTS → Minecraft access_token。
pub async fn login_chain_from_ms_token(http: &reqwest::Client, ms_access_token: &str) -> anyhow::Result<McLoginResponse> {
    let xbl = xbl_authenticate(http, ms_access_token).await.context("登录 Xbox Live 失败")?;
    let xsts = xsts_authorize(http, &xbl.token).await?;
    mc_login_with_xbox(http, &xsts.uhs, &xsts.token).await
}

/// 启动前的静默续期：用已保存的微软 refresh_token 换新的微软 access_token，再走一遍 Xbox Live /
/// XSTS / Minecraft 登录链，拿到新的 Minecraft access_token。
pub async fn refresh_minecraft_session(
    http: &reqwest::Client,
    client_id: &str,
    ms_refresh_token: &str,
) -> anyhow::Result<(McLoginResponse, MsTokenResponse)> {
    let ms = refresh_ms_token(http, client_id, ms_refresh_token).await?;
    let mc = login_chain_from_ms_token(http, &ms.access_token).await?;
    Ok((mc, ms))
}
