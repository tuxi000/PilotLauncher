<script setup lang="ts">
// 联机页：顶部导航（联机 / 服务器 / 收藏 / 设置）。
// 房间、邀请码、成员、局域网发现由启动器实现；网络层是未修改的 EasyTier 官方程序（LGPL-3.0），页面底部署名。
import { computed, ref, watch } from 'vue'
import Icon from '../components/Icon.vue'
import Segmented from '../components/Segmented.vue'
import GlassDialog from '../components/GlassDialog.vue'
import GlassSwitch from '../components/GlassSwitch.vue'
import TaskCard from '../components/TaskCard.vue'
import Avatar from '../components/Avatar.vue'
import { api, formatBytes, type MpDownloadSource, type MpFavorite, type MpServer, type MultiplayerView } from '../api'
import { store, currentAccount, saveSettings, taskList, toast, toastError, type MpTab } from '../store'
import { pinyinMatchAny } from '../pinyin'
import {
  CONN_LABEL,
  EASYTIER_LICENSE_URL,
  EASYTIER_URL,
  extractInviteCode,
  memberLatency,
  validServerUrl,
} from '../multiplayer'

const tabs: { value: MpTab; label: string }[] = [
  { value: 'room', label: '联机' },
  { value: 'servers', label: '服务器' },
  { value: 'favorites', label: '收藏' },
  { value: 'settings', label: '设置' },
]

const v = computed(() => store.multiplayer)
const s = computed(() => store.settings)
const room = computed(() => (v.value?.phase === 'running' ? v.value.room : null))
const starting = computed(() => v.value?.phase === 'starting')
const installed = computed(() => !!v.value?.installed)
const servers = computed<MpServer[]>(() => s.value?.mpServers ?? [])
const enabledServers = computed(() => servers.value.filter((x) => x.enabled))
const favorites = computed<MpFavorite[]>(() => s.value?.mpFavorites ?? [])

/** 当前正在执行的操作（避免重复点击） */
const busy = ref<string | null>(null)
async function run(name: string, fn: () => Promise<MultiplayerView | string | void>) {
  if (busy.value) return
  busy.value = name
  try {
    const r = await fn()
    if (r && typeof r === 'object') store.multiplayer = r
  } catch (e) {
    toastError(e)
  } finally {
    busy.value = null
  }
}

const openUrl = (url: string) => {
  api.openUrl(url).catch(toastError)
}

async function copy(text: string | null | undefined, what: string) {
  if (!text) return
  try {
    await navigator.clipboard.writeText(text)
    toast(`已复制${what}`, 'success')
  } catch {
    toast('复制失败，请手动选择文字复制', 'error')
  }
}

// ───── EasyTier 安装 ─────
const installTask = computed(() => taskList.value.find((x) => x.kind === 'easytier') ?? null)
const showInstallTask = computed(
  () =>
    !!installTask.value &&
    (installTask.value.status === 'running' || (!installed.value && installTask.value.status === 'failed')),
)
const install = () => run('install', () => api.mpInstall())

function ready(): boolean {
  if (!v.value || starting.value || busy.value) return false
  if (!installed.value) {
    toast('请先安装联机组件 EasyTier', 'error')
    return false
  }
  return true
}

// ───── 创建 / 加入 / 退出 ─────
const createOpen = ref(false)
const roomName = ref('')
function openCreate() {
  if (!ready()) return
  if (!enabledServers.value.length) {
    toast('请先在“服务器”里添加并启用至少一个服务器', 'error')
    return
  }
  const nick = (s.value?.mpNickname || currentAccount.value?.name || '').trim()
  roomName.value = (nick ? `${nick} 的房间` : '我的房间').slice(0, 32)
  createOpen.value = true
}
function submitCreate() {
  const name = roomName.value.trim()
  if (!name) return
  createOpen.value = false
  run('create', () => api.mpCreateRoom(name))
}

