<script setup lang="ts">
// 开场动画：无条件完整播放一遍，不做跳过判断，不受"界面动画"开关或系统"减少动画"
// 设置影响（详见 base.css 里对 .splash 及其后代的排除规则）。
//
// === 第十轮：立方体 + 圆环旋转，去掉"扫光"这一段 ===
// 用户要的是：六边形立方体（三面不同明暗，一眼看出是立方体）+ 外面虚线/圆环转一圈，
// 这两个效果保留；去掉扫光（和之前曾经有过的淡出）这类额外动效——这些是额外加上去的，
// 之前反复出现的"最后一刻方块跑到左上角"问题就发生在这些额外阶段，直接去掉就不会再有
// 发生的地方。
//
// 结构上的关键点（避免重新踩前几轮的坑）：
//   - 立方体用两层元素：.box（只负责定位 top:50%/left:50% + translate(-50%,-50%) 居中、
//     transform 缩放动画、filter 投影）和 .hex（.box 的子元素，只负责 clip-path 六边形
//     裁剪，没有 filter）——这是因为同一个元素同时用 clip-path + filter + 动画 transform
//     曾经导致立方体在动画中整体不可见，拆成两层后两者不再叠加在同一个元素上。
//   - 圆环用简单的实心细圆环（border-radius:50% + 实心 border），不用虚线——虚线圆角拼接
//     处的渲染在之前反复出现变形问题，实心圆环没有虚线模式需要计算，是最稳的画法。
//   - 圆环转完整一圈后直接结束，没有扫光、没有淡出——方块和圆环全程只有 translate(居中，
//     固定不变) + scale/rotate(逐渐变化) 这两类 transform，没有第二个会变化的位移量，
//     不存在"末尾再移动一次"的空间。
//
// 状态机：
//   pending   -> 还没进入 onMounted 的第一帧，什么都不渲染
//   box-in    -> 立方体从几乎看不见的点缩放放大到正常大小
//   ring-spin -> 立方体外面出现一个圆环，原地旋转整整一圈（360°），大小不变
//   done      -> 整个遮罩从 DOM 里移除，露出下面早已挂载好的主界面
import { onBeforeUnmount, onMounted, ref } from 'vue'

const emit = defineEmits<{ (e: 'done'): void }>()

type Phase = 'pending' | 'box-in' | 'ring-spin' | 'done'
const phase = ref<Phase>('pending')

/** 各阶段时长（ms）。总时长 450+950 = 1400ms */
const BOX_IN_MS = 450
const RING_MS = 950

let timers: number[] = []
function after(ms: number, fn: () => void) {
  timers.push(window.setTimeout(fn, ms))
}
function clearTimers() {
  timers.forEach((t) => window.clearTimeout(t))
  timers = []
}

function finish() {
  clearTimers()
  phase.value = 'done'
  emit('done')
}

function play() {
  phase.value = 'box-in'
  after(BOX_IN_MS, () => {
    phase.value = 'ring-spin'
    after(RING_MS, finish)
  })
}

// 没有任何跳过能力（点击/Esc/跳过按钮都不存在），不注册任何 keydown 监听。

onMounted(() => {
  play()
})

onBeforeUnmount(() => {
  clearTimers()
})
</script>

<template>
  <div v-if="phase !== 'done'" class="splash" role="presentation">
    <template v-if="phase !== 'pending'">
      <div class="stage">
        <!-- .box：只负责定位/transform/动画/投影（filter），不再有 clip-path -->
        <div class="box" :class="phase">
          <!-- .hex：真正做六边形裁剪的元素，没有 filter，只有 clip-path -->
          <div class="hex">
            <div class="face face-top" />
            <div class="face face-left" />
            <div class="face face-right" />
          </div>
        </div>
        <!-- .ring：简单实心细圆环，不用虚线，避免虚线圆角拼接处的渲染问题 -->
        <div v-if="phase === 'ring-spin'" class="ring" />
      </div>
    </template>
  </div>
</template>

<style scoped>
.splash {
  position: fixed;
  inset: 0;
  z-index: 500;
  overflow: hidden;
  /* 启动器图标的主色蓝，固定写死，不跟随系统深浅色主题 */
  background: #5a7bf2;
}
.stage {
  position: absolute;
  inset: 0;
}

.box {
  position: absolute;
  top: 50%;
  left: 50%;
  /* 正六边形外轮廓包围盒：外接圆半径 R=74px，宽:高 = sqrt(3):2 */
  width: 128.17px;
  height: 148px;
  opacity: 0;
  transform: translate(-50%, -50%) scale(0.04);
  filter: drop-shadow(0 16px 34px rgba(8, 16, 54, 0.45));
  animation: splash-box-in 0.45s var(--spring) forwards;
}
/* 六边形缩放到位后保持静止：ring-spin 阶段不再重新触发入场动画 */
.box.ring-spin {
  animation: none;
  opacity: 1;
  transform: translate(-50%, -50%) scale(1);
}

.hex {
  position: absolute;
  inset: 0;
  clip-path: polygon(50% 0%, 100% 25%, 100% 75%, 50% 100%, 0% 75%, 0% 25%);
}

/* 立方体三个面：顶面最亮、两个侧面深浅不同的蓝，颜色沿用之前从 icon.png 实际取色的结果 */
.face {
  position: absolute;
  inset: 0;
}
.face-top {
  clip-path: polygon(50% 0%, 100% 25%, 50% 50%, 0% 25%);
  background: #fafbff;
}
.face-left {
  clip-path: polygon(0% 25%, 50% 50%, 50% 100%, 0% 75%);
  background: #b5c4f9;
}
.face-right {
  clip-path: polygon(100% 25%, 100% 75%, 50% 100%, 50% 50%);
  background: #7b95f5;
}

.ring {
  position: absolute;
  top: 50%;
  left: 50%;
  width: 222px;
  height: 222px;
  border-radius: 50%;
  border: 3px solid rgba(255, 255, 255, 0.55);
  opacity: 0;
  animation: splash-ring 0.95s var(--ease-out) forwards;
}

@keyframes splash-box-in {
  0% {
    opacity: 0;
    transform: translate(-50%, -50%) scale(0.04);
  }
  58% {
    opacity: 1;
    transform: translate(-50%, -50%) scale(1.05);
  }
  100% {
    opacity: 1;
    transform: translate(-50%, -50%) scale(1);
  }
}
@keyframes splash-ring {
  0% {
    opacity: 0;
    transform: translate(-50%, -50%) scale(0.82) rotate(0deg);
  }
  18% {
    opacity: 1;
    transform: translate(-50%, -50%) scale(1) rotate(0deg);
  }
  100% {
    opacity: 1;
    transform: translate(-50%, -50%) scale(1) rotate(360deg);
  }
}
</style>
