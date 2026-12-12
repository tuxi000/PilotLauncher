<div align="center">

# PilotLauncher

A clean, modern launcher for Minecraft: Java Edition

[简体中文](README.md) | English

[![Build](https://github.com/tuxi000/PilotLauncher/actions/workflows/build.yml/badge.svg)](https://github.com/tuxi000/PilotLauncher/actions/workflows/build.yml)
[![Release](https://img.shields.io/github/v/release/tuxi000/PilotLauncher?include_prereleases)](https://github.com/tuxi000/PilotLauncher/releases)
[![License](https://img.shields.io/github/license/tuxi000/PilotLauncher)](LICENSE)

</div>

<!-- Screenshot: put screenshots in docs/images/ and uncomment the line below -->
<!-- ![PilotLauncher](docs/images/home.png) -->

## About

PilotLauncher is a Minecraft launcher built with Tauri (Rust + Vue), with a clean interface and a translucent, glassy look.

Installing the game, setting up Java, adding a mod loader, finding mods and modpacks, playing with friends: you can do all of it from inside the launcher, without hunting for downloads or copying files around by hand.

Windows only for now.

> **PilotLauncher is an independent, third-party launcher made by an individual developer.** It is not an official Minecraft product and is not affiliated with, endorsed by or approved by Mojang Studios or Microsoft. The launcher does not ship any Minecraft game files; they are downloaded from Mojang's official servers (or the BMCLAPI mirror, if you choose it) when you install a version.

> The launcher UI is currently in Simplified Chinese only.

## Features

**Game and Java**
- Install releases, snapshots, old alpha/beta versions and April Fools versions
- Downloads the right Java for each game version (Mojang's official runtimes), or use a Java you already have
- Every instance has its own mods, saves and config (version isolation)
- Download from the official servers or the BMCLAPI mirror, or try official first and fall back to the mirror automatically
- After you click launch, the home page keeps showing "Starting" for a while and only switches to "Running" around when the game window appears (8 seconds by default, adjustable in Settings; 0 switches immediately). A crash during that time is reported right away

**Mod loaders**
- Forge, NeoForge, Fabric, Quilt and OptiFine
- Pick one when creating an instance, or add one to an existing vanilla instance
- Fabric API is installed along with Fabric by default (QFAPI for Quilt)

**Community content**
- Search and download mods, modpacks, resource packs, shader packs, data packs and worlds from Modrinth and CurseForge
- Files are filtered by the instance's game version and loader, and required dependencies are listed and installed together
- Data packs go into the world you pick, and worlds are extracted into `saves`
- The Worlds tab can open [Minecraft Maps](https://www.minecraftmaps.com/) in your browser; drag a downloaded map zip into the launcher window to import it into an instance's saves
- Optional MCIM mirror for faster downloads in mainland China
- Modpacks in Modrinth (`.mrpack`) and CurseForge format, online or from a local file
- See, enable, disable or remove installed mods from the instance page

**Accounts**
- Microsoft sign-in: it uses Microsoft's official device code flow, so the launcher never sees your password. Sign-in checks that the account owns Minecraft: Java Edition, and accounts that don't are not saved. This project's app ID has been approved by Mojang, so it works in release builds. If you build it yourself, you need your own approved `msaClientId` (see "Building from source")
- Offline accounts and authlib-injector accounts (LittleSkin and other skin sites): starting with v0.5.0, **they can only be used after you sign in with a Microsoft account that owns Minecraft: Java Edition**. Without a valid Microsoft account in the launcher, you can't add offline or authlib-injector accounts, and existing ones are marked "需要正版验证" (needs genuine verification): you can still select or remove them, but you can't launch the game with them
- Because Microsoft sign-in isn't available in release builds until the app ID is approved, release builds can't add offline or authlib-injector accounts for now
- Click the avatar at the bottom left to open the account panel with a 3D model of your skin you can drag around. authlib-injector accounts show the skin from the skin site (third-party capes are not shown), Microsoft accounts show the skin and cape from the official profile, and offline accounts show a placeholder figure drawn by the launcher (Mojang's default skins are not bundled). The "动作" (Actions) menu makes the model run, sneak, punch, fly, nod, bow, sit, or dance, spin, backflip, rave and do the yangge
- Switch accounts right from the home page; avatars use your skin's head

**Multiplayer**
- Rooms, invite codes and the member list are handled by the launcher itself; the network layer is the official, unmodified [EasyTier](https://github.com/EasyTier/EasyTier) program (downloaded on first use)
- The host creates a room and shares the invite code; friends paste it to join. The code already contains the server addresses, so guests don't configure anything
- Once the host opens the world to LAN in game, it shows up in the guests' "Multiplayer" list
- The member list shows nicknames, virtual IPs, latency and whether the connection is direct (P2P) or relayed; you can manage servers and save favorite rooms
- Terracotta is no longer used, so **invite codes are no longer compatible with HMCL or PCL CE**
- EasyTier uses a virtual network adapter, so joining a room asks for administrator rights through a UAC prompt

**Interface**
- Translucent glass-style interface, light and dark themes that follow the system
- Seven background color schemes and three background styles, or use your own image
- A live view of your PC's memory usage next to the game memory setting
- Live game log, with hints for common crash causes
- Interface animations can be turned off in Settings, and are reduced automatically when the system asks for reduced motion

**Cleanup**
- Scan and clean the launcher cache, game logs, crash reports and Java runtimes no instance uses any more, with the size of each category shown first
- Only those files are removed; saves, mods, config, resource packs and screenshots are never touched

**Portable**
- Game files and launcher data live in a `.minecraft` folder next to the program by default, so you can move the whole folder anywhere

**Search**
- Version filtering on the Download page, the instance list, instance resource management and every dropdown support pinyin search: type initials or full pinyin to find Chinese names
- The community resource search box recognizes common Chinese names for mods and modpacks (e.g. "机械动力" for Create) using a built-in table, and falls back to looking up MC百科 (mcmod.cn) for less common ones. Search results whose English title matches the table show the Chinese name, with the original title underneath

**Update check**
- A few seconds after launch, the app silently checks GitHub for the latest release and compares it with the current version; a new version only shows a notice on the Settings page, never auto-downloads — opening the release page is one click away
- The Settings page also has a manual "Check for updates" button, and auto-check can be turned off

**More**
- The "More" page: help links (Chinese Minecraft Wiki, MC 百科 / mcmod.cn, etc.), a built-in offline knowledge base (versions and Java, mod loaders, mods and modpacks, troubleshooting, multiplayer), downloading an arbitrary direct link into an instance's mods / resourcepacks / shaderpacks / a save / config, and a feedback entry

**Splash screen**
- A short splash animation plays on every launch (a cube grows in the middle and a ring spins once around it, then the main window appears). It takes a little over a second and can't be skipped

## Download

| Source | Notes |
| --- | --- |
| [GitHub Releases](https://github.com/tuxi000/PilotLauncher/releases/latest) | Official release page |
| [Gitee Releases](https://gitee.com/tuxi000/pilot-launcher/releases) | Mirror for mainland China |

Each release has two files:

- `pilot-launcher.exe`: portable, put it in an empty folder and run it
- `PilotLauncher_x.y.z_x64-setup.exe`: installer

**Requirements**: Windows 11 x64. Windows 10 should work but hasn't been tested. WebView2 is required and ships with Windows 11.

> The program isn't code-signed, so Windows SmartScreen may warn you the first time. Click "More info" → "Run anyway".

## Getting started

1. Put `pilot-launcher.exe` in a new, empty folder. A path without non-ASCII characters is safest
2. Click the avatar at the bottom left and first sign in under "Microsoft account" with an account that owns Minecraft: Java Edition. After that, you can also add offline or authlib-injector accounts if you need them (a genuine Microsoft account is required first). Microsoft sign-in isn't available in release builds yet; see the FAQ below
3. Go to "Download" → "Game versions", pick a version and install it. Choose a mod loader in the dialog if you want mods
4. Back on the home page, click the launch button. Java is downloaded on the first launch, so give it a moment

Multiplayer: open the "Multiplayer" page and install EasyTier first. The host clicks "Create room" and shares the invite code; guests click "Join room" and paste it. Windows will show a UAC prompt when you enter a room; click "Yes" (creating the virtual network adapter needs administrator rights). The host then presses Esc → Open to LAN in game, and the world appears in the guests' "Multiplayer" list.

## FAQ

**Why can't I add an offline or authlib-injector account?**

Starting with v0.5.0, offline and authlib-injector accounts require signing in with a Microsoft account that owns Minecraft: Java Edition first. This rule stays in all future versions. If you build it yourself, Microsoft sign-in needs your own approved `msaClientId` (see "Building from source").

**My existing offline / authlib-injector accounts say "需要正版验证" (needs genuine verification) and won't launch**

After upgrading to v0.5.0, if there's no valid Microsoft account in the account list, existing offline and authlib-injector accounts are locked. They are not deleted and you can still select or remove them, but you can't launch the game with them. Signing in with a Microsoft account that owns Minecraft: Java Edition unlocks them automatically. If you remove the last Microsoft account, or the Microsoft account's sign-in expires and needs to be renewed, they are locked again until you sign in again.

**CurseForge search returns nothing**

If you built the launcher yourself, you need a CurseForge API key (see "Building from source"). Builds from Releases already include one. Without a key, only Modrinth is available.

**Downloads are slow or keep failing**

In Settings → Download, switch the download source to BMCLAPI and the community source to "MCIM first".

**Windows Firewall pops up when I play online**

Click "Allow" and include "Public networks". Windows treats EasyTier's virtual adapter as a public network, and the host's Java (the game) and PilotLauncher must accept connections on it so guests can see and join the world. The launcher does not change firewall rules by itself.

**Creating or joining a room fails, or never connects**

Usually the server is down. The default server is a public node run by a community member and may not always be available. Go to "Multiplayer" → "Servers", click "Check latency", and if it can't connect, add and enable a working EasyTier server (you can also host your own). Guests don't need to change anything: the invite code carries the servers the host used.

**A UAC prompt appears when entering a room**

EasyTier needs administrator rights to create its virtual network adapter. If you click "No", you can't enter the room. The launcher itself keeps running without admin rights; only the background process that hosts EasyTier is elevated.

**Someone keeps getting kicked from the room**

Offline accounts are identified by their username, so two players with the same name will kick each other. Use different names.

**Very old versions (before 1.5) won't start**

If the game folder or your Windows username contains non-ASCII characters (such as Chinese), some old versions can't load their native libraries. Move the game folder to an ASCII-only path in Settings.

**Where is my data stored?**

In the `.minecraft` folder next to `pilot-launcher.exe`. The launcher's own settings, accounts, Java runtimes and the EasyTier component are in `.minecraft\PilotLauncher\`. If the program's folder isn't writable (for example under `C:\Program Files`), `%APPDATA%\dev.pilotlauncher.launcher\` is used instead.

## Building from source

You need:

- Rust (stable, `x86_64-pc-windows-msvc` toolchain)
- Node.js LTS
- Visual Studio 2022 Build Tools ("Desktop development with C++" and the Windows 11 SDK)

`scripts\setup-env.bat` installs all of them through winget.

```powershell
git clone https://github.com/tuxi000/PilotLauncher.git
cd PilotLauncher
npm install

# development mode with hot reload
npm run tauri dev

# release build, output goes to release\
scripts\build.bat
```

`build.bat` accepts `-NpmMirror` (use a mirror registry in China), `-Bundle nsis` (build the installer) and `-Debug` (debug build).

**CurseForge API key**: copy `config.local.example.json` to `config.local.json` and put your own key in it (get one from [CurseForge for Studios](https://console.curseforge.com/)). This file is ignored by Git.

**Microsoft sign-in**: put `msaClientId` in the same `config.local.json`. You need to register an app in the [Azure Portal](https://portal.azure.com) to get a client ID (public client, device code flow allowed), then submit it to Mojang at [aka.ms/mce-reviewappid](https://aka.ms/mce-reviewappid). Until it's approved, sign-in fails at the "Minecraft login" step. Without it, the "Microsoft account" option in the account panel is disabled, so offline and authlib-injector accounts can't be added either.

Implementation notes (project layout, mirror rules, how mod loaders are installed and so on) are in [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) (Chinese).

## Contributing

Bug reports and ideas are welcome in [Issues](https://github.com/tuxi000/PilotLauncher/issues), and so are pull requests.

When reporting a bug, please include the launcher version, the game version and loader, and the steps to reproduce it. For game crashes, attach the log window output or the report from `crash-reports`.

## License

The source code is released under the [MIT License](LICENSE).

The block icons in `src/assets/icons/` are rendered from Minecraft's original textures. They are © Mojang Studios and are not covered by the MIT License. Other third-party assets, programs downloaded at runtime and online services used are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.

## Acknowledgements

- [PCL](https://github.com/Meloong-Git/PCL) and [HMCL](https://github.com/HMCL-dev/HMCL): many of the features and ideas here come from these two launchers
- [BMCLAPI](https://bmclapidoc.bangbang93.com/): mirror for game files, Java and mod loaders
- [MCIM](https://www.mcimirror.top/): mirror for Modrinth and CurseForge
- [Modrinth](https://modrinth.com/) and [CurseForge](https://www.curseforge.com/): community content
- [EasyTier](https://github.com/EasyTier/EasyTier) (LGPL-3.0): the network layer for multiplayer, used as the official unmodified program
- [authlib-injector](https://github.com/yushijinhun/authlib-injector): third-party login
- [Tauri](https://tauri.app/) and [Vue](https://vuejs.org/)
