<script setup lang="ts">
// 3D 皮肤预览（skinview3d，MIT）：可拖动旋转；待机动画，点一下挥手，账户面板的“动作”菜单里还能选其它动作。
//  - 背景透明，由外层的玻璃面板决定颜色，深浅色都协调
//  - 卸载时 dispose 并主动释放 WebGL 上下文（浏览器同时能保留的上下文数量有限）
//  - 关闭“界面动画”或系统开启“减少动画”时不播放动作，只保留静止姿势
//  - 动作：skinview3d 自带的走路 / 跑步 / 潜行 / 挥拳 / 飞行 / 挥手直接使用；其余动作用 FunctionAnimation
//    逐帧设置关节角度。每个动作播放几秒后回到待机
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import {
  CrouchAnimation,
  FlyingAnimation,
  FunctionAnimation,
  HitAnimation,
  IdleAnimation,
  RunningAnimation,
  SkinViewer,
  WalkingAnimation,
  WaveAnimation,
  type PlayerAnimation,
  type PlayerObject,
} from 'skinview3d'
import type { SkinActionId } from '../skinActions'

const props = withDefaults(defineProps<{ skin: string; slim?: boolean; cape?: string | null; animated?: boolean }>(), {
  slim: false,
  cape: null,
  animated: true,
})
const emit = defineEmits<{ (e: 'failed'): void }>()

const host = ref<HTMLElement | null>(null)
const canvas = ref<HTMLCanvasElement | null>(null)
const ready = ref(false)

let viewer: SkinViewer | null = null
let ro: ResizeObserver | null = null
let actionTimer: number | undefined
let loadSeq = 0

function idle() {
  if (!viewer) return
  window.clearTimeout(actionTimer)
  viewer.animation = props.animated ? new IdleAnimation() : null
}

// ───── 动作 ─────
// 坐标约定（skinview3d）：模型面朝 +z；关节 rotation.x 为负时手臂 / 腿往前抬，头部 rotation.x 为正时低头；
// 左臂 rotation.z 为正、右臂为负时向外张开。player 的原点大约在腰部上方，整体旋转（转圈、后空翻）都绕这里。

const clamp01 = (x: number) => Math.min(1, Math.max(0, x))
/** 0 → 1 的平滑过渡（smoothstep） */
const smooth = (x: number) => {
  const k = clamp01(x)
  return k * k * (3 - 2 * k)
}
/** 动作整体强度：开头 0.25 秒从 0 过渡到 1，最后 0.3 秒回到 0，开始和结束都不会从站立姿势突然跳变 */
const envelope = (t: number, dur: number) => smooth(t / 0.25) * smooth((dur - t) / 0.3)
/** 披风默认的外摆角度（与 skinview3d 内部的默认值一致） */
const CAPE_ANGLE = (10.8 * Math.PI) / 180

/** 双臂自然下垂并轻微摆动（与待机动画一致） */
function restArms(p: PlayerObject, t: number) {
  p.skin.leftArm.rotation.z = Math.PI * 0.02 + Math.cos(t * 2) * 0.03
  p.skin.rightArm.rotation.z = -Math.PI * 0.02 - Math.cos(t * 2) * 0.03
}

/** 以髋部为轴把上半身（头、躯干、双臂、披风）前倾 a 弧度；a = 0 时正好是默认站姿 */
function bend(p: PlayerObject, a: number) {
  const s = p.skin
  const c = Math.cos(a)
  const sn = Math.sin(a)
  s.body.rotation.x = a
  s.body.position.y = -12 + 6 * c
  s.body.position.z = 6 * sn
  s.head.rotation.x = a
  s.head.position.y = -12 + 12 * c
  s.head.position.z = 12 * sn
  for (const arm of [s.leftArm, s.rightArm]) {
    arm.rotation.x = a
    arm.position.y = -12 + 10 * c
    arm.position.z = 10 * sn
  }
  // 披风挂在背部顶端，跟着上身一起倾斜
  p.cape.position.y = -4 + 12 * c + 2 * sn
  p.cape.position.z = 12 * sn - 2 * c
  p.cape.rotation.x = CAPE_ANGLE + a
}

