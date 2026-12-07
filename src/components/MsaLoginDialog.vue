<script setup lang="ts">
// 微软正版登录（设备码流程）的步骤式玻璃对话框：
// 准备中 → 显示 user_code 等待在浏览器完成登录 → 逐步换证（Xbox Live / XSTS / Minecraft）→ 成功/失败
// 取消直接复用后端通用的任务取消机制（cancel_task），参考项目里下载任务的取消方式。
import { onBeforeUnmount, ref, watch } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import GlassDialog from './GlassDialog.vue'
import Icon from './Icon.vue'
import { api, errMsg, EVENTS, type MsaLoginEvent } from '../api'
import { refreshAccounts, toastError } from '../store'

const props = defineProps<{ open: boolean }>()
const emit = defineEmits<{ (e: 'close'): void; (e: 'success'): void }>()

type Phase = 'starting' | 'waiting' | 'working' | 'success' | 'error'

const phase = ref<Phase>('starting')
const taskId = ref<string | null>(null)
const userCode = ref('')
const verificationUri = ref('')
const expiresAt = ref(0)
const remaining = ref(0)
const workingLabel = ref('正在登录…')
const errorMessage = ref('')
const successName = ref('')
const copied = ref(false)

let unlistenMsa: UnlistenFn | null = null
let countdownTimer: number | undefined

function stopCountdown() {
  if (countdownTimer !== undefined) {
    window.clearInterval(countdownTimer)
    countdownTimer = undefined
  }
}

function startCountdown() {
  stopCountdown()
  const tick = () => {
    remaining.value = Math.max(0, Math.round((expiresAt.value - Date.now()) / 1000))
    if (remaining.value <= 0) stopCountdown()
  }
  tick()
  countdownTimer = window.setInterval(tick, 1000)
}

const STAGE_LABEL: Record<string, string> = {
  xbox: '正在登录 Xbox Live…',
  minecraft: '正在登录 Minecraft…',
  profile: '正在读取游戏档案…',
}

function handleEvent(ev: MsaLoginEvent) {
  if (!taskId.value || ev.taskId !== taskId.value) return
  if (ev.stage === 'device_code') {
    phase.value = 'starting'
  } else if (ev.stage === 'waiting') {
    phase.value = 'waiting'
    userCode.value = ev.userCode ?? ''
    verificationUri.value = ev.verificationUri ?? ''
    expiresAt.value = Date.now() + (ev.expiresIn ?? 900) * 1000
    startCountdown()
  } else if (ev.stage === 'xbox' || ev.stage === 'minecraft' || ev.stage === 'profile') {
    phase.value = 'working'
    workingLabel.value = STAGE_LABEL[ev.stage] ?? '正在登录…'
    stopCountdown()
  } else if (ev.stage === 'success') {
    phase.value = 'success'
    stopCountdown()
    successName.value = ev.account?.name ?? ''
    void refreshAccounts()
    emit('success')
    window.setTimeout(() => emit('close'), 900)
  } else if (ev.stage === 'error') {
    phase.value = 'error'
    stopCountdown()
    errorMessage.value = ev.message ?? '登录失败'
  }
}

async function start() {
  phase.value = 'starting'
  errorMessage.value = ''
  userCode.value = ''
  verificationUri.value = ''
  taskId.value = null
  try {
    taskId.value = await api.startMsaLogin()
  } catch (e) {
    phase.value = 'error'
    errorMessage.value = errMsg(e)
  }
}

async function cancel() {
  stopCountdown()
  const id = taskId.value
  taskId.value = null
  if (id) {
    try {
      await api.cancelTask(id)
    } catch {
      /* 任务可能已经结束，忽略 */
    }
  }
  emit('close')
}

function retry() {
  void start()
}

function copyCode() {
  if (!userCode.value) return
  navigator.clipboard?.writeText(userCode.value).then(() => {
    copied.value = true
    window.setTimeout(() => (copied.value = false), 1500)
  })
}

async function openBrowser() {
  if (!verificationUri.value) return
  try {
    await api.openUrl(verificationUri.value)
  } catch (e) {
    toastError(e)
  }
}

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) {
      void start()
    } else {
      stopCountdown()
    }
  },
)

listen<MsaLoginEvent>(EVENTS.msaLogin, (e) => handleEvent(e.payload)).then((un) => (unlistenMsa = un))

onBeforeUnmount(() => {
  stopCountdown()
  unlistenMsa?.()
})
</script>

<template>
  <!-- z-index 高于账户面板（250），避免被它盖住：GlassDialog 是 Teleport 到 body 的，
       :deep() 在这里够不到（Teleport 之后已经脱离了这个组件的 DOM 子树），所以用显式的 zIndex prop -->
  <GlassDialog
    :open="props.open"
    title="微软账户登录"
    :width="420"
    :closable="phase !== 'working'"
    :z-index="500"
    @close="cancel"
  >
    <div class="msa">
      <div v-if="phase === 'starting'" class="center">
        <span class="spinner" />
        <p>正在准备登录…</p>
      </div>

      <div v-else-if="phase === 'waiting'" class="waiting">
        <p class="hint">在打开的页面里输入下面的代码，并登录你的微软账户：</p>
        <div class="code-box">
          <span class="code">{{ userCode || '——' }}</span>
          <button class="btn ghost sm icon" title="复制代码" :disabled="!userCode" @click="copyCode">
            <Icon :name="copied ? 'check' : 'copy'" :size="15" />
          </button>
        </div>
        <button class="btn primary open-btn" @click="openBrowser">
          <Icon name="external" :size="14" /> 打开浏览器登录
        </button>
        <p class="faint small">
          没有自动跳转？手动打开
          <a href="#" @click.prevent="openBrowser">{{ verificationUri }}</a>
        </p>
        <p class="faint small countdown">
          {{ remaining > 0 ? `代码 ${Math.floor(remaining / 60)} 分 ${remaining % 60} 秒后过期` : '代码即将过期，请重试' }}
        </p>
      </div>

      <div v-else-if="phase === 'working'" class="center">
        <span class="spinner" />
        <p>{{ workingLabel }}</p>
      </div>

      <div v-else-if="phase === 'success'" class="center">
        <Icon name="check" :size="26" />
        <p>登录成功：{{ successName }}</p>
      </div>

      <div v-else class="center">
        <Icon name="alert" :size="24" />
        <p class="err">{{ errorMessage }}</p>
      </div>
    </div>

    <template #footer>
      <button v-if="phase !== 'success'" class="btn" @click="cancel">取消</button>
      <button v-if="phase === 'error'" class="btn primary" @click="retry">重试</button>
    </template>
  </GlassDialog>
</template>

<style scoped>
.msa {
  min-height: 160px;
  display: flex;
  flex-direction: column;
}
.center {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  padding: 24px 0;
  text-align: center;
}
.waiting {
  display: flex;
  flex-direction: column;
  gap: 10px;
  align-items: center;
  text-align: center;
  padding: 6px 0;
}
.hint {
  font-size: 13px;
}
.code-box {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  padding: 10px 16px;
  border-radius: 14px;
  background: var(--field-bg);
  box-shadow: inset 0 0 0 1px var(--field-border);
}
.code {
  font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
  font-size: 26px;
  font-weight: 700;
  letter-spacing: 3px;
}
.open-btn {
  width: 100%;
}
.countdown {
  margin-top: -4px;
}
.err {
  color: color-mix(in srgb, var(--danger) 85%, var(--text));
  line-height: 1.5;
}
</style>
