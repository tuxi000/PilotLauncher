# 开发文档

这里记录 PilotLauncher 的实现细节，给想改代码或排查问题的人看。普通使用请看 [README](../README.md)。

## 技术栈

- 后端：Rust + Tauri 2（tokio、reqwest + rustls、serde、zip、socket2、windows-sys）
- 前端：Vue 3 + TypeScript + Vite，3D 皮肤预览用 skinview3d（three.js）
- 平台：Windows x64，界面由 WebView2 渲染

## 构建

环境要求和基本命令见 README。补充几点：

- `scripts\setup-env.ps1` 用 winget 安装 Rustup、Node.js LTS、VS 2022 生成工具（C++ 和 Windows 11 SDK），并检查 WebView2。装完要重新打开终端，新的 PATH 才会生效
- `scripts\build.ps1` 依次执行 `npm install` 和 `npm run tauri -- build`，再把产物复制到 `release\`。默认只编译免安装 exe，不打安装包，因为打包工具 NSIS / WiX 要从 GitHub 下载，国内网络经常超时
- 第一次编译要下载并编译几百个 crate，大约 5 到 15 分钟，之后增量编译会快很多
- `tauri-plugin-dialog` 需要较新的 Rust，编译报错时先 `rustup update`
- Tauri CLI 会检查 Rust 端 `tauri` crate 和 npm 端 `@tauri-apps/api` 的版本是否一致，提示 mismatch 时把两边对齐即可

### GitHub Actions

`.github/workflows/build.yml` 在 `windows-latest` 上构建：

- 推送到 main、PR、手动触发：编译并上传构建产物（保留 14 天）
- 推送 `v*` 标签：额外创建 Release 草稿，附上免安装 exe 和 NSIS 安装包。标签必须和 `tauri.conf.json` 里的版本号一致，否则直接失败

CurseForge Key 来自仓库 Secret `CURSEFORGE_API_KEY`，构建时通过环境变量 `PILOT_CURSEFORGE_API_KEY` 写进程序（`option_env!`）。运行时 `config.local.json` 里的 Key 优先。

发布新版本时，先把 `src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、`package.json` 三处的版本号改成一样，再打标签推送。

### 同步到 Gitee

`.github/workflows/sync-gitee.yml`：在 GitHub 上正式发布（Publish）一个 Release 后，自动把 main 分支和版本标签推到 Gitee，
再把 Release 里的 exe 上传到 Gitee 的同名发行版。也可以在 Actions 页面手动运行，填写标签补同步。

第一次使用前：

1. 注册 Gitee，新建一个**空的公开仓库** `PilotLauncher`（不要勾选初始化 README）。Gitee 的公开仓库需要通过审核
2. Gitee → 设置 → 私人令牌，生成一个令牌，勾选 `projects`
3. GitHub 仓库 → Settings → Secrets and variables → Actions：
   - Secrets 里添加 `GITEE_TOKEN`，值是上一步的令牌
   - Variables 里添加 `GITEE_OWNER`，值是 Gitee 个人空间地址（`gitee.com/` 后面那一段）
   - 仓库名不是 `PilotLauncher` 时，再添加变量 `GITEE_REPO`

同一个版本重复运行时，会先删掉 Gitee 上已有的发行版再重建。

## 项目结构

```
├─ scripts/                 环境安装、构建脚本
├─ src/                     前端
│  ├─ api.ts                后端命令与事件的类型定义
│  ├─ store.ts              全局状态、事件监听
│  ├─ theme.ts              主题、窗口材质、背景配色
│  ├─ motion.ts             界面动画开关、最近一次点击的位置（弹窗从这里弹出）
│  ├─ skin.ts               默认占位形象（运行时用 canvas 绘制）、皮肤缓存、皮肤头像
│  ├─ instanceIcons.ts      图标与自动图标规则
│  ├─ aprilFools.ts         愚人节版本识别（与后端一致）
│  ├─ loaderVersions.ts     加载器版本列表的缓存与预取
│  ├─ multiplayer.ts        联机状态文案、邀请码提取
│  ├─ glass/refract.ts      液态玻璃的折射与高光指令
│  ├─ assets/               图标
│  ├─ styles/               全局样式和玻璃组件样式
│  ├─ components/           通用组件（GlassSelect、GlassDialog、AccountPanel、SkinViewer3D 等）
│  └─ pages/                首页、下载、实例、联机、设置
└─ src-tauri/src/           后端
   ├─ commands.rs           所有 Tauri 命令
   ├─ state.rs / paths.rs / settings.rs
   ├─ tasks.rs              后台任务与进度事件
   ├─ cleanup.rs            清理游戏垃圾（扫描与删除）
   ├─ download/             下载器、下载源替换规则
   ├─ minecraft/            版本清单、版本 JSON、依赖库、资源、安装、愚人节版本
   ├─ java/                 Java 运行时下载、本机 Java 扫描
   ├─ auth/                 离线 UUID、Yggdrasil、authlib-injector、皮肤
   ├─ instance.rs           实例管理
   ├─ launch/               启动参数、natives、进程与日志、崩溃分析
   ├─ modloader/            Fabric / Quilt、Forge / NeoForge、OptiFine、版本列表缓存
   ├─ community/            Modrinth、CurseForge、MCIM、整合包、地图、实例内资源
   ├─ mcmod_search.rs       MC 百科中文模组名联网查询（modAliases.ts 静态表查不到时的兜底）
   └─ multiplayer/          联机：EasyTier 安装、提权托管、邀请码、成员、局域网发现
```

## 目录布局

默认是便携模式，所有东西放在 exe 所在文件夹：

```
<exe 所在文件夹>\
├─ pilot-launcher.exe
└─ .minecraft\                 游戏根目录，可在设置里修改
   ├─ PilotLauncher\           启动器数据目录（固定）
   │  ├─ settings.json
   │  ├─ accounts.json
   │  ├─ runtime\<component>\  Java 运行时
   │  ├─ authlib\              authlib-injector
   │  ├─ easytier\<版本>\      EasyTier 官方程序；easytier\run\ 是启动参数、日志和会话记录
   │  └─ cache\                版本清单、加载器版本列表等缓存；skins\ 是外置账户的皮肤
   ├─ versions\<实例名>\       实例目录，也是启动时的 --gameDir
   ├─ libraries\               所有实例共享
   └─ assets\                  所有实例共享
```

