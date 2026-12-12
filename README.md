<div align="center">

# PilotLauncher

一个简洁、现代的 Minecraft Java 版启动器

简体中文 | [English](README_EN.md)

[![Build](https://github.com/tuxi000/PilotLauncher/actions/workflows/build.yml/badge.svg)](https://github.com/tuxi000/PilotLauncher/actions/workflows/build.yml)
[![Release](https://img.shields.io/github/v/release/tuxi000/PilotLauncher?include_prereleases)](https://github.com/tuxi000/PilotLauncher/releases)
[![License](https://img.shields.io/github/license/tuxi000/PilotLauncher)](LICENSE)

</div>

<!-- 截图：把截图放进 docs/images/ 后取消下面这行的注释 -->
<!-- ![PilotLauncher](docs/images/home.png) -->

## 简介

PilotLauncher 是一个用 Tauri（Rust + Vue）写的 Minecraft 启动器，界面简洁，带有半透明的玻璃质感。

装游戏、配 Java、装模组加载器、找模组和整合包、和朋友联机，这些常用的事情都能在启动器里直接完成，不用另外去网站下载、手动放文件。

目前只支持 Windows。

> **PilotLauncher 是个人独立开发的第三方启动器**，不是 Minecraft 官方产品，与 Mojang Studios、Microsoft 没有任何关联，也没有得到它们的认可或批准。启动器本身不包含 Minecraft 游戏文件，游戏文件在安装时从 Mojang 官方服务器（或你选择的 BMCLAPI 镜像）下载。

## 功能

**游戏与 Java**
- 安装正式版、快照、远古版本和愚人节版本
- 根据游戏版本自动下载对应的 Java（Mojang 官方运行时），也可以指定本机已有的 Java
- 每个实例的模组、存档、配置互相独立（版本隔离）
- 下载源可选官方或 BMCLAPI，也可以设成官方优先、失败时自动换镜像
- 点了启动后，首页会多显示一会儿"启动中"，等游戏窗口差不多出来了再显示"运行中"（默认 8 秒，可以在设置里改，设成 0 就是立刻显示）；游戏中途崩溃会马上提示

**模组加载器**
- 支持 Forge、NeoForge、Fabric、Quilt、OptiFine
- 新建实例时直接选，已有的原版实例也能补装
- 装 Fabric 时默认一起装好 Fabric API，Quilt 对应装 QFAPI

**社区资源**
- 从 Modrinth 和 CurseForge 搜索、下载模组、整合包、资源包、光影包、数据包和地图
- 按实例的游戏版本和加载器自动筛选能用的文件，前置模组会列出来一起装
- 数据包装进你选的存档，地图自动解压到 saves
- 地图页可以一键打开 [Minecraft Maps](https://www.minecraftmaps.com/) 找地图，下载的 zip 拖进启动器窗口即可导入到实例存档
- 支持 MCIM 镜像，国内下载更快
- 整合包支持 Modrinth（.mrpack）和 CurseForge 两种格式，也能导入本地文件
- 实例详情里可以看已装的模组，启用、禁用或删除

**账户**
- 微软正版登录：走微软官方的设备码登录流程，启动器不接触你的密码；登录时会确认这个账户拥有 Minecraft Java 版，没有的话不会保存。本项目的应用 ID 已经通过 Mojang 审核，Releases 里的版本可以直接使用。自己编译时需要填自己申请并获批的 `msaClientId`，见下面"从源码构建"
- 离线登录，以及外置登录（authlib-injector，可以用 LittleSkin 等皮肤站账户）：从 v0.5.0 起，**必须先在启动器里登录一个拥有 Minecraft Java 版的微软账户才能使用**。没有有效的正版微软账户时，不能添加离线或外置账户；已经添加过的离线 / 外置账户会标上"需要正版验证"，仍然可以选中和删除，但不能用来启动游戏
- 点左下角的头像打开账户面板，能拖着转动皮肤的 3D 模型。外置登录显示皮肤站上的皮肤（不显示第三方披风），微软账户显示官方档案里的皮肤和披风，离线账户显示启动器自己画的占位形象（不内置 Mojang 的默认皮肤）。点“动作”可以让角色跑步、潜行、挥拳、飞行、点头、鞠躬、坐下，或者跳舞、转圈、后空翻、原地蹦迪、扭秧歌
- 首页的账户卡片可以直接切换账户，头像用的是皮肤的头部

**联机**
- 启动器自己实现房间、邀请码和成员列表，网络层使用 [EasyTier](https://github.com/EasyTier/EasyTier) 官方程序（首次使用时下载，不做修改）
- 房主创建房间后把邀请码发给朋友，朋友粘贴就能加入，不需要自己配置服务器；邀请码里已经带了服务器地址
- 房主在游戏里“对局域网开放”后，房客的“多人游戏”列表里会直接出现这个世界
- 成员列表显示昵称、虚拟 IP、延迟和直连 / 中继；可以管理服务器、收藏常用房间
- 从这一版起不再使用陶瓦联机，**邀请码和 HMCL、PCL CE 不再通用**
- 使用虚拟网卡，进入房间时需要在“用户账户控制”窗口里同意管理员权限

**界面**
- 半透明的玻璃质感界面，深色、浅色跟随系统
- 七种背景配色、三种背景样式可选，也可以换成自己的图片
- 游戏内存设置旁边实时显示整台电脑的内存占用
- 游戏日志实时查看，崩溃时给出常见原因的提示
- 界面动画可以在设置里关掉，系统开启“减少动画”时也会自动关掉

**清理**
- 设置里可以扫描并清理启动器缓存、游戏日志、崩溃报告和没有实例在用的旧 Java，清理前列出每一类占多少空间
- 只删这几类文件，存档、模组、配置、资源包和截图不会动

**便携**
- 游戏文件和启动器数据默认都放在程序旁边的 `.minecraft` 文件夹里，整个文件夹拷走就能用

**搜索**
- 下载页的游戏版本筛选、实例列表、实例资源管理、以及各处的下拉选择框都支持拼音搜索，打声母或全拼就能找到中文名称
- 模组/整合包等社区资源的搜索框支持常见中文别名（比如“机械动力”“光影”），常见词走内置表直接翻译，长尾模组名查不到映射时会联网查 MC 百科猜一下，查不到也不影响正常搜索；搜索结果列表也会反过来查这张内置表，模组的英文标题能对上号的，列表里直接显示中文名（英文原名放在下面一行小字），对不上号的还是只显示英文名

**更新检查**
- 启动几秒后在后台静默检查一次最新版本，发现新版本只在设置页提示，不会自动下载安装，点一下才会打开发行页
- 设置页可以手动点“检查更新”，也可以关掉自动检查

**更多**
- 左侧“更多”页：中文 Minecraft Wiki、MC 百科等帮助链接，内置知识库（版本与 Java、模组加载器、模组与整合包、常见问题、联机问题，不联网），把任意直链下载到某个实例的 mods / 资源包 / 光影包 / 存档 / config，反馈入口

**开场动画**
- 每次启动都会放一段开场动效（六边形方块放大成一个有光照层次的立方体、外面转一圈圆环，转完直接显示主界面），1 秒多一点，全程不会跳过

## 下载

| 下载渠道 | 说明 |
| --- | --- |
| [GitHub Releases](https://github.com/tuxi000/PilotLauncher/releases/latest) | 官方发布页 |
| [Gitee 发行版](https://gitee.com/tuxi000/pilot-launcher/releases) | 国内镜像，访问 GitHub 慢时用这个 |

每个版本里有两个文件：

- `pilot-launcher.exe`：免安装版，放进一个空文件夹直接运行
- `PilotLauncher_x.y.z_x64-setup.exe`：安装版

**系统要求**：Windows 11 x64。Windows 10 理论上可以运行，但没有测试过。程序依赖 WebView2，Windows 11 已经自带。

> 程序没有代码签名，第一次运行时 Windows 可能提示"已保护你的电脑"，点"更多信息"→"仍要运行"即可。

## 上手

1. 把 `pilot-launcher.exe` 放进一个新建的空文件夹，路径最好不要带中文
2. 打开后点左下角的头像，先在"微软账户"里登录一个拥有 Minecraft Java 版的微软账户；之后需要的话，可以再添加离线账户或外置登录账户（必须先有正版微软账户）。Releases 版本的微软登录目前还用不了，见下面"常见问题"
3. 进入"下载"→"游戏版本"，选一个版本安装，需要模组的话在弹窗里选好加载器
4. 回到首页点"启动游戏"。第一次启动会自动下载 Java，稍等一会儿

联机：左侧"联机"页里先安装联机组件 EasyTier，房主点"创建房间"并把邀请码发给朋友，房客点"加入房间"粘贴邀请码。进入房间时会弹出"用户账户控制"，点"是"（创建虚拟网卡需要管理员权限）。房主进游戏后按 Esc → 对局域网开放，房客打开"多人游戏"就能看到房主的世界。

## 常见问题

**为什么添加不了离线账户或外置登录账户**

从 v0.5.0 起，离线登录和外置登录都需要先在启动器里登录一个拥有 Minecraft Java 版的微软账户，这是以后所有版本都会保留的规则。自己编译的版本需要配置自己申请并获批的 `msaClientId` 才能使用微软登录，见下面"从源码构建"。

**以前添加的离线 / 外置账户显示"需要正版验证"，启动不了**

升级到 v0.5.0 后，如果账户列表里没有登录状态有效的微软账户，已有的离线 / 外置账户会被锁住：账户不会被删除，仍然可以选中或删除，但不能用来启动游戏。登录一个拥有 Minecraft Java 版的微软账户后会自动解锁。删除最后一个微软账户，或者微软账户登录过期需要重新登录时，离线 / 外置账户会重新被锁住，重新登录微软账户即可。

**CurseForge 搜不到东西**

自己编译的版本需要配置 CurseForge API Key，见下面的"从源码构建"。Releases 里下载的版本已经内置了 Key。没有 Key 时只能用 Modrinth。

**下载很慢或经常失败**

在"设置"→"下载"里把下载源换成 BMCLAPI，社区资源源换成"MCIM 优先"。

**联机时 Windows 弹出防火墙提示**

点"允许"，并勾选"公用网络"。EasyTier 创建的虚拟网卡会被 Windows 当成公用网络，房主的 Java（游戏）和 PilotLauncher 需要在这个网络上接受连接，房客才能看到并进入房主的世界。启动器不会自动修改防火墙规则。

**创建或加入房间失败、一直连不上**

多半是服务器不可用。启动器默认带的是一个社区成员提供的公共节点，不保证随时可用。到"联机"→"服务器"里点"检测延迟"看看，连不上的话添加一个能用的 EasyTier 服务器（也可以自己搭）并启用。房客不用改，邀请码里带着房主创建房间时用的服务器。

**进入房间时弹出"用户账户控制"**

EasyTier 需要创建虚拟网卡，必须用管理员权限运行。点"否"就无法进入房间。启动器本身仍以普通权限运行，只有托管 EasyTier 的那个后台进程是管理员权限。

**联机时有人被挤下线**

离线账户的身份由用户名决定，房间里不能有两个同名玩家，换个名字就好。

**很老的版本（1.5 以前）启动不了**

如果游戏目录或 Windows 用户名里有中文，部分远古版本加载不了本地库文件。在设置里把游戏目录改到纯英文路径再试。

**GitHub 打不开或下载很慢**

改用 [Gitee 发行版](https://gitee.com/tuxi000/pilot-launcher/releases) 下载，文件和 GitHub 上的一样。

**数据存在哪里**

默认在 `pilot-launcher.exe` 旁边的 `.minecraft` 文件夹里。启动器自己的设置、账户、下载的 Java 和联机组件 EasyTier 在 `.minecraft\PilotLauncher\`。如果程序所在文件夹没有写入权限（比如装在 `C:\Program Files`），会改用 `%APPDATA%\dev.pilotlauncher.launcher\`。

## 从源码构建

需要：

- Rust（stable，`x86_64-pc-windows-msvc` 工具链）
- Node.js LTS
- Visual Studio 2022 生成工具（"使用 C++ 的桌面开发"和 Windows 11 SDK）

这些都可以用 `scripts\setup-env.bat` 一键安装（通过 winget）。

```powershell
git clone https://github.com/tuxi000/PilotLauncher.git
cd PilotLauncher
npm install

# 开发模式（热更新）
npm run tauri dev

# 打包，产物在 release\ 里
scripts\build.bat
```

`build.bat` 可以加参数：`-NpmMirror` 用国内 npm 镜像，`-Bundle nsis` 生成安装包，`-Debug` 生成调试版本。

**CurseForge API Key**：复制 `config.local.example.json` 为 `config.local.json`，填入你自己的 Key（在 [CurseForge for Studios](https://console.curseforge.com/) 申请）。这个文件不会被提交到 Git。

**微软正版登录**：同样在 `config.local.json` 里填 `msaClientId`。需要自己在 [Azure Portal](https://portal.azure.com) 注册一个应用拿到 Client ID（公开客户端、允许设备码流程），再到 [aka.ms/mce-reviewappid](https://aka.ms/mce-reviewappid) 提交给 Mojang 审批——没通过审批时登录会卡在"Minecraft 登录失败"这一步。没配置时账户面板里的"微软账户"会显示为禁用，也就无法添加离线或外置账户。

项目结构、下载源规则、加载器安装流程等实现细节见 [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md)。

## 参与开发

欢迎提 [Issue](https://github.com/tuxi000/PilotLauncher/issues) 反馈问题或建议，也欢迎提交 Pull Request。

反馈问题时请附上：启动器版本、游戏版本和加载器、问题的复现步骤。游戏崩溃的话，把日志窗口里的内容或 `crash-reports` 里的崩溃报告一起贴上来。

## 许可证

源代码以 [MIT 许可证](LICENSE) 发布。

`src/assets/icons/` 里的方块图标是用 Minecraft 原版贴图渲染的，版权归 Mojang Studios 所有，不适用 MIT 许可。其他第三方素材、运行时下载的程序和使用的在线服务见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

本项目不是 Minecraft 官方产品，未经 Mojang 或 Microsoft 批准，也与它们没有关联。

## 致谢

- [PCL](https://github.com/Meloong-Git/PCL) 和 [HMCL](https://github.com/HMCL-dev/HMCL)：很多功能和交互的思路来自这两个启动器
- [BMCLAPI](https://bmclapidoc.bangbang93.com/)：游戏文件、Java 和加载器的下载镜像
- [MCIM](https://www.mcimirror.top/)：Modrinth 和 CurseForge 的镜像
- [Modrinth](https://modrinth.com/)、[CurseForge](https://www.curseforge.com/)：社区资源
- [EasyTier](https://github.com/EasyTier/EasyTier)（LGPL-3.0）：联机功能的网络层，使用未修改的官方程序
- [authlib-injector](https://github.com/yushijinhun/authlib-injector)：外置登录
- [Tauri](https://tauri.app/)、[Vue](https://vuejs.org/)