const joinOpen = ref(false)
const joinCode = ref('')
const joinNormalized = computed(() => extractInviteCode(joinCode.value))
function openJoin() {
  if (!ready()) return
  joinCode.value = ''
  joinOpen.value = true
}
async function pasteJoin() {
  try {
    const text = await navigator.clipboard.readText()
    if (text) joinCode.value = extractInviteCode(text) ?? text.trim()
  } catch {
    toast('无法读取剪贴板，请按 Ctrl+V 粘贴', 'error')
  }
}
function join(code: string) {
  run('join', () => api.mpJoinRoom(code))
}
function submitJoin() {
  const code = joinNormalized.value
  if (!code) return
  joinOpen.value = false
  join(code)
}

const leave = () => run('leave', () => api.mpLeaveRoom())

// ───── 收藏 ─────
/** 房主：局域网世界的完整地址（虚拟 IP + 端口），识别到世界后才有 */
const hostAddress = computed(() => (room.value?.world ? `${room.value.hostIp}:${room.value.world.port}` : null))

const isFavorited = computed(() => !!room.value && favorites.value.some((f) => f.code === room.value?.inviteCode))
function favoriteRoom() {
  const r = room.value
  if (!r || isFavorited.value) return
  const f: MpFavorite = { id: crypto.randomUUID(), name: r.name, code: r.inviteCode, note: '', createdAt: Date.now() }
  saveSettings({ mpFavorites: [...favorites.value, f] })
  toast('已收藏这个房间', 'success')
}
function joinFavorite(f: MpFavorite) {
  menu.value = null
  if (room.value) {
    toast('请先退出当前房间', 'error')
    return
  }
  if (!ready()) return
  store.mpTab = 'room'
  join(f.code)
}

const favQuery = ref('')
const favFiltered = computed(() => {
  const q = favQuery.value.trim()
  return q ? favorites.value.filter((f) => pinyinMatchAny([f.name, f.note], q)) : favorites.value
})

/** 当前打开的“⋮”菜单：srv:<id> / fav:<id> */
const menu = ref<string | null>(null)
function toggleMenu(key: string) {
  menu.value = menu.value === key ? null : key
}

const favEdit = ref<{ id: string; name: string; note: string } | null>(null)
function renameFav(f: MpFavorite) {
  menu.value = null
  favEdit.value = { id: f.id, name: f.name, note: f.note }
}
function saveFav() {
  const e = favEdit.value
  if (!e || !e.name.trim()) return
  saveSettings({
    mpFavorites: favorites.value.map((f) => (f.id === e.id ? { ...f, name: e.name.trim(), note: e.note.trim() } : f)),
  })
  favEdit.value = null
}
function copyFav(f: MpFavorite) {
  menu.value = null
  copy(f.code, '邀请码')
}
function deleteFav(f: MpFavorite) {
  menu.value = null
  saveSettings({ mpFavorites: favorites.value.filter((x) => x.id !== f.id) })
}

// ───── 服务器 ─────
const latency = ref<Record<string, number | null>>({})
const testing = ref(false)
async function testServers() {
  const list = servers.value
  if (!list.length || testing.value) return
  testing.value = true
  try {
    const r = await api.mpTestServers(list.map((x) => x.url))
    const next: Record<string, number | null> = {}
    list.forEach((x, i) => (next[x.id] = r[i] ?? null))
    latency.value = next
  } catch (e) {
    toastError(e)
  } finally {
    testing.value = false
  }
}
function latencyText(srv: MpServer): string {
  if (!(srv.id in latency.value)) return testing.value ? '检测中…' : '未检测'
  const ms = latency.value[srv.id]
  if (ms === null || ms === undefined) return /^(tcp|ws|wss):/.test(srv.url) ? '连接失败' : '无法检测'
  return `${ms} ms`
}
function latencyClass(srv: MpServer): string {
  const ms = latency.value[srv.id]
  if (ms === null || ms === undefined) return srv.id in latency.value ? 'bad' : ''
  return ms < 120 ? 'good' : ''
}

function toggleServer(srv: MpServer, enabled: boolean) {
  saveSettings({ mpServers: servers.value.map((x) => (x.id === srv.id ? { ...x, enabled } : x)) })
}