- exe 所在文件夹不可写时，整体回退到 `%APPDATA%\dev.pilotlauncher.launcher\`
- 实例目录里的 `glass-instance.json` 是实例元数据（加载器类型与版本、图标、内存等），`.glass-vanilla.json` 是原版 JSON 备份，`glass-resources.json` 记录从社区安装的资源。文件名里的 glass 是项目旧名 GlassLauncher 留下的，为了兼容已有实例没有改
- 程序从 GlassLauncher 改名后，第一次启动会把旧的 `.minecraft\GlassLauncher\` 改名为 `.minecraft\PilotLauncher\`
- 其他启动器的版本文件夹（只要有 `<名称>.json`）会显示为外部版本

## 下载

### 下载源替换

`download/source.rs`：

| 官方 | BMCLAPI |
| --- | --- |
| `piston-meta.mojang.com`、`launchermeta.mojang.com`、`piston-data.mojang.com`、`launcher.mojang.com` | `bmclapi2.bangbang93.com` |
| `resources.download.minecraft.net` | `bmclapi2.bangbang93.com/assets` |
| `libraries.minecraft.net` | `bmclapi2.bangbang93.com/maven` |

每个文件生成一组按优先级排好的候选地址：官方模式只用官方；BMCLAPI 模式镜像优先、官方兜底；官方优先模式失败后换镜像。

### 社区资源镜像

`community/mcim.rs`：

| 官方 | MCIM |
| --- | --- |
| `api.modrinth.com` | `mod.mcimirror.top/modrinth` |
| `cdn.modrinth.com` | `mod.mcimirror.top` |
| `api.curseforge.com` | `mod.mcimirror.top/curseforge` |
| `edge.forgecdn.net`、`mediafilez.forgecdn.net` | `mod.mcimirror.top` |

CurseForge 的 `x-api-key` 只发给官方接口，不发给镜像。

### 下载器

并发数可调，失败重试并换下一个候选地址。先写 `.part` 临时文件，边下边算 SHA-1 并检查大小。安装和修复时做完整校验，启动前只检查文件是否存在、大小是否一致，缺的自动补。

## Java

从 Mojang 的 Java 运行时清单（或 BMCLAPI 镜像）读取 windows-x64 列表，按版本 JSON 里的 `javaVersion.component` 下载，找不到就按 `majorVersion` 兜底。逐个文件校验 SHA-1。也会扫描本机已安装的 Java，全局和实例都可以覆盖。

## 启动

- 合并 `inheritsFrom` 链，classpath 按 group:artifact 去重
- 处理 `arguments.game` / `arguments.jvm` 里的 rules 和 features，兼容旧版 `minecraftArguments`
- natives：旧式库按原目录结构解压并遵守 `extract.exclude`；1.19 之后的 natives 库只平铺解压 dll，跳过 x86 和 arm64
- 旧版资源会复制到 `virtual/legacy` 或 `resources`
- Java 9 以上、命令行超过约 30000 字符时改用 `@argfile`
- 进程以 `CREATE_NO_WINDOW` 启动，日志分批推送到前端，访问令牌替换成 `******`
- 崩溃时查找 `crash-reports` 和 `hs_err` 文件，按关键字给出中文提示

## 账户

- 离线：UUID 按 Java `nameUUIDFromBytes` 规则由 `OfflinePlayer:<名字>` 计算
- 外置登录：先做 API 地址指示（ALI）检测，再走 Yggdrasil 的 authenticate / refresh / validate。authlib-injector 从 BMCLAPI 或官方下载并校验，启动时加 `-javaagent` 和 `-Dauthlibinjector.yggdrasil.prebuilt`
- 微软正版登录：设备码流程（见下），账户类型 `microsoft`，和离线/外置登录三选一并列
- 令牌默认加密存进 Windows 凭据管理器（见"令牌安全存储"），凭据管理器不可用时退回明文存 `accounts.json`；都不保存密码

### 正版资格（v0.5.0 起）

离线账户和外置登录（authlib-injector）账户都要求先有"正版资格"才能添加和启动。这是长期规则，不是某个版本的临时限制。

- 判定：`AccountStore::genuine_verified()`（`auth/store.rs`）——账户列表里至少有一个 `kind == Microsoft` 且 `needs_relogin == false` 的账户。微软账户只会在 `run_msa_login` 里 `mc_check_entitlement` 通过（确认持有 Java 版）之后才 `upsert` 保存，没有 Java 版直接报错、不保存
- 后端拦截（权威检查，前端只是提示）：
  - `commands.rs` 的 `add_offline_account`、`add_yggdrasil_account` 一开始就检查，没有资格直接返回错误 `GENUINE_REQUIRED_TO_ADD`；`check_auth_server` 只是检测服务器，不拦
  - `launch::launch_inner` 的"检查账户"一步（取出所选账户的同一个锁里）：账户是 `Offline` / `Yggdrasil` 且没有资格时直接报错，不进入后续的文件检查、Java、authlib-injector 等步骤
  - `remove_account` 允许删掉最后一个微软账户，不级联删除离线 / 外置账户，它们之后只是被锁住；微软账户续期失败被标成 `needsRelogin` 时同样会失去资格
- 给前端：`list_accounts` / `remove_account` 返回的 `AccountList` 里带 `genuineVerified`，`store.ts` 存到 `store.genuineVerified`
- 前端提示：`AccountPanel.vue` 没有资格时把"离线账户""外置登录"两个分段禁用并显示一行 `.hint.warn` 说明（`msaConfigured=false` 时文案改成"当前版本暂未开放微软登录……"），添加表单停在"微软账户"；列表里的离线 / 外置账户加一个 `badge warning`"需要正版验证"，仍可选中、删除。`HomePage.vue` 的 `primary()` 在当前账户是离线 / 外置且没有资格时 toast 并打开账户面板，不调用启动

### 微软正版登录（设备码流程）

面向个人微软账户（`consumers` 租户），不支持企业/教育账户。`auth/msa.rs` 实现，`commands.rs` 的
`start_msa_login` 编排整个流程并通过 `"msa-login"` 事件（按 `taskId` 过滤）把每一步进度推给前端：

1. `POST https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode`，`scope=XboxLive.signin offline_access`，拿到 `user_code` / `device_code` / `verification_uri` / `interval` / `expires_in`
2. 前端显示 `user_code`，自动尝试打开一次浏览器（`tauri_plugin_opener::open_url`），同时允许手动点"打开浏览器登录"（复用现有的 `open_url` 命令，内部也是走这个插件，失败才退回 `explorer`）
3. 后端按 `interval` 轮询 `POST .../oauth2/v2.0/token`（`grant_type=urn:ietf:params:oauth:grant-type:device_code`）：
   `authorization_pending` 继续等；`slow_down` 把轮询间隔 +5 秒；`authorization_declined` / `expired_token` / `bad_verification_code` 直接终止并给中文提示
4. 拿到微软 `access_token` 后依次换证：
   - Xbox Live：`POST https://user.auth.xboxlive.com/user/authenticate`，`RpsTicket=d=<MS access token>`，拿 `Token` 和 `uhs`
   - XSTS：`POST https://xsts.auth.xboxlive.com/xsts/authorize`，`RelyingParty=rp://api.minecraftservices.com/`；401 时解析响应里的 `XErr`：
     `2148916233` 没有 Xbox 档案、`2148916235` 地区不支持、`2148916236`/`2148916237` 需要成年验证、`2148916238` 儿童账户需要家庭组
   - Minecraft：`POST https://api.minecraftservices.com/authentication/login_with_xbox`，`identityToken = "XBL3.0 x=<uhs>;<XSTS token>"`；403 或正文含 `not approved` 时认为是 Mojang 还没批准这个 Client ID，单独给提示，不当成普通错误
   - `GET .../entitlements/mcstore` 确认 `items` 里有 `game_minecraft` 或 `product_minecraft`
   - `GET .../minecraft/profile` 拿 UUID / 用户名 / `skins` 和 `capes`（state 为 `ACTIVE` 的那条），直接复用 `auth/skin.rs` 现有的下载缓存逻辑存进 `cache/skins/`；404 表示没创建过档案