interface SkinAction {
  /** 播放多久后回到待机（毫秒） */
  ms: number
  make: () => PlayerAnimation
}

/** 用逐帧函数定义一个动作：fn(player, 已播放的秒数, 整体强度 0~1) */
function custom(dur: number, fn: (p: PlayerObject, t: number, k: number) => void): SkinAction {
  return {
    ms: Math.round(dur * 1000),
    make: () => new FunctionAnimation((p, t) => fn(p, t, envelope(t, dur))),
  }
}

const ACTIONS: Record<SkinActionId, SkinAction> = {
  // ── 游戏原有动作（skinview3d 自带） ──
  walk: { ms: 3200, make: () => new WalkingAnimation() },
  run: { ms: 3000, make: () => new RunningAnimation() },
  sneak: {
    ms: 3200,
    make: () => {
      // 潜行：蹲下保持住，同时腿小幅交替摆动、手臂反向配合，像在悄悄往前挪
      const a = new CrouchAnimation()
      a.showProgress = true
      a.runOnce = true
      a.addAnimation((p, t) => {
        const sw = Math.sin(t * 5) * smooth((t - 0.15) / 0.3)
        p.skin.leftLeg.rotation.x = sw * 0.35
        p.skin.rightLeg.rotation.x = -sw * 0.35
        p.skin.leftArm.rotation.x -= sw * 0.25
        p.skin.rightArm.rotation.x += sw * 0.25
      })
      return a
    },
  },
  punch: { ms: 2000, make: () => new HitAnimation() },
  fly: { ms: 3600, make: () => new FlyingAnimation() },

  // ── 日常小动作 ──
  wave: { ms: 2600, make: () => new WaveAnimation('right') },
  nod: custom(2, (p, t, k) => {
    p.skin.head.rotation.x = 0.34 * (0.5 - 0.5 * Math.cos(t * Math.PI * 3)) * k
    restArms(p, t)
  }),
  shake: custom(1.8, (p, t, k) => {
    p.skin.head.rotation.y = 0.5 * Math.sin(t * Math.PI * 3.2) * k
    p.skin.head.rotation.x = 0.06 * k
    restArms(p, t)
  }),
  bow: custom(2.4, (p, t) => {
    // 0.6 秒弯下去，停 0.8 秒，0.6 秒直起来
    bend(p, 0.8 * (smooth(t / 0.6) - smooth((t - 1.4) / 0.6)))
    restArms(p, t)
  }),
  sit: custom(3.4, (p, t) => {
    // 原地坐到地上：双腿向前伸、略微分开，身体整体下降一条腿的高度
    const s = p.skin
    const k = smooth(t / 0.6) - smooth((t - 2.8) / 0.6)
    p.position.y = -9.5 * k
    s.leftLeg.rotation.x = -1.5 * k
    s.rightLeg.rotation.x = -1.5 * k
    s.leftLeg.rotation.z = 0.18 * k
    s.rightLeg.rotation.z = -0.18 * k
    s.leftArm.rotation.x = -0.55 * k
    s.rightArm.rotation.x = -0.55 * k
    s.leftArm.rotation.z = 0.06 + 0.06 * k
    s.rightArm.rotation.z = -0.06 - 0.06 * k
    s.head.rotation.x = 0.08 * k
    // 坐下后披风往后铺开，不插进地面
    p.cape.rotation.x = CAPE_ANGLE + (0.62 - CAPE_ANGLE) * k
  }),

  // ── 整活动作 ──
  dance: custom(4, (p, t, k) => {
    // 每半秒一拍：身体跟着拍子往下顿、左右摇摆，双臂交替往前上方举，同侧的腿往外踢
    const s = p.skin
    const ph = t * Math.PI * 2
    const sw = Math.sin(ph)
    const beat = Math.abs(sw)
    const up = Math.max(0, sw)
    const down = Math.max(0, -sw)
    p.position.y = -0.8 * beat * k
    p.rotation.z = 0.07 * sw * k
    p.rotation.y = 0.2 * Math.sin(ph / 2) * k
    s.head.rotation.z = -0.12 * sw * k
    s.head.rotation.x = 0.1 * beat * k
    s.leftArm.rotation.x = -1.6 * up * k
    s.leftArm.rotation.z = 0.06 + 0.4 * up * k
    s.rightArm.rotation.x = -1.6 * down * k
    s.rightArm.rotation.z = -0.06 - 0.4 * down * k
    s.leftLeg.rotation.z = 0.2 * up * k
    s.rightLeg.rotation.z = -0.2 * down * k
  }),
  spin: custom(2.4, (p, t, k) => {
    // 张开双臂原地转两圈，先加速后减速；转得越快披风甩得越开
    const s = p.skin
    const u = clamp01(t / 2.4)
    p.rotation.y = Math.PI * 4 * smooth(u)
    s.leftArm.rotation.z = 0.06 + 0.75 * k
    s.rightArm.rotation.z = -0.06 - 0.75 * k
    s.head.rotation.x = -0.08 * k
    p.cape.rotation.x = CAPE_ANGLE + 3.6 * u * (1 - u)
  }),
  backflip: custom(2.2, (p, t) => {
    const s = p.skin
    let y = 0
    let rot = 0
    let arm = 0
    let leg = 0
    if (t < 0.3) {
      // 下蹲蓄力，双臂向后摆
      const d = smooth(t / 0.3)
      y = -2 * d
      arm = 0.9 * d
    } else if (t < 1.1) {
      // 起跳：绕腰部向后翻一整圈，双臂甩过头顶再收回，双腿收向胸前
      const u = (t - 0.3) / 0.8
      y = 4.5 * Math.sin(Math.PI * u) - 2 * (1 - u)
      rot = -Math.PI * 2 * smooth(u)
      arm = u < 0.25 ? 0.9 - 3.7 * smooth(u / 0.25) : -2.8 + 2.4 * smooth((u - 0.25) / 0.75)
      leg = -1.2 * Math.sin(Math.PI * u)
    } else if (t < 1.5) {
      // 落地缓冲
      const v = (t - 1.1) / 0.4
      y = -1.5 * Math.sin(Math.PI * v)
      arm = -0.4 * (1 - smooth(v))
    }
    const open = 0.08 + 0.12 * clamp01(-arm / 2.8)
    p.position.y = y
    p.rotation.x = rot
    s.leftArm.rotation.x = arm
    s.rightArm.rotation.x = arm
    s.leftArm.rotation.z = open
    s.rightArm.rotation.z = -open
    s.leftLeg.rotation.x = leg
    s.rightLeg.rotation.x = leg
  }),
  rave: custom(3.6, (p, t, k) => {
    // 原地蹦迪：每拍蹦一下，右手举过头顶跟着拍子挥，左手在胸前上下打拍子，跟着点头
    const s = p.skin
    const ph = t * Math.PI * 2 * 2.4
    const beat = Math.sin(ph)
    p.position.y = 2.4 * Math.abs(Math.sin(ph / 2)) * k
    p.rotation.y = 0.3 * Math.sin(ph / 4) * k
    s.rightArm.rotation.x = (-2.7 + 0.35 * beat) * k
    s.rightArm.rotation.z = -0.06 - 0.22 * k
    s.leftArm.rotation.x = (-0.9 - 0.45 * beat) * k
    s.leftArm.rotation.z = 0.06 + 0.15 * k
    s.head.rotation.x = 0.22 * Math.max(0, beat) * k
    s.leftLeg.rotation.x = 0.22 * beat * k
    s.rightLeg.rotation.x = -0.22 * beat * k
  }),
  yangge: custom(4.2, (p, t, k) => {
    // 扭秧歌：上身左右扭、胯部轻摆，每踏一步往下顿一下；双手一前一后甩到胸前（像甩手绢），甩到前面时往外翻
    const s = p.skin
    const ph = t * Math.PI * 2 * 1.1
    const sw = Math.sin(ph)
    p.rotation.y = 0.3 * sw * k
    p.rotation.z = 0.05 * Math.cos(ph) * k
    p.position.y = -0.7 * Math.abs(sw) * k
    s.head.rotation.y = -0.18 * sw * k
    s.head.rotation.z = 0.1 * sw * k
    s.rightArm.rotation.x = (-0.55 - 0.75 * sw) * k
    s.leftArm.rotation.x = (-0.55 + 0.75 * sw) * k
    s.rightArm.rotation.z = -0.06 - 0.3 * Math.max(0, sw) * k
    s.leftArm.rotation.z = 0.06 + 0.3 * Math.max(0, -sw) * k
    s.leftLeg.rotation.x = -0.4 * Math.max(0, sw) * k
    s.rightLeg.rotation.x = -0.4 * Math.max(0, -sw) * k
  }),
}