const srvEdit = ref<{ id: string | null; name: string; url: string } | null>(null)
const srvUrlValid = computed(() => !!srvEdit.value && validServerUrl(srvEdit.value.url))
function openAddServer() {
  srvEdit.value = { id: null, name: '', url: 'tcp://' }
}
function editServer(srv: MpServer) {
  menu.value = null
  srvEdit.value = { id: srv.id, name: srv.name, url: srv.url }
}
function saveServer() {
  const e = srvEdit.value
  if (!e || !srvUrlValid.value) return
  const url = e.url.trim()
  const name = e.name.trim() || url
  if (e.id === null) {
    saveSettings({ mpServers: [...servers.value, { id: crypto.randomUUID(), name, url, enabled: true }] })
  } else {
    const id = e.id
    saveSettings({ mpServers: servers.value.map((x) => (x.id === id ? { ...x, name, url } : x)) })
  }
  srvEdit.value = null
}
function deleteServer(srv: MpServer) {
  menu.value = null
  saveSettings({ mpServers: servers.value.filter((x) => x.id !== srv.id) })
}

// ───── 设置 ─────
const nick = ref('')
watch(
  () => s.value?.mpNickname,
  (n) => (nick.value = n ?? ''),
  { immediate: true },
)
function saveNick() {
  const n = nick.value.trim()
  if (n !== (s.value?.mpNickname ?? '')) saveSettings({ mpNickname: n })
}
const sourceOptions: { value: MpDownloadSource; label: string }[] = [
  { value: 'github_first', label: 'GitHub 优先' },
  { value: 'gitee_first', label: 'Gitee 优先' },
]
function openInstallDir() {
  if (v.value?.installDir) api.openPath(v.value.installDir).catch(toastError)
}
</script>