5. 全部成功后账户类型存 `microsoft`，保存微软 `refresh_token`（续期用）、Minecraft `access_token` 及其过期时间（`tokenExpiresAt`，约 24 小时）、UUID、用户名

**取消**：前端拿到 `start_msa_login` 返回的任务 id 后，直接复用已有的 `cancel_task`（和下载任务一样走 `TaskHandle` 的 `cancelled` 标记），轮询循环里每次都检查。

**令牌续期**：启动游戏前（`launch::prepare_account` 的 `AccountKind::Microsoft` 分支），Minecraft `access_token` 剩余有效期 < 1 小时就用保存的微软 `refresh_token` 重新走第 4、5 步（跳过设备码），刷新失败（`invalid_grant`）则把账户标成 `needsRelogin`，启动直接报错提示去账户面板重新登录，不会真的拿着过期令牌去跑游戏。

**Client ID 配置**：和 CurseForge Key 完全一样的查找顺序——`LocalConfig::load`（exe 同目录 → 数据目录 → 开发模式项目根目录的 `config.local.json` 里的 `msaClientId`），本地没配置时退回构建时通过 `PILOT_MSA_CLIENT_ID` 环境变量内置的值（`build.rs` 里加了对应的 `cargo:rerun-if-env-changed`）。没配置时 `get_system_info` 返回的 `msaConfigured=false`，账户面板据此把"微软账户"禁用，不会报错崩溃。

### 令牌安全存储（Windows 凭据管理器）

`auth/secure.rs` 封装 `keyring` crate（Windows 原生后端，`windows-native` feature），`auth/store.rs` 的
`AccountStore` 在读写盘的地方接入：

- `save()`：Yggdrasil / Microsoft 账户（离线账户没有真正的令牌，不参与）的 `accessToken` / `clientToken` /
  `msRefreshToken` 推进凭据管理器（条目名 `<accountId>:<字段名>`），成功后把 `accounts.json` 里这三个字段清空，
  标记 `secureStorage=true`；凭据管理器不可用或写入失败时，整个账户退回明文写盘（`secureStorage=false`）
- `load()`：反过来，`secureStorage=true` 的账户从凭据管理器把这三个字段读回内存（只在内存里，不回写明文到磁盘）
- **一次性迁移**：`load()` 时如果发现某个账户 `secureStorage=false` 但敏感字段非空（旧版本遗留的明文），且凭据管理器可用，立刻调用一次 `save()` 完成迁移——外置登录账户的令牌也会被这套迁移顺带处理掉，不用专门写外置登录的迁移代码
- `remove()` 删除账户时，先把该账户在凭据管理器里的条目删掉，避免留下孤儿凭据
- 凭据管理器是否可用（`secure::is_available()`，第一次调用时探测并缓存结果）通过 `get_system_info` 的 `secureStorageAvailable` 字段给前端，设置页"关于"区域据此提示"当前账户令牌未加密存储"

### 皮肤

- 外置登录（`auth/skin.rs`）：请求 `{API 根地址}/sessionserver/session/minecraft/profile/{无连字符 UUID}`，取 `properties` 里 `textures` 的值做 base64 解码，得到 `textures.SKIN.url`（`metadata.model = "slim"` 是纤细手臂）。`textures.CAPE` **不解析、不下载**：第三方皮肤站的披风不是 Mojang 官方发行的，按 Mojang 对第三方启动器的要求不能展示（哪怕只在启动器内可见），所以外置账户的 `SkinView.cape` 始终为空，前端 `resolveSkin` 也只在微软账户时才传披风。返回 204 / 404 视为没有皮肤
- 微软账户：皮肤/披风地址在登录（或续期）时就已经从 `minecraft/profile` 接口拿到，直接存在账户里（这是玩家在官方档案里合法拥有的披风，照常显示），不需要再请求任何接口，`skin.rs` 的 `microsoft_skin` 只是把这两个地址喂给和外置登录共用的贴图下载缓存函数
- 角色信息缓存 10 分钟（`cache\skins\profile-<哈希>.json`），网络失败时用上次的结果。贴图按地址的 SHA-1 缓存成 `cache\skins\<sha1>.png`，只接受 http(s)、PNG 文件头、2 MB 以内。贴图以 data URL 交给前端，canvas 和 WebGL 不会遇到跨域
- 离线账户和没有皮肤的外置账户显示**启动器自己画的占位形象**（`src/skin.ts` 的 `placeholderSkin()`）：不再打包 Mojang 的 Steve / Alex 默认皮肤贴图，而是运行时用 canvas 按标准 64×64 皮肤 UV 布局给头、身体、手臂、腿各填一块启动器蓝色系的纯色，正脸画两个像素眼睛，第二层（帽子、外套）区域保持透明。结果缓存成一张 data URL，3D 预览和头像共用，不需要网络。占位形象固定用经典（粗手臂）模型
- 头像（`Avatar.vue`）：用 canvas 取皮肤 (8, 8) 处 8×8 的头部，再叠 (40, 8) 处的帽子层，`image-rendering: pixelated` 放大。64×32 的旧格式皮肤帽子层完全不透明时按游戏的做法当作没有帽子。高清皮肤按宽度等比例取。不传 account 时（联机房间里的其他玩家）仍是字母头像

### 账户面板

`AccountPanel.vue` 取代了原来居中的账户对话框。点侧边栏底部的头像打开，面板贴着侧边栏停在窗口底部，宽约 50%、高约 58%（有最小和最大值），`transform-origin` 按触发元素的位置计算，所以是从头像那里弹出来的。点面板外的遮罩或按 Esc 关闭（添加表单打开时 Esc 先回到列表）。

- 左边是 3D 皮肤（`SkinViewer3D.vue`），右边是账户列表和添加表单。删除要连点两次
- skinview3d 用 `defineAsyncComponent` 按需加载，three.js 不进首屏的包。面板展开动画结束后才创建 WebGL，关闭时组件卸载，先 `dispose()` 再 `renderer.forceContextLoss()` 释放上下文
- 待机动画常驻，点一下模型挥手，“走两步”播放走路动画。界面动画关闭时不播放动作
- 首页的账户卡片只弹出切换用的小列表（和实例选择一样），底部的“管理账户”打开面板。没有账户时直接打开面板
- 外置账户的皮肤在 `refreshAccounts()` 时就开始拉取，面板里可以手动重新获取