/** 播放一段动作，结束后回到待机 */
function play(id: SkinActionId) {
  const v = viewer
  if (!v || !props.animated) return
  const a = ACTIONS[id]
  window.clearTimeout(actionTimer)
  v.animation = a.make()
  actionTimer = window.setTimeout(idle, a.ms)
}

function wave() {
  play('wave')
}
function walk() {
  play('walk')
}
defineExpose({ wave, walk, act: play })

async function loadSkin() {
  const v = viewer
  if (!v) return
  const my = ++loadSeq
  try {
    await v.loadSkin(props.skin, { model: props.slim ? 'slim' : 'default' })
    if (my === loadSeq && viewer === v) ready.value = true
  } catch (e) {
    console.warn('皮肤贴图加载失败', e)
  }
}

function loadCape() {
  const v = viewer
  if (!v) return
  const cape = props.cape
  if (cape) {
    v.loadCape(cape).catch((e: unknown) => console.warn('披风贴图加载失败', e))
  } else {
    v.loadCape(null)
  }
}

// 区分“点一下”和“拖动旋转”：按下到松开移动不超过 5 像素算点击
let downAt: { x: number; y: number } | null = null
function onDown(e: PointerEvent) {
  downAt = { x: e.clientX, y: e.clientY }
}
function onUp(e: PointerEvent) {
  if (downAt && Math.hypot(e.clientX - downAt.x, e.clientY - downAt.y) < 5) wave()
  downAt = null
}