<template>
  <section class="page">
    <header class="page-head">
      <h2>联机</h2>
      <Segmented v-model="store.mpTab" :options="tabs" />
    </header>

    <div class="scroll">
      <!-- ───────────── 联机 ───────────── -->
      <template v-if="store.mpTab === 'room'">
        <template v-if="!room">
          <div class="glass card status" v-light>
            <span class="st-ico">
              <span v-if="starting" class="spinner" />
              <Icon v-else name="network" :size="22" />
            </span>
            <div class="grow">
              <h3>{{ starting ? '正在进入房间…' : '当前没有在房间里' }}</h3>
              <div class="faint small">
                <template v-if="starting">请在弹出的“用户账户控制”窗口里点“是”（创建虚拟网卡需要管理员权限）</template>
                <template v-else>
                  已启用 {{ enabledServers.length }} 个服务器 ·
                  {{ installed ? `EasyTier ${v?.version} 已安装` : 'EasyTier 尚未安装，需要先安装才能联机' }}
                </template>
              </div>
            </div>
            <button v-if="v && !installed" class="btn primary sm" :disabled="v.installing || !!busy" @click="install">
              <span v-if="v.installing || busy === 'install'" class="spinner" />
              <Icon v-else name="download" :size="15" />
              {{ v.installing ? '正在安装…' : `安装 EasyTier（约 ${formatBytes(v.packageSize)}）` }}
            </button>
          </div>
          <TaskCard v-if="showInstallTask && installTask" :task="installTask" />

          <div v-if="v?.phase === 'error' && v.error" class="glass card alert">
            <Icon name="alert" :size="18" />
            <div class="grow small pre sel">{{ v.error }}</div>
            <button class="btn sm" :disabled="!!busy" @click="leave">知道了</button>
          </div>

          <div class="glass card">
            <div class="card-head">
              <h3 class="section-title"><Icon name="heart" /> 我的收藏</h3>
              <span class="spacer" />
              <button class="btn sm ghost" @click="store.mpTab = 'favorites'">
                查看全部 <Icon name="chevron" :size="14" />
              </button>
            </div>
            <div v-if="!favorites.length" class="faint small">还没有收藏的房间。在房间里点“收藏这个房间”就会出现在这里。</div>
            <div v-else class="fav-list">
              <button
                v-for="f in favorites.slice(0, 4)"
                :key="f.id"
                class="fav-row glass-lite"
                :disabled="starting || !!busy"
                :title="`用这个邀请码加入：${f.name}`"
                @click="joinFavorite(f)"
              >
                <span class="fav-ico"><Icon name="network" :size="16" /></span>
                <span class="grow ellipsis">
                  <span class="strong">{{ f.name }}</span>
                  <span v-if="f.note" class="faint small"> · {{ f.note }}</span>
                </span>
                <span class="faint small">加入</span>
              </button>
            </div>
          </div>
        </template>

        <template v-else>
          <!-- 房间 -->
          <div class="glass card" v-light>
            <div class="room-head">
              <div class="grow">
                <div class="row">
                  <h3 class="ellipsis">{{ room.name }}</h3>
                  <span class="badge" :class="room.role === 'host' ? 'accent' : 'success'">
                    {{ room.role === 'host' ? '房主' : '房客' }}
                  </span>
                </div>
                <div class="faint small">
                  昵称 {{ room.nickname }} · 虚拟 IP <span class="mono">{{ room.selfIp ?? '正在分配…' }}</span>
                </div>
              </div>
              <button class="btn sm" :disabled="isFavorited" @click="favoriteRoom">
                <Icon name="heart" :size="15" /> {{ isFavorited ? '已收藏' : '收藏这个房间' }}
              </button>
              <button class="btn sm danger" :disabled="!!busy" @click="leave">
                <span v-if="busy === 'leave'" class="spinner" /> 退出房间
              </button>
            </div>
            <div class="field">
              <label>邀请码</label>
              <div class="code-row">
                <span class="mono code sel">{{ room.inviteCode }}</span>
                <button class="btn sm" @click="copy(room.inviteCode, '邀请码')"><Icon name="copy" :size="15" /> 复制</button>
              </div>
              <span class="faint small">把邀请码发给朋友，在 PilotLauncher 的 联机 → 加入房间 里粘贴即可。</span>
            </div>
          </div>

          <!-- 成员 -->
          <div class="glass card">
            <h3 class="section-title"><Icon name="users" /> 房间成员 · {{ room.members.length }}</h3>
            <div v-if="!room.members.length" class="faint small">正在获取成员…</div>
            <div v-else class="mlist">
              <div v-for="mb in room.members" :key="mb.ip" class="member glass-lite">
                <Avatar :name="mb.hostname || '?'" :seed="mb.ip" :size="30" />
                <div class="grow">
                  <div class="row tight">
                    <span class="ellipsis strong">{{ mb.hostname || '未命名' }}</span>
                    <span v-if="mb.isHost" class="badge accent">房主</span>
                    <span v-if="mb.isSelf" class="badge">你</span>
                  </div>
                  <div class="faint tiny mono">{{ mb.ip }}</div>
                </div>
                <span class="faint small mono">{{ memberLatency(mb) }}</span>
                <span class="badge" :class="mb.conn === 'p2p' ? 'success' : mb.conn === 'relay' ? 'warning' : ''">
                  {{ CONN_LABEL[mb.conn] ?? mb.conn }}
                </span>
              </div>
            </div>
          </div>

          <!-- 局域网世界 -->
          <div class="glass card">
            <h3 class="section-title"><Icon name="globe" /> 局域网世界</h3>
            <template v-if="room.role === 'host'">
              <template v-if="room.world">
                <div class="world">
                  <div class="strong">{{ room.world.motd }}</div>
                  <div class="faint small">房客打开游戏的“多人游戏”列表就能看到这个世界，也可以手动输入下面的地址</div>
                </div>
                <div class="addr">
                  <span class="faint small">房间地址</span>
                  <span class="mono sel">{{ hostAddress }}</span>
                  <button class="btn sm" @click="copy(hostAddress, '房间地址')"><Icon name="copy" :size="15" /> 复制</button>
                </div>
              </template>
              <div v-else class="muted small">
                在游戏里打开局域网后会自动识别：进入单人世界，按 <kbd>Esc</kbd> → 对局域网开放 → 创建局域网世界。
              </div>
            </template>
            <template v-else>
              <div v-if="!room.hostOnline" class="muted small">
                暂时联系不上房主，正在重试…（刚进入房间时建立连接可能需要几十秒）
              </div>
              <template v-else-if="room.world">
                <div class="world">
                  <div class="strong">{{ room.world.motd }}</div>
                  <div class="faint small">打开游戏 → 多人游戏，列表里会自动出现这个世界（请保持启动器运行）</div>
                </div>
                <div class="addr">
                  <span class="faint small">房间地址</span>
                  <span class="mono sel">{{ room.connectAddress }}</span>
                  <button class="btn sm" @click="copy(room.connectAddress, '房间地址')"><Icon name="copy" :size="15" /> 复制</button>
                </div>
              </template>
              <div v-else class="muted small">房主还没有在游戏里打开局域网世界。</div>
            </template>
            <p class="faint small tip">
              连不上时：Windows 防火墙可能拦截了房主的 Java 或 PilotLauncher，请在弹出的防火墙提示里允许访问（包括“公用网络”）。双方的游戏版本和模组需要一致。
            </p>
          </div>
        </template>
      </template>

      <!-- ───────────── 服务器 ───────────── -->
      <template v-else-if="store.mpTab === 'servers'">
        <div class="toolbar">
          <span class="muted small">创建房间时使用所有启用的服务器；房客使用邀请码里的服务器，不需要自己配置</span>
          <span class="spacer" />
          <button class="btn sm" :disabled="testing || !servers.length" @click="testServers">
            <span v-if="testing" class="spinner" />
            <Icon v-else name="refresh" :size="15" /> 检测延迟
          </button>
          <button class="btn sm primary" @click="openAddServer"><Icon name="plus" :size="15" /> 添加</button>
        </div>
        <div v-if="!servers.length" class="glass card faint small">
          还没有服务器。点“添加”填入 EasyTier 服务器地址，例如 tcp://example.com:11010
        </div>
        <div v-else class="items">
          <div v-for="srv in servers" :key="srv.id" class="srv glass-lite" :class="{ raised: menu === `srv:${srv.id}` }">
            <div class="grow">
              <div class="strong ellipsis">{{ srv.name }}</div>
              <div class="faint small mono ellipsis">{{ srv.url }}</div>
            </div>
            <span class="small mono lat" :class="latencyClass(srv)">{{ latencyText(srv) }}</span>
            <GlassSwitch :model-value="srv.enabled" @update:model-value="toggleServer(srv, $event)" />
            <div class="menu-wrap">
              <button class="btn ghost sm icon" title="更多" @click="toggleMenu(`srv:${srv.id}`)"><span class="dots">⋮</span></button>
              <div v-if="menu === `srv:${srv.id}`" class="menu glass glass-strong">
                <button class="mi" @click="editServer(srv)"><Icon name="edit" :size="15" /> 编辑</button>
                <button class="mi danger" @click="deleteServer(srv)"><Icon name="trash" :size="15" /> 删除</button>
              </div>
            </div>
          </div>
        </div>
        <p class="faint small">公共节点由社区提供，不保证稳定，也可能随时下线；可以添加自己或朋友搭建的 EasyTier 服务器。</p>
      </template>

      <!-- ───────────── 收藏 ───────────── -->
      <template v-else-if="store.mpTab === 'favorites'">
        <div class="toolbar">
          <div class="search">
            <Icon name="search" :size="16" class="faint" />
            <input v-model="favQuery" class="input" placeholder="搜索收藏的房间（支持拼音）" />
          </div>
        </div>
        <div v-if="!favorites.length" class="glass card faint small">
          还没有收藏的房间。在房间里点“收藏这个房间”就会出现在这里。
        </div>
        <div v-else-if="!favFiltered.length" class="empty small">没有匹配的收藏</div>
        <div v-else class="fav-grid">
          <div v-for="f in favFiltered" :key="f.id" class="fav-card glass-lite" :class="{ raised: menu === `fav:${f.id}` }">
            <div class="fav-top">
              <span class="fav-ico"><Icon name="network" :size="18" /></span>
              <div class="grow strong ellipsis">{{ f.name }}</div>
              <div class="menu-wrap">
                <button class="btn ghost sm icon" title="更多" @click="toggleMenu(`fav:${f.id}`)"><span class="dots">⋮</span></button>
                <div v-if="menu === `fav:${f.id}`" class="menu glass glass-strong">
                  <button class="mi" @click="joinFavorite(f)"><Icon name="link" :size="15" /> 加入</button>
                  <button class="mi" @click="renameFav(f)"><Icon name="edit" :size="15" /> 重命名</button>
                  <button class="mi" @click="copyFav(f)"><Icon name="copy" :size="15" /> 复制邀请码</button>
                  <button class="mi danger" @click="deleteFav(f)"><Icon name="trash" :size="15" /> 删除</button>
                </div>
              </div>
            </div>
            <div v-if="f.note" class="muted small note">{{ f.note }}</div>
            <div class="faint tiny mono ellipsis">{{ f.code }}</div>
          </div>
        </div>
      </template>

      <!-- ───────────── 设置 ───────────── -->
      <template v-else>
        <div class="glass card group">
          <div class="item">
            <div class="label">
              <div>联机昵称</div>
              <div class="faint">房间成员列表里显示的名字，留空时使用当前账户名</div>
            </div>
            <input
              v-model="nick"
              class="input nick"
              maxlength="32"
              :placeholder="currentAccount?.name ?? '玩家'"
              @blur="saveNick"
              @keydown.enter="saveNick"
            />
          </div>
          <div class="item">
            <div class="label">
              <div>EasyTier 组件</div>
              <div class="faint">
                {{ installed ? `已安装 v${v?.version}` : `未安装 · v${v?.version ?? ''}` }}
                <span v-if="installed" class="mono"> · {{ v?.installDir }}</span>
              </div>
            </div>
            <div class="row">
              <button v-if="installed" class="btn sm" @click="openInstallDir"><Icon name="folder" :size="15" /> 打开所在文件夹</button>
              <button class="btn sm" :disabled="!v || v.installing || !!busy || !!room || starting" @click="install">
                <span v-if="v?.installing || busy === 'install'" class="spinner" />
                <Icon v-else name="download" :size="15" />
                {{ installed ? '重新安装' : '安装' }}
              </button>
            </div>
          </div>
          <TaskCard v-if="showInstallTask && installTask" :task="installTask" />
          <div class="item">
            <div class="label">
              <div>下载源</div>
              <div class="faint">下载 EasyTier 时先用哪个，失败时自动换另一个（两处文件相同，都会校验 SHA-256）</div>
            </div>
            <Segmented
              v-if="s"
              :model-value="s.mpDownloadSource"
              :options="sourceOptions"
              @update:model-value="saveSettings({ mpDownloadSource: $event })"
            />
          </div>
          <div class="item">
            <div class="label">
              <div>关闭启动器时自动退出房间</div>
              <div class="faint">关闭后，退出启动器时房间会保留，下次打开启动器继续显示这个房间</div>
            </div>
            <GlassSwitch
              v-if="s"
              :model-value="s.mpAutoLeave"
              @update:model-value="saveSettings({ mpAutoLeave: $event })"
            />
          </div>
        </div>
      </template>
    </div>

    <div v-if="store.mpTab === 'room' && !room" class="actions">
      <button class="btn" :disabled="starting || !!busy" @click="openJoin"><Icon name="link" :size="16" /> 加入房间</button>
      <button class="btn primary" :disabled="starting || !!busy" @click="openCreate">
        <span v-if="busy === 'create' || busy === 'join'" class="spinner" />
        <Icon v-else name="plus" :size="16" /> 创建房间
      </button>
    </div>

    <footer class="credit faint">
      联机网络由 <a href="#" @click.prevent="openUrl(EASYTIER_URL)">EasyTier</a>（<a href="#" @click.prevent="openUrl(EASYTIER_LICENSE_URL)">LGPL-3.0</a>）提供，使用未修改的官方程序。
    </footer>

    <div v-if="menu" class="click-away" @click="menu = null" />

    <!-- 创建房间 -->
    <GlassDialog :open="createOpen" title="创建房间" :width="440" @close="createOpen = false">
      <div class="field">
        <label>房间名</label>
        <input v-model="roomName" class="input" maxlength="32" @keydown.enter="submitCreate" />
        <span class="faint small">将使用 {{ enabledServers.length }} 个已启用的服务器。创建后把邀请码发给朋友。</span>
      </div>
      <template #footer>
        <button class="btn" @click="createOpen = false">取消</button>
        <button class="btn primary" :disabled="!roomName.trim()" @click="submitCreate">创建</button>
      </template>
    </GlassDialog>

    <!-- 加入房间 -->
    <GlassDialog :open="joinOpen" title="加入房间" :width="480" @close="joinOpen = false">
      <div class="field">
        <label>邀请码</label>
        <div class="row">
          <input
            v-model="joinCode"
            class="input mono"
            placeholder="PL-…"
            spellcheck="false"
            @keydown.enter="submitJoin"
          />
          <button class="btn sm" title="从剪贴板粘贴" @click="pasteJoin">粘贴</button>
        </div>
        <span v-if="joinCode.trim() && !joinNormalized" class="err small">没有找到邀请码，邀请码以 PL- 开头（可以直接粘贴整段消息）</span>
        <span v-else class="faint small">房主在房间页复制的邀请码，里面已经带了服务器地址。</span>
      </div>
      <template #footer>
        <button class="btn" @click="joinOpen = false">取消</button>
        <button class="btn primary" :disabled="!joinNormalized" @click="submitJoin">加入</button>
      </template>
    </GlassDialog>

    <!-- 重命名收藏 -->
    <GlassDialog :open="!!favEdit" title="重命名" :width="440" @close="favEdit = null">
      <div v-if="favEdit" class="form">
        <div class="field">
          <label>名称</label>
          <input v-model="favEdit.name" class="input" maxlength="40" @keydown.enter="saveFav" />
        </div>
        <div class="field">
          <label>备注</label>
          <input v-model="favEdit.note" class="input" maxlength="200" @keydown.enter="saveFav" />
        </div>
      </div>
      <template #footer>
        <button class="btn" @click="favEdit = null">取消</button>
        <button class="btn primary" :disabled="!favEdit?.name.trim()" @click="saveFav">保存</button>
      </template>
    </GlassDialog>

    <!-- 添加 / 编辑服务器 -->
    <GlassDialog :open="!!srvEdit" :title="srvEdit?.id ? '编辑服务器' : '添加服务器'" :width="460" @close="srvEdit = null">
      <div v-if="srvEdit" class="form">
        <div class="field">
          <label>名称</label>
          <input v-model="srvEdit.name" class="input" maxlength="40" placeholder="（可选）" />
        </div>
        <div class="field">
          <label>地址</label>
          <input
            v-model="srvEdit.url"
            class="input mono"
            spellcheck="false"
            placeholder="tcp://example.com:11010"
            @keydown.enter="saveServer"
          />
          <span v-if="srvEdit.url.trim() && !srvUrlValid" class="err small">
            格式应为 协议://地址:端口，协议可以是 tcp、udp、ws、wss、quic、wg
          </span>
        </div>
      </div>
      <template #footer>
        <button class="btn" @click="srvEdit = null">取消</button>
        <button class="btn primary" :disabled="!srvUrlValid" @click="saveServer">保存</button>
      </template>
    </GlassDialog>
  </section>