## 模组加载器

### JSON 合并

`modloader::merge_json`：先取原版 JSON（`.glass-vanilla.json`），再把加载器的 profile 或 version.json 作为子版本合并进实例 JSON，去掉 `inheritsFrom` 和 `jar`，让实例 JSON 自包含。重装或更换加载器时总是从原版重新合并。

### Fabric / Quilt

从 meta 服务获取 profile JSON。版本列表用 `/versions/loader` 和 `/versions/game` 两个小接口并缓存。Fabric 走 BMCLAPI 镜像，Quilt 没有镜像。

### Forge / NeoForge

共用 `forge::run_modern`：

- 下载安装器，读取 `install_profile.json` 和 `version.json`
- libraries 走 maven 镜像；url 为空的库从安装器的 `maven/` 目录解出
- data 变量支持 `[maven 坐标]`、`'字面量'`、`/data/` 路径，以及 SIDE、MINECRAFT_JAR、ROOT 等内置变量
- processors 过滤掉 server 端，用实例对应的 Java 运行，主类从 jar 的 MANIFEST 读取；outputs 已存在且 SHA-1 正确时跳过
- `DOWNLOAD_MOJMAPS` 不让 Java 直连 Mojang，由启动器按下载源下载
- 1.12.2 及以前的旧安装器走 versionInfo + universal jar

### OptiFine

单独安装时参考 HMCL：用实例的 Java 运行安装器里的 `optifine.Patcher` 生成补丁库，再写 launchwrapper 版本 JSON。Patcher 没有界面，输入输出都是确定的文件路径，不用伪造 `.minecraft`，和版本隔离不冲突。与 Forge 共存时直接放进 mods。版本列表和下载固定走 BMCLAPI。

### 互斥规则

Forge、NeoForge、Fabric、Quilt 四选一。OptiFine 不能搭配 Fabric、Quilt（提示改用 OptiFabric），也不能搭配 NeoForge。愚人节版本不能装任何加载器。

### 版本列表缓存

`modloader/meta.rs`：内存加磁盘缓存（`cache\loader-meta\`，1 小时），网络失败时用过期缓存兜底。官方优先模式下官方和镜像同时请求，谁先成功用谁。同一个缓存键同时只发一个请求。前端在选好游戏版本后并行预取所有加载器的列表。

## 社区资源

- Modrinth API v2，用 facets 按类型、版本、加载器、分类过滤
- CurseForge API v1，gameId 432；classId：6 模组、4471 整合包、12 资源包、6552 光影、17 地图、6945 数据包
- 依赖：Modrinth 的 `required`、CurseForge 的 `relationType = 3`，递归最多 6 层。已安装的判断依据是 `glass-resources.json`，Modrinth 还会用 mods 里文件的 SHA-1 反查
- Modrinth 没有地图分类，地图只从 CurseForge 搜索
- 简介渲染：Modrinth 的 markdown 用 marked，CurseForge 的 HTML 用 DOMPurify 净化

### 整合包

- `.mrpack`：读 `modrinth.index.json`，按 dependencies 建实例并装加载器，下载 files（校验 sha1 / sha512，跳过 `env.client = unsupported`），解压 overrides 和 client-overrides
- CurseForge：读 `manifest.json`，用 `/v1/mods/files` 批量取下载地址。作者不允许第三方下载的文件（`downloadUrl` 为空）列出来让用户手动下载

### 解压安全

地图和 overrides 解压时，条目名先经 `enclosed_name()` 规范化，再拒绝绝对路径、盘符和 `..`，并检查目标在目的目录内。

## 愚人节版本

前后端各有一份名单（`src/aprilFools.ts`、`src-tauri/src/minecraft/april_fools.rs`），名单优先：

`15w14a`、`1.RV-Pre1`、`3D Shareware v1.34`、`20w14infinite`、`22w13oneblockatatime`、`23w13a_or_b`、`24w14potato`、`25w14craftmine`、`26w14a`

名单之外用规则兜底：类型为 snapshot、发布时间在 3 月 31 日到 4 月 2 日（UTC），并且 ID 不符合任何常规快照格式。`15w14a`、`26w14a` 这种格式和普通快照一样的只能靠名单，以后的新版本需要手动加进两份名单。

2013 年的 2.0 不在官方清单里，只显示为不能安装的条目，链接到 Wiki。

## 联机（EasyTier）

房间、邀请码、成员、局域网发现都由启动器实现（`src-tauri/src/multiplayer/`），网络层使用 EasyTier 官方程序，不链接、不修改、不随启动器分发。

### EasyTier 组件（`multiplayer/easytier.rs`）

- 固定 v2.6.4（GitHub Releases API `releases/latest`，2026-05-12 发布）。发布包 `easytier-windows-x86_64-v2.6.4.zip`，32 657 720 字节，SHA-256 `27af91e270e554709b048bd32327fefd2dfce5062ae1e8701af7550c6f525f84`（来自 API 的 `digest` 字段，并人工下载核对）
- 下载源：GitHub Releases 与 EasyTier 在 Gitee 上的同名仓库（`gitee.com/EasyTier/EasyTier/releases/download/v2.6.4/…`，人工核对与 GitHub 逐字节相同）。联机 → 设置 里选“GitHub 优先 / Gitee 优先”，失败时自动换另一个；用现有下载器和任务卡片显示进度
- 只解压 `easytier-core.exe`、`easytier-cli.exe`、`wintun.dll`、`Packet.dll`、`WinDivert64.sys`，逐个校验 SHA-256，先写到临时目录，全部通过后改名为 `<数据目录>\easytier\2.6.4\`。`easytier-web*.exe`（自建 Web 控制台）用不到，不解压
- 进入房间前，每次运行启动器后做一次完整 SHA-256 校验
- 升级：改 `easytier.rs` 里的版本、包名、大小、整包和逐个文件的 SHA-256，并核对命令行参数和 `easytier-cli -o json peer list` 的字段是否变化

### 提权与进程管理（`multiplayer/elevate.rs`）

虚拟网卡需要管理员权限，启动器本身不以管理员运行：

1. 启动器把启动参数写到 `easytier\run\launch-<id>.json`，用 `ShellExecuteExW` + `runas` 把**自己**以 `--pilot-easytier-host <文件>` 再启动一次（弹 UAC，`SW_HIDE`）。`main.rs` 遇到这个参数时不打开界面，直接进入托管模式。用户在 UAC 点“否”时 `ShellExecuteExW` 失败并返回 `ERROR_CANCELLED`（1223），界面提示“创建虚拟网卡需要管理员权限”
2. 托管进程（管理员）核对参数里的程序必须是安装目录下的 `easytier-core.exe`，且 SHA-256 与内置值一致，再以 `CREATE_NO_WINDOW` 启动它，标准输出 / 错误写入 `easytier-<id>.log`，并放进 `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` 作业对象（托管进程被强制结束时 easytier-core 也会被系统结束）
3. 托管进程每 300 ms 检查：easytier-core 自己退出 → 托管进程退出；出现 `stop-<id>` 文件 → 结束 easytier-core；启动器进程（启动时传入的 PID，用 `SYNCHRONIZE` 打开）已退出且不存在 `keep-<id>` 文件 → 结束 easytier-core
4. 启动器保存 `ShellExecuteExW` 返回的托管进程句柄，用来检测意外退出（显示退出码和日志最后几行）。退出房间时写 `stop-<id>`，等托管进程退出（最多 5 秒），超时再尝试 `TerminateProcess`

这样做是因为非管理员进程能否 `TerminateProcess` 一个管理员进程没有文档保证，而托管进程结束自己的子进程一定可行，启动器只需要写文件。

“关闭启动器时自动退出房间”：开启（默认）时启动器退出会写 `stop-<id>`；关闭时存在 `keep-<id>`，房间保留，`run\session.json` 记下会话，下次启动时如果 RPC 还能访问就接管（没有进程句柄，退出房间时只写停止文件，然后等 RPC 不再响应）。

### 命令行参数（以 v2.6.4 源码 `easytier/src/core.rs`、`easytier-cli.rs` 为准）

- 房主：`--network-name <随机> --network-secret <随机> --peers <服务器>… --ipv4 10.218.118.1/24 --hostname <昵称> --instance-name PilotLauncher --rpc-portal 127.0.0.1:<空闲端口>`
- 房客：同上，但 `--ipv4` 换成 `--dhcp true`（EasyTier 的 DHCP 从已有节点的网段里挑一个没用的地址，所以房客会落在 10.218.118.0/24）
- 监听端口用默认值（11010 等），不需要 `--dev-name`
- 状态：每 2 秒运行 `easytier-cli -p 127.0.0.1:<端口> -o json peer list`。输出是数组，字段 `ipv4 / hostname / cost / lat_ms / tunnel_proto / nat_type / id …`；本机一项 `cost` 为 `Local`，其余为 `p2p` 或 `relay(n)`；公共服务器没有 `ipv4`，不显示。连续 5 次查询失败或托管进程退出视为 EasyTier 已退出

网段 10.218.118.0/24 避开了 EasyTier 默认 DHCP 网段 10.126.126.0/24 和文档示例 10.144.144.0/24。

### 邀请码（`multiplayer/invite.rs`）

`PL-` + base64url（无填充）编码的 `JSON + SHA-256 前 2 字节`。JSON：`{"v":1,"r":房间名,"n":network-name,"s":network-secret,"p":[服务器…]}`。允许夹在一段文字里粘贴。和陶瓦的 `U/XXXX-…` 邀请码不通用。

### 局域网世界（`multiplayer/lan.rs`）

Minecraft 对局域网开放后每 1.5 秒向 `224.0.2.60:4445` 组播 `[MOTD]描述[/MOTD][AD]端口[/AD]`。客户端把**数据包来源 IP** 和 AD 里的端口拼成地址，所以 AD 里只能放端口。

- 房主：用 `socket2` 设置 `SO_REUSEADDR` 后绑定 `0.0.0.0:4445`（游戏的多人游戏页面也会绑定这个端口），在默认网卡和虚拟网卡上加入组播组；只接受来源是本机地址的公告（能 `bind` 到来源 IP 即为本机）。6 秒没收到视为世界已关闭
- 房主：在 `10.218.118.1:47110` 上提供 `GET /pilot/room`，返回 `{"room","host","world":{motd,port}|null}`
- 房客：每 2 秒请求一次；连续 3 次失败视为联系不上房主。有世界时在本机 `0.0.0.0:<房主端口>`（被占用则随机）开 TCP 转发到 `10.218.118.1:<端口>`，只接受本机发起的连接；每 1.5 秒向 `224.0.2.60:4445` 发 `[MOTD]房主的描述[/MOTD][AD]本地端口[/AD]`（TTL 1）。游戏看到的地址是“本机 IP:本地端口”，经转发连到房主。房间页同时显示 `10.218.118.1:<端口>` 作为手动地址

### 服务器

保存在 `settings.json` 的 `mpServers`。创建房间时使用所有启用的服务器（最多 8 个），写进邀请码；房客直接使用邀请码里的服务器。延迟检测（`mp_test_servers`）只对 tcp / ws / wss 做 TCP 连接计时，udp / quic / wg 显示“无法检测”。

默认服务器：EasyTier 官方的 `public.easytier.top` 现在是指向 `public.easytier.cn` 的 CNAME，后者 NXDOMAIN（2026-12-08 用 Google 与 AliDNS 的 DoH 查询），官方 GUI 也已不再预置公共服务器。预置的是 EasyTier 官方讨论区 Discussion #1848 里社区成员公开的 `tcp://et-hk.clickor.click:11010`（DNS 可解析，开发环境无法测试 TCP 连通性），界面上注明由社区提供、不保证稳定。

