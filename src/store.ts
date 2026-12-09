// 全局状态（不引入 Pinia，保持依赖精简）
import { computed, reactive, ref } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import {
  api,
  errMsg,
  EVENTS,
  type AccountView,
  type CrashInfo,
  type GameLogEvent,
  type GameStateEvent,
  type InstanceView,
  type MissingEvent,
  type UpdateInfo,
  type ResourceKind,
  type Settings,
  type SystemInfo,
  type TaskSnapshot,
  type MultiplayerView,
} from './api'
import { applyEffect, applyPalette, applyRefraction, applyTheme } from './theme'
import { applyMotion, recentPointer } from './motion'
import { loadSkins } from './skin'

export type Page = 'home' | 'download' | 'instances' | 'multiplayer' | 'settings' | 'more'
export type DownloadTab = 'versions' | 'tasks' | ResourceKind
/** 联机页顶部导航：联机 / 服务器 / 收藏 / 设置 */
export type MpTab = 'room' | 'servers' | 'favorites' | 'settings'

/** 本地导入请求：文件路径 + 期望的类型（拖放或文件选择） */
export interface ImportRequest {
  path: string
  hint: 'world' | 'modpack' | null
  /** 地图导入的默认目标实例 */
  instance?: string | null
}

export interface Toast {
  id: number
  text: string
  kind: 'info' | 'success' | 'error'
}

const LOG_LIMIT = 5000

export const store = reactive({
  ready: false,
  page: 'home' as Page,
  downloadTab: 'versions' as DownloadTab,
  /** 联机页当前子页（切走再回来保持） */
  mpTab: 'room' as MpTab,
  /** 社区资源安装的目标实例（为空时使用当前实例） */
  communityTarget: null as string | null,
  /** 打开资源管理面板的实例 */
  detailInstance: null as string | null,
  importRequest: null as ImportRequest | null,
  /** 窗口上有文件拖动经过 */
  dragOver: false,
  /** CurseForge 整合包中需要手动下载的文件 */
  missing: null as MissingEvent | null,
  settings: null as Settings | null,
  sys: null as SystemInfo | null,
  instances: [] as InstanceView[],
  accounts: [] as AccountView[],
  /** 是否有正版资格（后端 list_accounts / remove_account 给出）；为 false 时离线 / 外置账户被锁住 */
  genuineVerified: false,
  tasks: {} as Record<string, TaskSnapshot>,
  games: {} as Record<string, GameStateEvent>,
  logs: {} as Record<string, string[]>,
  toasts: [] as Toast[],
  /** 账户面板（点侧边栏底部的头像弹出的玻璃面板，见 AccountPanel.vue） */
  accountPanel: false,
  /** 账户面板弹出的起点（屏幕坐标），面板从这里缩放展开 */
  accountPanelOrigin: null as { x: number; y: number } | null,
  logInstance: null as string | null,
  crash: null as { instance: string; info: CrashInfo } | null,
  /** 后台自动检查更新发现的新版本信息；为空表示还没检查或没有新版本 */
  updateInfo: null as UpdateInfo | null,
  /** 自定义背景图的 data URL；为空时显示内置的 AmbientBackground（配色见 settings.backgroundPalette） */
  backgroundUrl: null as string | null,
  /** 联机（EasyTier）的状态，由 multiplayer-state 事件更新 */
  multiplayer: null as MultiplayerView | null,
  /** 每次自增一次,App.vue watch 到变化后重新挂载一次 SplashScreen(“预览开场动画”用) */
  splashPreviewSeq: 0,
})

let toastSeq = 0
export function toast(text: string, kind: Toast['kind'] = 'info', ms = 3600) {
  const id = ++toastSeq
  store.toasts.push({ id, text, kind })
  window.setTimeout(() => {
    const i = store.toasts.findIndex((t) => t.id === id)
    if (i >= 0) store.toasts.splice(i, 1)
  }, ms)
}

export function toastError(e: unknown) {
  toast(errMsg(e), 'error', 6000)
}

/** 设置页“预览开场动画”按钮:开场动画现在每次启动都会播,这里只是让用户能在当前会话里再看一遍 */
export function previewSplash() {
  store.splashPreviewSeq++
}

export const currentInstance = computed<InstanceView | null>(() => {
  const name = store.settings?.selectedInstance
  return store.instances.find((i) => i.name === name) ?? null
})