</template>

<style scoped>
.page {
  height: 100%;
  display: flex;
  flex-direction: column;
  padding: 22px 26px 12px;
  gap: 14px;
}
.page-head {
  display: flex;
  align-items: center;
  gap: 18px;
}
.page-head h2 {
  font-size: 24px;
}
.scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 2px 4px 8px 0;
}
.scroll > * {
  flex: none;
}
.grow {
  flex: 1;
  min-width: 0;
}
.strong {
  font-weight: 650;
}
.small {
  font-size: 12.5px;
  line-height: 1.6;
}
.tiny {
  font-size: 11.5px;
}
.pre {
  white-space: pre-wrap;
  word-break: break-all;
}
.sel {
  user-select: text;
}
.err {
  color: var(--danger);
}
.tight {
  gap: 6px;
}
kbd {
  display: inline-block;
  padding: 0 6px;
  border-radius: 6px;
  font-family: var(--mono);
  font-size: 11.5px;
  line-height: 18px;
  background: color-mix(in srgb, var(--text) 9%, transparent);
  box-shadow: inset 0 -1px 0 color-mix(in srgb, var(--text) 18%, transparent);
}
.card {
  --radius: 24px;
}

/* 状态卡 */
.status {
  display: flex;
  align-items: center;
  gap: 14px;
}
.status h3 {
  font-size: 16px;
  margin-bottom: 2px;
}
.st-ico,
.fav-ico {
  flex: none;
  display: grid;
  place-items: center;
  color: var(--accent);
  background: color-mix(in srgb, var(--accent) 14%, transparent);
}
.st-ico {
  width: 44px;
  height: 44px;
  border-radius: 15px;
}
.fav-ico {
  width: 32px;
  height: 32px;
  border-radius: 11px;
}
.alert {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  box-shadow: var(--glass-shadow), inset 0 0 0 1.5px color-mix(in srgb, var(--danger) 45%, transparent);
}
.alert > .icon {
  color: var(--danger);
  margin-top: 2px;
}