onMounted(() => {
  const el = host.value
  const cv = canvas.value
  if (!el || !cv) return
  try {
    viewer = new SkinViewer({
      canvas: cv,
      width: Math.max(1, el.clientWidth),
      height: Math.max(1, el.clientHeight),
      zoom: 0.84,
      fov: 40,
    })
  } catch (e) {
    console.warn('3D 皮肤预览初始化失败', e)
    viewer = null
    emit('failed')
    return
  }
  viewer.controls.enableZoom = false
  viewer.controls.enablePan = false
  // 稍微侧一点，比正对着更有立体感
  viewer.playerWrapper.rotation.y = 0.45
  idle()
  loadSkin()
  loadCape()
  ro = new ResizeObserver(() => {
    if (viewer && el.clientWidth > 0 && el.clientHeight > 0) viewer.setSize(el.clientWidth, el.clientHeight)
  })
  ro.observe(el)
})

watch(
  () => [props.skin, props.slim] as const,
  () => loadSkin(),
)
watch(
  () => props.cape,
  () => loadCape(),
)
watch(
  () => props.animated,
  () => idle(),
)

onBeforeUnmount(() => {
  window.clearTimeout(actionTimer)
  ro?.disconnect()
  ro = null
  const v = viewer
  viewer = null
  if (v) {
    const renderer = v.renderer
    v.dispose()
    try {
      renderer.forceContextLoss()
    } catch {
      /* 已经释放 */
    }
  }
})
</script>

<template>
  <div ref="host" class="sv3d" :class="{ ready }">
    <canvas ref="canvas" class="sv-canvas" title="拖动旋转，点一下打招呼" @pointerdown="onDown" @pointerup="onUp" />
  </div>
</template>

<style scoped>
.sv3d {
  position: relative;
  width: 100%;
  height: 100%;
  min-height: 0;
}
.sv-canvas {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  display: block;
  cursor: grab;
  opacity: 0;
  transform: translateY(8px) scale(0.96);
  transition: opacity 0.4s var(--ease-out), transform 0.7s var(--spring);
}
.sv-canvas:active {
  cursor: grabbing;
}
.sv3d.ready .sv-canvas {
  opacity: 1;
  transform: none;
}
</style>