export const currentAccount = computed<AccountView | null>(() => {
  const id = store.settings?.selectedAccount
  return store.accounts.find((a) => a.id === id) ?? null
})

export const taskList = computed(() =>
  Object.values(store.tasks).sort((a, b) => b.createdAt - a.createdAt),
)

/** 社区资源 / 本地资源发生变化的计数器（实例资源面板据此刷新） */
export const resourceVersion = ref(0)

export const runningTaskCount = computed(() => taskList.value.filter((t) => t.status === 'running').length)

export async function refreshInstances() {
  try {
    store.instances = await api.listInstances()
  } catch (e) {
    toastError(e)
  }
}

export async function refreshMultiplayer() {
  try {
    store.multiplayer = await api.mpStatus()
  } catch (e) {
    console.warn('获取联机状态失败', e)
  }
}

export async function refreshAccounts() {
  try {
    const list = await api.listAccounts()
    store.accounts = list.accounts
    store.genuineVerified = list.genuineVerified
    if (store.settings) store.settings.selectedAccount = list.selected
    loadSkins(list.accounts)
  } catch (e) {
    toastError(e)
  }
}

/**
 * 打开账户面板。from：触发的元素（面板从它的中心弹出）；不传时用最近一次点击的位置
 */
export function openAccountPanel(from?: Element | null) {
  if (from) {
    const r = from.getBoundingClientRect()
    store.accountPanelOrigin = { x: r.left + r.width / 2, y: r.top + r.height / 2 }
  } else {
    store.accountPanelOrigin = recentPointer()
  }
  store.accountPanel = true
}

export function closeAccountPanel() {
  store.accountPanel = false
}

/** 切换当前账户 */
export async function selectAccount(id: string) {
  if (store.settings?.selectedAccount === id) return
  const before = store.settings?.selectedAccount ?? null
  // 先在界面上切过去，失败再回滚
  if (store.settings) store.settings.selectedAccount = id
  try {
    store.settings = await api.selectAccount(id)
  } catch (e) {
    if (store.settings) store.settings.selectedAccount = before
    toastError(e)
  }
}

export async function removeAccount(id: string) {
  try {
    const list = await api.removeAccount(id)
    store.accounts = list.accounts
    store.genuineVerified = list.genuineVerified
    if (store.settings) store.settings.selectedAccount = list.selected
    loadSkins(list.accounts)
  } catch (e) {
    toastError(e)
  }
}

async function applyBackground(path: string | null) {
  if (!path) {
    store.backgroundUrl = null
    return
  }
  try {
    store.backgroundUrl = await api.readImage(path)
  } catch (e) {
    store.backgroundUrl = null
    toast(`背景图加载失败：${errMsg(e)}`, 'error')
  }
}

function applyAppearance(s: Settings) {
  applyTheme(s.theme)
  applyEffect(s.windowEffect)
  applyRefraction(s.glassRefraction)
  applyPalette(s.backgroundPalette)
  applyMotion(s.uiAnimation ?? true)
}

/** 合并保存设置（失败时回滚） */
export async function saveSettings(patch: Partial<Settings>) {
  if (!store.settings) return
  const before = { ...store.settings }
  const next = { ...store.settings, ...patch }
  store.settings = next
  applyAppearance(next)
  try {
    const saved = await api.saveSettings(next)
    store.settings = saved
    if (patch.backgroundImage !== undefined) await applyBackground(saved.backgroundImage)
    if (patch.gameDir !== undefined) {
      store.sys = await api.systemInfo()
      await refreshInstances()
    }
  } catch (e) {
    store.settings = before
    applyAppearance(before)
    toastError(e)
  }
}

export async function selectInstance(name: string) {
  try {
    store.settings = await api.selectInstance(name)
  } catch (e) {
    toastError(e)
  }
}

export function gameState(name: string | null | undefined): GameStateEvent | null {
  if (!name) return null
  return store.games[name] ?? null
}

export function isBusy(name: string | null | undefined): boolean {
  const s = gameState(name)
  return !!s && (s.state === 'preparing' || s.state === 'running')
}