/* 收藏预览 */
.card-head {
  display: flex;
  align-items: center;
  margin-bottom: 10px;
}
.card-head .section-title {
  margin-bottom: 0;
}
.fav-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.fav-row {
  --radius: 14px;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 12px;
  border: none;
  cursor: pointer;
  text-align: left;
  color: var(--text);
}
.fav-row:disabled {
  cursor: not-allowed;
  opacity: 0.6;
}

/* 房间 */
.room-head {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 14px;
}
.room-head h3 {
  font-size: 17px;
}
.code-row {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 8px 8px 8px 12px;
  border-radius: 14px;
  background: var(--field-bg);
  box-shadow: inset 0 0 0 1px var(--field-border);
}
.code {
  flex: 1;
  min-width: 0;
  font-size: 12px;
  line-height: 1.5;
  word-break: break-all;
  max-height: 4.6em;
  overflow: auto;
  padding-top: 5px;
}
.mlist {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.member {
  --radius: 14px;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 12px;
}
.world {
  display: flex;
  flex-direction: column;
  gap: 2px;
  margin-bottom: 10px;
}
.addr {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 6px 6px 12px;
  border-radius: 14px;
  background: var(--field-bg);
  box-shadow: inset 0 0 0 1px var(--field-border);
}
.addr .mono {
  flex: 1;
  font-weight: 600;
}
.tip {
  margin: 12px 0 0;
}

/* 列表与工具栏 */
.toolbar {
  display: flex;
  align-items: center;
  gap: 10px;
}
.search {
  position: relative;
  flex: 1;
  max-width: 360px;
}
.search :deep(.icon) {
  position: absolute;
  left: 11px;
  top: 10px;
}
.search .input {
  padding-left: 34px;
}
.items {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.srv {
  --radius: 18px;
  position: relative;
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 10px 10px 10px 16px;
}
.lat {
  width: 76px;
  text-align: right;
  color: var(--text-2);
}
.lat.good {
  color: color-mix(in srgb, var(--success) 70%, var(--text));
}
.lat.bad {
  color: var(--danger);
}
.raised {
  z-index: 30;
}

/* “⋮”菜单 */
.menu-wrap {
  position: relative;
  flex: none;
}
.dots {
  font-size: 18px;
  line-height: 1;
  font-weight: 700;
}
.menu {
  --radius: 16px;
  position: absolute;
  right: 0;
  top: calc(100% + 6px);
  z-index: 31;
  min-width: 150px;
  padding: 6px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.mi {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 10px;
  border: none;
  border-radius: 11px;
  background: transparent;
  cursor: pointer;
  text-align: left;
  font-size: 13px;
  color: var(--text);
}
.mi:hover {
  background: var(--glass-bg-hover);
}
.mi.danger {
  color: var(--danger);
}
.click-away {
  position: fixed;
  inset: 0;
  z-index: 20;
}

/* 收藏网格 */
.fav-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
  gap: 10px;
}
.fav-card {
  --radius: 18px;
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 12px 10px 12px 14px;
  min-width: 0;
}
.fav-top {
  display: flex;
  align-items: center;
  gap: 10px;
}
.note {
  word-break: break-all;
}

/* 设置 */
.group {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.item {
  display: flex;
  align-items: center;
  gap: 18px;
  justify-content: space-between;
}
.label {
  min-width: 0;
  flex: 1;
}
.label > div:first-child {
  font-weight: 600;
}
.label .faint {
  font-size: 12px;
  margin-top: 2px;
  line-height: 1.5;
  word-break: break-all;
}
.nick {
  width: 240px;
  flex: none;
}
.form {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

/* 底部：右下角操作按钮与署名 */
.actions {
  flex: none;
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
.credit {
  flex: none;
  font-size: 11.5px;
  text-align: center;
}
.credit a {
  color: inherit;
  text-decoration: underline;
  text-underline-offset: 2px;
}
</style>