### 许可证合规

EasyTier 是 LGPL-3.0。启动器下载未修改的官方二进制，作为独立进程运行，只通过命令行参数和 `easytier-cli` 交互；联机页底部和 `THIRD_PARTY_NOTICES.md` 注明来源、许可证和“未修改”。

## 界面

- 液态玻璃：`v-refract` 按元素尺寸生成位移贴图，通过 `backdrop-filter: blur() url(#filter) saturate()` 做边缘折射。长列表用不带 `backdrop-filter` 的轻量玻璃，避免滚动卡顿。设置里可以关掉折射
- 背景：`AmbientBackground.vue` 用 CSS 和 SVG 绘制，动画只改 `transform`。离开首页时暂停，系统开启"减少动画"时不动
- 窗口：无边框，自绘标题栏，背景用 Windows 11 的 Mica / Acrylic

### 动效

所有动效只改 `transform` 和 `opacity`，曲线统一用 `base.css` 里的 `--spring`、`--spring-soft`、`--ease-out`。

- 页面切换：淡入加轻微上移和缩放（去掉了原来的 `filter: blur`）。页面里带 `.stagger` 的容器，前 12 个子元素在进入时错开 30 ms 入场，总时长控制在页面过渡的 0.55 秒以内，`--i` 可以手动指定序号
- 列表：`TransitionGroup name="list"` 按 `--i` 错开进入，`.list-move` 让重排也走弹簧
- 侧边栏：指示块弹簧移动，每次切换时内层重新挂载，播放一次“拉伸再回弹”；图标悬停上浮，选中时弹一下
- 对话框：`GlassDialog` 记下最近一次 pointerdown 的位置（`motion.ts`），把 `transform-origin` 设到那里，从点击处缩放弹出
- 启动按钮：图标区叠了三层（播放、进度环、运行中），按阶段切换。阶段由后端的 preparing 消息推出来：有补全文件或 Java 下载任务时是“下载文件”，消息是解压本地库或启动游戏进程时是“启动中”，其余是“准备中”。下载阶段进度环按任务进度画弧，其余阶段是一段旋转的弧。从准备进入运行时放一次光晕和 12 个粒子，运行中图标外有一圈缓慢的心跳
- 任务卡片：进行中的进度条有流光（`.progress.flowing`），完成时勾号弹出并扩散一圈，只对 3 秒内完成的任务播放
- 数字：`AnimatedNumber.vue` 用 requestAnimationFrame 在 0.45 秒内从旧值滚到新值，用在下载速度、百分比、内存、清理大小
- 卡片：`.lift` 悬停抬起 2 px，叠一层只改透明度的高光

