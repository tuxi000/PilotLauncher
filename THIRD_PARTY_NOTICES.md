# 第三方素材与服务声明

PilotLauncher 的**源代码**以 [MIT 许可证](LICENSE) 发布。以下素材和服务**不属于** MIT 许可的范围，版权归各自所有者。

> NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.
> 本项目不是 Minecraft 官方产品，未经 Mojang 或 Microsoft 批准，也与它们没有关联。

## 仓库中包含的素材（`src/assets/icons/`）

| 文件 | 内容 | 版权 / 许可 |
| --- | --- | --- |
| `grass.png`、`command_block.png`、`cobblestone.png`、`gold_block.png`、`anvil.png`、`optifine.png`、`stone.png`、`diamond.png`、`redstone.png`、`amethyst.png` | 用 Minecraft 原版 16×16 方块贴图渲染的等距方块图标 | 贴图 © Mojang Studios / Microsoft。仅用作启动器界面图标，本项目不对其主张任何权利，**不适用 MIT 许可**。如权利人要求，将立即移除。 |
| `fabric.png` | FabricMC 的项目图标 | 归 FabricMC 项目所有 |
| `neoforge.png` | NeoForged 的项目 logo（去掉底板） | 归 NeoForged 项目所有 |
| `quilt.png` | QuiltMC 官方 logo（[QuiltMC/art](https://github.com/QuiltMC/art)） | CC0 1.0 |

“Minecraft” 是 Mojang Synergies AB 的商标；Forge、NeoForge、Fabric、Quilt、OptiFine 等名称归各自项目所有，在本项目中仅用于说明兼容性。

## 运行时下载、不随仓库分发的程序

| 程序 | 用途 | 许可 |
| --- | --- | --- |
| [EasyTier](https://github.com/EasyTier/EasyTier) v2.6.4（© EasyTier 贡献者） | 联机功能的网络层。启动器在用户点击安装时从 [GitHub Releases](https://github.com/EasyTier/EasyTier/releases/tag/v2.6.4) 或 EasyTier 在 [Gitee](https://gitee.com/EasyTier/EasyTier/releases) 上的同名仓库下载官方发布包 `easytier-windows-x86_64-v2.6.4.zip`（SHA-256 `27af91e270e554709b048bd32327fefd2dfce5062ae1e8701af7550c6f525f84`），校验后原样解压其中的 `easytier-core.exe`、`easytier-cli.exe`、`wintun.dll`、`Packet.dll`、`WinDivert64.sys`，**未做任何修改**；启动器只通过命令行参数启动它、通过 `easytier-cli` 查询状态，不链接、不随启动器分发。源代码见其仓库 | [LGPL-3.0](https://github.com/EasyTier/EasyTier/blob/main/LICENSE) |
| [authlib-injector](https://github.com/yushijinhun/authlib-injector) | 外置登录 | AGPL-3.0 |
| Mojang 官方 Java 运行时、Minecraft 游戏文件 | 运行游戏 | 归 Mojang / Microsoft 所有，按需从官方或镜像下载 |

## 使用的在线服务

- [BMCLAPI](https://bmclapidoc.bangbang93.com/)（bangbang93）：游戏文件、Java、加载器镜像
- [MCIM](https://www.mcimirror.top/)：Modrinth / CurseForge 镜像
- [Modrinth](https://modrinth.com/)、[CurseForge](https://www.curseforge.com/)：社区资源

## 设计参考

设计思路参考了 [PCL](https://github.com/Meloong-Git/PCL)（龙腾猫跃）、[HMCL](https://github.com/HMCL-dev/HMCL) 与 LauncherX，没有复制它们的代码或素材。

## 依赖库

前端（npm）与后端（Rust crates）依赖各自遵循其许可证，详见 `package-lock.json` 与 `src-tauri/Cargo.lock` 中列出的包。

账户面板的 3D 皮肤预览使用 [skinview3d](https://github.com/bs-community/skinview3d)（MIT，© Haowei Wen 等贡献者），它基于 [three.js](https://github.com/mrdoob/three.js)（MIT）。

微软正版登录用到的两个新依赖：

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| [tauri-plugin-opener](https://github.com/tauri-apps/plugins-workspace)（及前端的 `@tauri-apps/plugin-opener`） | 用系统默认浏览器打开微软登录页面 | Apache-2.0 OR MIT |
| [keyring](https://github.com/open-source-cooperative/keyring-rs) | 把账户令牌存进 Windows 凭据管理器 | MIT OR Apache-2.0 |