export async function launchInstance(name: string) {
  if (isBusy(name)) return
  // 防御性清理：正常情况下走到这里时不会有残留的 running 延迟定时器（isBusy 已经挡住了重复启动），
  // 这里兜底一下，避免极端情况下出现“旧定时器之后把新一轮的状态又改回 running”的问题
  clearRunningDelay(name)
  store.games[name] = {
    instance: name,
    state: 'preparing',
    message: '准备启动',
    pid: null,
    exitCode: null,
    killed: false,
    crash: null,
  }
  store.logs[name] = []
  try {
    await api.launch(name)
  } catch (e) {
    // 后端也会推送 error 事件，这里兜底
    store.games[name] = { ...store.games[name], state: 'error', message: errMsg(e) }
    toastError(e)
  }
}

export async function killInstance(name: string) {
  try {
    await api.kill(name)
  } catch (e) {
    toastError(e)
  }
}

export async function openLog(name: string) {
  store.logInstance = name
  try {
    const lines = await api.gameLog(name)
    if (lines.length >= (store.logs[name]?.length ?? 0)) store.logs[name] = lines
  } catch {
    /* 没有日志 */
  }
}

/** 用系统对话框选择本地 zip / mrpack */
export async function pickArchive(kind: 'world' | 'modpack'): Promise<string | null> {
  try {
    const picked = await openDialog({
      multiple: false,
      directory: false,
      title: kind === 'world' ? '选择地图压缩包' : '选择整合包',
      filters:
        kind === 'world'
          ? [{ name: '地图压缩包', extensions: ['zip'] }]
          : [{ name: '整合包', extensions: ['mrpack', 'zip'] }],
    })
    if (!picked) return null
    return Array.isArray(picked) ? (picked[0] ?? null) : picked
  } catch (e) {
    toastError(e)
    return null
  }
}

export async function requestImport(kind: 'world' | 'modpack', instance?: string | null) {
  const path = await pickArchive(kind)
  if (path) store.importRequest = { path, hint: kind, instance: instance ?? null }
}

/** 手动点"检查更新":有新版本写进 store.updateInfo 并提示;已是最新或失败都要给反馈(自动检查不会调用这个) */
export async function checkForUpdateNow(): Promise<void> {
  try {
    const info = await api.checkForUpdate()
    if (info.hasUpdate) {
      store.updateInfo = info
      toast(`发现新版本 v${info.latestVersion}`, 'success')
    } else {
      store.updateInfo = null
      toast('已是最新版本', 'success')
    }
  } catch (e) {
    toast('检查失败，请稍后重试', 'error')
    console.warn('检查更新失败', e)
  }
}

let initialized = false

// ───── “运行中”状态展示延迟（纯前端行为，见 settings.runningStateDelaySecs） ─────
// 后端一旦 spawn 成功就会立刻上报 running；但游戏窗口真正弹出通常还要再等几秒到几十秒。
// 这里按实例名分别维护一个定时器：收到 running 先不切换 store.games，等延迟到了才切换为 running；
// 如果延迟期间收到 exited / error，立刻清掉定时器并按新状态处理，不等延迟。
const runningDelayTimers = new Map<string, ReturnType<typeof setTimeout>>()

function clearRunningDelay(name: string) {
  const t = runningDelayTimers.get(name)
  if (t !== undefined) {
    clearTimeout(t)
    runningDelayTimers.delete(name)
  }
}

/** 真正把 running 事件应用到 store（延迟到点后，或延迟为 0 时立即调用） */
function applyRunningState(ev: GameStateEvent) {
  store.games[ev.instance] = ev
  api.gameLog(ev.instance).then((lines) => {
    // 后端缓冲区包含启动信息头与已产生的日志，以它为准
    if (lines.length >= (store.logs[ev.instance]?.length ?? 0)) store.logs[ev.instance] = lines
  }).catch(() => {})
  refreshInstances()
}