关闭：设置 → 外观 → 界面动画（`settings.json` 的 `uiAnimation`，默认开）。关闭时 `<html>` 加 `.no-motion`，所有过渡和动画的时长改成 0.01 ms（Vue 的 Transition 仍能正常结束），JS 驱动的动效（数字滚动、粒子、皮肤动作）开始前检查 `motionOn()`。转圈、不确定进度条和启动按钮的进度环（`.keep-spin`）保留；内置背景的流动由“背景动画”单独控制，不受影响。系统开启“减少动画”时效果相同。

## 清理

`cleanup.rs`，命令 `scan_cleanup`（只统计）和 `run_cleanup(categories)`（删除）。前端只传类别 id，要删的文件每次都由后端重新算，不接受路径。

| 类别 | 内容 | 默认 |
| --- | --- | --- |
| `cache` 启动器缓存 | `cache\` 下除 `skins\` 以外的全部内容（版本清单、`loader-meta\`、地图和整合包下载残留、OptiFine 安装器、安装器临时目录、已解压的 EasyTier 安装包）；`runtime\`、`authlib\`、`libraries\`、`assets\` 和实例目录顶层及 mods / resourcepacks / shaderpacks 里的 `*.part`、`*.glass-tmp`；`libraries` 里 Forge / NeoForge 的 `*-installer.jar` | 勾选 |
| `logs` 游戏日志 | `versions\<实例>\logs\` 下的所有文件。启动器自己不写日志文件 | 勾选 |
| `crash` 崩溃报告 | `versions\<实例>\crash-reports\`，实例目录下的 `hs_err_pid*.log`、`replay_pid*.log` | 勾选 |
| `components` 旧组件 | 没有实例需要的 Java 运行时；`easytier\` 下当前版本和 `run\` 以外、名字以数字开头或是 `.old-` / `.install-` 的目录；已停用的陶瓦联机目录 `terracotta\`（整个删除，启动器不会自动删它） | 不勾选 |

Java 运行时的判断：

- 遍历所有实例，用 `load_resolved` 取 `javaVersion`。组件目录存在就保留这个组件；不存在时（启动器会按主版本兜底，可能装在别的组件名下）保留这个主版本的所有运行时。没有组件名的按主版本保留
- 全局设置和每个实例手动指定的 Java 如果在 `runtime\<组件>\` 里，保留该组件
- 版本链读不全时退而看实例 JSON 和父版本 JSON 里的 `javaVersion`，还是读不到就整个跳过 Java 清理；实例设置读不出来也跳过。没装完的实例（没有版本 JSON）现在启动不了，不参与判断
- 没有 `.glass-runtime.json` 标记的目录（下载到一半或别的程序放的）不删。删除时先删标记文件，标记删不掉就保留整个目录，这样即使中途有文件被占用，也不会留下一个“看起来完整”的运行时

安全措施：不跟随符号链接和目录联接；单个文件删除失败（被占用、只读去掉属性后仍失败）只计数；有任务进行中时 `run_cleanup` 直接拒绝（下载中的 `.part`、安装器临时目录不能动），扫描结果里 `busy` 为 true 时前端禁用清理按钮；正在运行或正在启动的实例跳过日志和它目录里的 `.part`；有游戏在运行时不清理 Java；联机组件正在安装时不清理旧版本。勾选了旧组件时清理前会再弹一次确认，列出要删的组件。

## v0.3.0 新功能实现

### 开场动画

重做之后不再有"只播一次"的标记（`Settings` 里原来的 `splash_shown` 字段已经整个删掉），`src/components/SplashScreen.vue` 每次启动都会完整播一遍，而且**没有任何跳过方式**（没有点击/Esc/跳过按钮，也不读取 `uiAnimation` 开关或系统 `prefers-reduced-motion`，这两个设置只在界面其它地方——页面切换过渡、`AmbientBackground` 等——继续生效）。架构：`App.vue` 现在始终挂载主 shell（`TitleBar` + `SideNav` + 页面内容），`store.init()`（后端初始化、设置加载）在 `onMounted` 里照常并行调用，不等开场动画；`SplashScreen` 作为盖在主 shell 上面的一层 `position: fixed` 遮罩（`z-index: 500`）单独渲染在模板最后，纯视觉层，播完就把自己从 DOM 里摘掉，露出早已挂载好、早已初始化的主界面。

状态机 `phase: 'pending' | 'box-in' | 'ring-spin' | 'done'`（第十轮：去掉了 sweep 和 fade-out，只保留立方体入场和圆环转圈两段），`src/components/SplashScreen.vue` 用 `setTimeout` 按顺序切换：

- `box-in`（0.45s）：正六边形（128.17×148px，和图标的等距立方体投影轮廓朝向一致）从 `scale(0.04)` 弹性放大到 `scale(1)`，配 `opacity` 淡入，用 `base.css` 的 `--spring`。结构上拆成两层：外层 `.box` 只负责定位/transform动画/`filter: drop-shadow`投影，内层 `.hex`（`.box` 的子元素）只负责六边形 `clip-path` 裁剪——不再把 clip-path 和 filter 叠在同一个元素上（早期版本这样写过，曾在部分 Chromium/WebView2 版本上导致立方体在动画中整体不可见）。`.hex` 内部由三个 `clip-path` 菱形瓦片（`.face-top` / `.face-left` / `.face-right`）无缝拼接，组成一个"有光照层次的立方体"：顶面 `#FAFBFF`（最亮）、左侧面 `#B5C4F9`、右侧面 `#7B95F5`（最暗），三个值都是拿 `src-tauri/icons/icon.png` 实际采样到的背景蓝（取其平均色 `#5a7bf2`）分别和白色按 97%/55%/20% 的比例混出来的，不是凑的数字
- `ring-spin`（0.95s）：六边形外面出现一个**实心细圆环**（222px，3px 纯色实心描边，不是虚线——早期用 CSS `border-dashed`/SVG `stroke-dasharray` 都试过，虚线在旋转动画叠加时容易出现圆周渲染不稳定，改成实心边框后不再有这个问题），`transform: scale() rotate()` 单个 `@keyframes` 里从 `rotate(0deg)` 走到 `rotate(360deg)`，正好转一圈，大小不变。转完整一圈后**直接调用 `finish()` 结束整段动画**——第十轮起不再有 sweep（扫光）和 fade-out（淡出）这两段：之前几轮反复出现"动画末尾方块/圆环跑位到角落"的问题，用户明确要求去掉这些额外阶段，只保留立方体入场和圆环转圈，问题自然没有了复现的空间（整个动画全程 `.box`/`.ring` 的 `transform` 里只有固定不变的 `translate(-50%,-50%)` 居中项和逐渐变化的 `scale`/`rotate`，没有第二个会变化的位移量）

全程背景是启动器图标的主色蓝（`#5a7bf2`，取自 `src-tauri/icons/icon.png` 渐变色的平均值，直接写死在 CSS 里，不跟随深浅色主题），完全盖住下面的液态玻璃背景。两段时长（box-in 0.45s + ring-spin 0.95s）总共 1400ms。不需要像之前几轮那样精确到毫秒级设计多阶段过渡——第十轮重写后的目标是"简单、不容易出渲染问题"优先于"视觉效果精确复刻"。不渲染任何"跳过"分支——组件挂载即 `play()`，不等 `store.settings`，也不读取任何动画相关设置。

设置 → 外观的按钮改成"预览开场动画"（`previewSplash()`，`store.ts` 新增 `splashPreviewSeq` 计数器），点击后 `App.vue` 的 `watch` 侦测到计数变化就把 `splashDone` 重置、`splashKey` 自增强制重新创建 `SplashScreen` 组件，在当前窗口里立刻重放一遍——不需要重启，也不需要"只播一次"那套标记了。

### 中文 / 拼音搜索

**2a 拼音搜索现有内容**（`src/pinyin.ts`）：核心是一个 `PINYIN_MAP: Record<string, string>`，单字到全拼（小写无声调）的精简映射表，只收录启动器界面里实际会用到的高频字（版本类型、实例管理、设置项、更多页等词汇拆出来的汉字去重），故意不引入完整拼音库。`pinyinMatch(text, query)` 依次尝试：原文 `includes`、全拼 `includes`、首字母 `includes`（取每个识别到的字的拼音首字母拼起来）；`text` 为空/null 时不会抛错。查表时按字符一个个来，查不到的字直接跳过（既不参与全拼也不参与首字母），这样"退化为只参与原文匹配"是自然发生的，不需要额外分支。

接入点：`GlassSelect.vue` 的选项过滤（覆盖了加载器版本、Java 列表、分类、排序等所有用到这个下拉框的地方）、`InstancesPage.vue` 的实例搜索、`InstanceDetail.vue` 的资源筛选、`DownloadPage.vue` 的游戏版本筛选（同时匹配版本号和"正式版/快照"等子标题文字）。

**2b 模组资源别名翻译**（`src/modAliases.ts` 静态表 + `src-tauri/src/mcmod_search.rs` 联网兜底）：`MOD_ALIASES` 是一个 `{ zh: string, aliases: string[], keywords: string[] }[]` 数组（第三轮修正把原来耦合在一个字符串里的中文名拆成了独立的 `zh` 字段，`aliases` 专职中文俗称匹配，`keywords` 专职英文关键词，互不耦合），目前收录约 120 条高频模组/整合包，覆盖性能优化、建筑辅助、科技、魔法、冒险、UI/HUD、着色器、常见整合包等类别。`translateModKeyword(input)`（中文 -> 英文方向，供搜索框翻译用户输入）先找精确匹配（对 `zh` 或 `aliases`，忽略大小写），找不到再找子串匹配（用户输入是某个 `zh`/别名的子串，或反过来），命中就把 `keywords` 用空格拼成一个查询串返回；完全没命中就原样返回用户输入。

反方向的 `findChineseName(title)`（英文 -> 中文方向，供结果列表反查显示用）：拿搜索结果返回的英文标题去匹配所有条目的 `keywords` 字段，先找完全相等（忽略大小写/首尾空格），没有精确匹配再按"整词边界"（`new RegExp(\`\\b...\\b\`, 'i')`，不是裸 `includes`）做子串匹配，这样像 `"SkyFactory 4"`、`"All the Mods 9"` 这种带版本号后缀的标题也能命中，同时避免 `"Create"` 误命中 `"Createrim"` 这种中间没有词边界的无关标题；多个候选命中时优先选匹配到的 `keyword` 更长的那条。两个方向各自用 `Map` 做结果缓存，整个过程是纯本地字典查找，不发任何网络请求，不会拖慢结果列表渲染。`CommunityBrowser.vue` 的结果卡片里：反查命中就把中文名放到主标题位置、原始英文标题挪到下面一行小字（复用 `.rc-meta` 的字号/颜色，没有生造新样式）；没命中就还是只显示英文名，和之前完全一样。

这张表仍然定位为"最常见模组的快速命中表"，可以继续往 `MOD_ALIASES` 数组里加条目，但原则不变：只收录最高频、最确定的官方中文名或国内社区常见叫法，拿不准的中文俗称宁可不收录，不编造。

长尾模组交给联网查询兜底：`CommunityBrowser.vue` 的 `search()` 里，静态表没命中、且用户输入含中文字符（`hasChinese()`，正则判断 CJK 统一汉字区）时，才调用新的 `api.lookupModChineseName(keyword)`（对应后端 `lookup_mod_chinese_name` 命令）去查 MC 百科。后端 `mcmod_search.rs`：

- 请求 `https://search.mcmod.cn/s?key=<keyword>&filter=0`（MC 百科没有公开 API，这是搜索页），用自己写的 `percent_encode()` 逐字节百分号编码，不引入 url-encode crate
- 用纯字符串扫描（不引入 html 解析 crate，也不引入 regex crate）从返回文本里找形如 `" (English Name)"` 的片段：扫到 `" ("` 就找最近的 `")"`，取中间内容；内容要"看起来像模组名"——必须含英文字母、只能是 ASCII 字母数字和 `'-:._&+!/` 这类常见符号、不超过 50 字符、词数不超过 8 个，否则判定为介绍文字直接丢弃；按出现顺序去重，最多留 3 个候选
- `core: &Core` 新增 `mcmod_cache: McmodCache` 字段（`Mutex<HashMap<String, (Instant, Vec<String>)>>`），查过的关键词（包括查不到的）缓存 1 小时，避免重复请求
- 单次请求 `.timeout(Duration::from_secs(4))`；网络错误、超时、非 2xx、没匹配到任何结果——任何一种失败都在 `lookup()` 内部用 `unwrap_or_default()` 吞掉，返回空 `Vec`，不 `bail!` 到调用方、不让命令返回 `Err`

前端拿到候选词后拼接方式和静态表命中时一致（空格拼成一个查询串一起搜，候选词在前、用户原始输入在后）；查询本身包一层 `withTimeout(..., 4000)` 兜底，失败/超时都直接退回用户原始输入，不报错、不提示、不阻塞界面，搜索框只在查询期间显示一个不遮挡页面的小转圈（`.spinner.mini`）。`CommunityBrowser.vue` 的 `search()` 本来就有 `seq`/`my` 防抖去重机制，联网查询这一步也纳入同一个序号判断，避免用户连续输入时旧请求的结果盖掉新请求。