export async function init() {
  if (initialized) return
  initialized = true

  await listen<TaskSnapshot>(EVENTS.task, (e) => {
    const prev = store.tasks[e.payload.id]
    store.tasks[e.payload.id] = e.payload
    if (prev?.status === 'running' && e.payload.status !== 'running') {
      const notable = ['install', 'repair', 'community', 'world', 'custom_download'].includes(e.payload.kind)
      if (e.payload.status === 'success' && notable) {
        toast(`${e.payload.title} 完成`, 'success')
      } else if (e.payload.status === 'failed') {
        toast(`${e.payload.title} 失败：${e.payload.error ?? ''}`, 'error', 8000)
      }
      if (notable) {
        refreshInstances()
        resourceVersion.value++
      }
      if (e.payload.kind === 'easytier') {
        if (e.payload.status === 'success') toast('联机组件 EasyTier 安装完成', 'success')
        refreshMultiplayer()
      }
    }
  })

  await listen<MultiplayerView>(EVENTS.multiplayer, (e) => {
    store.multiplayer = e.payload
  })

  await listen<GameStateEvent>(EVENTS.gameState, (e) => {
    const ev = e.payload
    if (ev.state === 'running') {
      // 收到 running：先打断上一个还没触发的延迟（正常不会有，防御性处理），再按设置里的秒数延迟展示
      clearRunningDelay(ev.instance)
      const rawDelay = store.settings?.runningStateDelaySecs ?? 8
      const delaySec = Number.isFinite(rawDelay) ? Math.max(0, rawDelay) : 8
      const delayMs = Math.round(delaySec * 1000)
      if (delayMs <= 0) {
        applyRunningState(ev)
      } else {
        // 延迟期间 UI 不更新：store.games 继续保留上一个 preparing 状态（“启动中”文案）
        const timer = setTimeout(() => {
          runningDelayTimers.delete(ev.instance)
          applyRunningState(ev)
        }, delayMs)
        runningDelayTimers.set(ev.instance, timer)
      }
      return
    }

    // exited / error（以及其它任何状态，如 preparing 的后续步骤）：立刻打断尚未触发的延迟，立刻按新状态处理
    clearRunningDelay(ev.instance)
    store.games[ev.instance] = ev
    if (ev.state === 'exited') {
      if (ev.crash) store.crash = { instance: ev.instance, info: ev.crash }
      else toast(ev.message ?? '游戏已退出')
      refreshInstances()
    } else if (ev.state === 'error') {
      toast(ev.message ?? '启动失败', 'error', 8000)
      // 微软账户登录过期等情况，后端会把账户标成需要重新登录；刷新一下账户列表让面板及时反映
      void refreshAccounts()
    }
  })

  await listen<MissingEvent>(EVENTS.missing, (e) => {
    store.missing = e.payload
  })

  await listen<UpdateInfo>(EVENTS.updateAvailable, (e) => {
    store.updateInfo = e.payload
  })

  await listen<{ taskId: string; message: string }>(EVENTS.customDownloadWarning, (e) => {
    toast(e.payload.message, 'info', 8000)
  })

  // 拖放导入：把 .zip / .mrpack 拖进窗口
  try {
    await getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload
      if (p.type === 'enter' || p.type === 'over') {
        store.dragOver = true
      } else if (p.type === 'leave') {
        store.dragOver = false
      } else if (p.type === 'drop') {
        store.dragOver = false
        const file = p.paths.find((x) => /\.(zip|mrpack)$/i.test(x))
        if (!file) {
          if (p.paths.length) toast('只支持拖入 .zip（地图 / CurseForge 整合包）或 .mrpack 文件', 'error')
          return
        }
        const tab = store.page === 'download' ? store.downloadTab : null
        const hint = tab === 'world' ? 'world' : tab === 'modpack' ? 'modpack' : null
        store.importRequest = { path: file, hint, instance: store.detailInstance }
      }
    })
  } catch (e) {
    console.warn('拖放监听失败', e)
  }

  await listen<GameLogEvent>(EVENTS.gameLog, (e) => {
    const arr = store.logs[e.payload.instance] ?? (store.logs[e.payload.instance] = [])
    arr.push(...e.payload.lines)
    if (arr.length > LOG_LIMIT) arr.splice(0, arr.length - LOG_LIMIT)
  })

  try {
    const [settings, sys, tasks, running] = await Promise.all([
      api.getSettings(),
      api.systemInfo(),
      api.listTasks(),
      api.runningGames(),
    ])
    store.settings = settings
    store.sys = sys
    for (const t of tasks) store.tasks[t.id] = t
    for (const name of running) {
      store.games[name] = {
        instance: name,
        state: 'running',
        message: '游戏运行中',
        pid: null,
        exitCode: null,
        killed: false,
        crash: null,
      }
    }
    applyAppearance(settings)
    await Promise.all([
      refreshInstances(),
      refreshAccounts(),
      applyBackground(settings.backgroundImage),
      refreshMultiplayer(),
    ])
  } catch (e) {
    toastError(e)
  } finally {
    store.ready = true
  }
}