已知限制：MC 百科随时可能改版，一旦搜索结果条目的 HTML 渲染方式变了（拆了标签、换了括号样式），这里的字符串扫描会直接失效——但只是"安静地查不到"，不会报错也不会崩，等效于这次联网查询没发生过。也没有做真正的 HTML 解析，候选英文名如果正好被标签从中间打断会匹配不到；也没有验证候选词和当前搜索词真的是同一个模组，极端情况下可能命中页面上其它不相关的英文名，这是"尽力而为"的兜底查询，不追求 100% 准确。

### 更新检查

后端 `update_check.rs`：`check(core)` 请求 `https://api.github.com/repos/tuxi000/PilotLauncher/releases/latest`（走 `core.http`，即 `download::build_client()` 生成的客户端，带 UA），403/429（限流）或其它非 2xx 直接 `bail!`，草稿/预发布也跳过。版本号比较 `version_gt(a, b)` 手写实现，不引入 semver crate：去掉开头的 `v`/`V`，按 `.`/`-`/`+` 切段，每段只取开头的连续数字字符（非数字直接截断，比如 `"0.3.0-beta"` 的第三段解析成 `0`），逐段比较，段数不一致的按 0 补齐，只处理 `x.y.z` 这种形式。

触发时机：`lib.rs` 的 `setup()` 里，`settings.check_updates` 为真时 `tauri::async_runtime::spawn` 一个任务，`sleep(4s)` 后调用 `update_check::check`，有新版本才 `emit("update-available", info)`，不阻塞启动；失败或没有新版本都只 `eprintln!`，不打扰用户。手动点击走 `commands::check_for_update`，前端 `checkForUpdateNow()`（`store.ts`）无论成功失败都给反馈："已是最新版本" / "检查失败，请稍后重试" / 发现新版本时的 toast。

UI：设置页顶部的卡片（有更新时才显示，复用资源详情页同一个 `markdown.ts` 的 `renderBody` 渲染发布说明）+ 侧边栏"更多"图标右上角的小圆点（`SideNav.vue`，和联机房间状态点同一套 CSS）。点"查看发行页"用现有的 `open_url` 命令在系统浏览器打开 `html_url`，不在应用内下载替换。

### 更多页 · 自定义下载文件

`src/pages/MorePage.vue` 三块：帮助链接卡片（点击走 `open_url`）、自定义下载表单、反馈入口（跳 GitHub Issues）。

自定义下载走新的后端模块 `custom_download.rs`：

- 目标目录 `CustomTargetKind`：`Mods` / `Resourcepacks` / `Shaderpacks`（分别对应实例目录下的 `mods` / `resourcepacks` / `shaderpacks`）、`Config`（`config`）、`Save`（`saves/<存档名>`，存档名校验不含 `/`、`\`、`..`）。这几个子目录名和 `instance.rs` 的 `SUBDIRS` 常量一致。
- 文件名解析：先用 `filename_override`（用户手动填的），否则 `HEAD` 请求一次目标 URL，读 `Content-Disposition`（支持 `filename="x"` 和 `filename*=UTF-8''x` 两种写法）；都没有就从 URL 最后一段猜，手写了一个极简的百分号解码（找不到就原样保留对应字节，不会崩）。文件名统一过一遍 `community::safe_file_name` 清洗（拒绝路径穿越、非法字符），这是复用已有的校验函数，不是重新写一套规则。
- 安全检查（类型匹配）：下载完成后比较实际扩展名和目标文件夹的"期望扩展名"（`mods` 期望 `.jar`，`resourcepacks` / `shaderpacks` 期望 `.zip`，`save` / `config` 不做检查）。不一致时只通过 `custom-download-warning` 事件提示一句话（前端转成 toast），不阻止下载、不删除已下载的文件、也不需要用户二次确认——按需求"宁可少拦截"。前端在提交前也会用猜到的文件名做一次同样的预判，展示一句不阻塞的警示文字。
- 进度复用现有任务机制：`core.tasks.create` + `spawn_task` + `download::download_all`，和模组安装、Java 下载走的是同一套 `TaskHandle`，所以进度一样会出现在"下载 → 任务"卡片里，`kind` 标成 `"custom_download"`（`store.ts` 的任务完成提示 `notable` 列表加了这一项,所以成功/失败也会弹 toast）。

前端 `GlassSelect` 复用了已有的实例选择（参考 `ImportDialog.vue` 的 `instanceOptions` 写法）和存档选择（参考 `ResourceDetail.vue` 安装数据包时的 `saveOptions` + `api.listSaves` 写法），没有发明新的选择器组件。

## 已知限制

- 只支持 Windows x64
- 微软正版登录需要自己配置经 Mojang 批准的 Client ID（见"微软正版登录"一节），没配置时该功能禁用，离线 / 外置账户也因此无法添加（见"正版资格"）
- 账户令牌默认存进 Windows 凭据管理器；凭据管理器不可用时才会退回明文存 `accounts.json`
- Java 8 不支持 `@argfile`，classpath 特别长时可能超过 Windows 命令行长度上限（原版不会碰到）
- 1.5 以前没有安装器的 Forge 不支持
- OptiFine 单独安装时如果只能用官方 `launchwrapper:1.12`，只能在 Java 8 上运行
- CurseForge 的文件列表只取最近 50 个
- `mods.toml` 是极简解析，读不到名称时显示文件名
- zip 只支持 deflate，用 LZMA 等压缩的地图会解压失败
- 联机需要管理员权限（UAC）；Windows 防火墙可能拦截虚拟网卡（公用网络）上的入站连接，启动器只提示、不改规则
- 联机延迟来自 EasyTier 的 `lat_ms`，服务器延迟只是 TCP 连接耗时；UDP 类服务器无法检测
- 一台电脑同时只能在一个房间里；房客侧的局域网转发只在启动器运行时有效
- 离线账户只显示统一的占位形象，不会和游戏内看到的默认皮肤一致（游戏里离线账户仍然会按自己的规则显示 Mojang 默认皮肤）
- 离线账户不能设置自定义皮肤
- 3D 皮肤预览需要 WebGL，显卡驱动不支持时面板里只显示头像
- 清理时日志文件如果被别的程序占用会跳过，只在结果里计数
- 拼音映射表是精简版，多音字只取最常用的一个读音，个别词可能搜不出来；没收录的汉字退化为只参与原文匹配
- 模组别名静态表只收最常见的二十多条，长尾模组交给 MC 百科联网查询兜底；联网查询依赖 mcmod.cn 搜索页目前的文本格式，对方改版就会安静失效，退回原样搜索
- 中文别名/拼音候选词是拼成一个查询串一起搜，不是对每个候选词分别发请求再取并集，复杂场景（比如一个词同时匹配多个风马牛不相及的别名）效果会打折扣
- 自定义下载的文件类型校验只是扩展名提示，不读文件内容魔数，也不会在类型不符时拦截用户
