<script setup lang="ts">
// 更多页:帮助链接、知识库、自定义下载文件、反馈入口。液态玻璃风格,和设置页用同一套卡片/分组样式。
import { computed, ref, watch } from 'vue'
import Icon from '../components/Icon.vue'
import GlassSelect from '../components/GlassSelect.vue'
import GlassDialog from '../components/GlassDialog.vue'
import { KNOWLEDGE, type KnowledgeArticle } from '../knowledge'
import type { SelectOption } from '../selectOption'
import {
  api,
  errMsg,
  CUSTOM_TARGET_EXT,
  CUSTOM_TARGET_LABEL,
  type CustomTargetKind,
} from '../api'
import { store, toast, toastError } from '../store'

// ───── 帮助 ─────

interface HelpLink {
  icon: string
  title: string
  desc: string
  url: string
}

const HELP_LINKS: HelpLink[] = [
  {
    icon: 'globe',
    title: '中文 Minecraft Wiki',
    desc: '游戏机制、物品、版本更新日志,最全的中文资料站',
    url: 'https://zh.minecraft.wiki/',
  },
  {
    icon: 'puzzle',
    title: 'MC 百科(mcmod.cn)',
    desc: '模组与整合包的中文资料库:模组介绍、前置、教程',
    url: 'https://www.mcmod.cn/',
  },
  {
    icon: 'package',
    title: '启动器使用说明(本项目 README)',
    desc: 'PilotLauncher 自己的说明文档:上手步骤、常见问题、从源码构建',
    url: 'https://github.com/tuxi000/PilotLauncher#readme',
  },
]

function openHelp(url: string) {
  api.openUrl(url).catch(toastError)
}

// ───── 知识库(本地文章,不联网) ─────

const article = ref<KnowledgeArticle | null>(null)
const articleOpen = ref(false)
function openArticle(a: KnowledgeArticle) {
  article.value = a
  articleOpen.value = true
}

// ───── 自定义下载文件 ─────

const TARGET_OPTIONS: SelectOption<CustomTargetKind>[] = (
  ['mods', 'resourcepacks', 'shaderpacks', 'save', 'config'] as CustomTargetKind[]
).map((k) => ({ value: k, label: CUSTOM_TARGET_LABEL[k] }))

const instanceOptions = computed<SelectOption<string>[]>(() =>
  store.instances.map((i) => ({ value: i.name, label: i.name, sub: i.mcVersion })),
)

const dlUrl = ref('')
const dlInstance = ref<string>('')
const dlTarget = ref<CustomTargetKind>('mods')
const dlSave = ref('')
const dlFilename = ref('')
const dlSubmitting = ref(false)
const saves = ref<string[]>([])
const saveOptions = computed<SelectOption<string>[]>(() => saves.value.map((s) => ({ value: s, label: s })))

watch([dlInstance, dlTarget], async ([inst, target]) => {
  saves.value = []
  dlSave.value = ''
  if (target !== 'save' || !inst) return
  try {
    saves.value = await api.listSaves(inst)
    dlSave.value = saves.value[0] ?? ''
  } catch {
    /* 没有存档也无所谓,表单会提示先选一个 */
  }
})

/** 猜测下载后的文件名(手动填的优先,否则从 URL 取最后一段),仅用于前端的扩展名提示 */
const guessedName = computed(() => {
  const override = dlFilename.value.trim()
  if (override) return override
  const u = dlUrl.value.trim().split(/[?#]/)[0]
  const last = u.split('/').filter(Boolean).pop() ?? ''
  try {
    return decodeURIComponent(last)
  } catch {
    return last
  }
})

/** 扩展名和目标文件夹"看起来"不匹配时给一句警示,不阻止提交——用户可能确实知道自己在做什么 */
const extWarning = computed(() => {
  const expect = CUSTOM_TARGET_EXT[dlTarget.value]
  if (!expect || !guessedName.value) return ''
  const ok = guessedName.value.toLowerCase().endsWith(expect)
  return ok ? '' : `这个文件看起来不是 ${expect} 文件,但 ${CUSTOM_TARGET_LABEL[dlTarget.value]} 通常放 ${expect};仍然可以继续下载`
})

const canSubmit = computed(() => {
  if (!dlUrl.value.trim() || !dlInstance.value) return false
  if (dlTarget.value === 'save' && !dlSave.value) return false
  return true
})

async function submitDownload() {
  if (!canSubmit.value) return
  dlSubmitting.value = true
  try {
    await api.downloadCustomFile(
      dlInstance.value,
      dlUrl.value.trim(),
      { kind: dlTarget.value, save: dlTarget.value === 'save' ? dlSave.value : null },
      dlFilename.value.trim() || null,
    )
    toast('已开始下载,进度见"下载 → 任务"', 'success')
    dlUrl.value = ''
    dlFilename.value = ''
  } catch (e) {
    toast(errMsg(e), 'error', 8000)
  } finally {
    dlSubmitting.value = false
  }
}

// ───── 反馈 ─────

function openFeedback() {
  api.openUrl('https://github.com/tuxi000/PilotLauncher/issues/new').catch(toastError)
}
</script>

<template>
  <section class="page">
    <header class="page-head">
      <h2>更多</h2>
    </header>

    <div class="scroll stagger">
      <!-- 帮助 -->
      <div class="glass card group">
        <h3 class="section-title"><Icon name="info" /> 帮助</h3>
        <div class="links-grid">
          <button v-for="l in HELP_LINKS" :key="l.url" class="link-card glass-lite lift" @click="openHelp(l.url)">
            <span class="lc-ico"><Icon :name="l.icon" :size="20" /></span>
            <span class="lc-text">
              <span class="lc-title">{{ l.title }}</span>
              <span class="faint lc-desc">{{ l.desc }}</span>
            </span>
            <Icon name="external" :size="15" class="faint lc-go" />
          </button>
        </div>
      </div>

      <!-- 知识库 -->
      <div class="glass card group">
        <h3 class="section-title"><Icon name="layers" /> 知识库</h3>
        <div v-for="c in KNOWLEDGE" :key="c.id" class="kb-cat">
          <div class="kb-cat-title"><Icon :name="c.icon" :size="16" /> {{ c.title }}</div>
          <div class="links-grid">
            <button v-for="a in c.articles" :key="a.id" class="link-card glass-lite lift" @click="openArticle(a)">
              <span class="lc-text">
                <span class="lc-title">{{ a.title }}</span>
                <span class="faint lc-desc">{{ a.summary }}</span>
              </span>
              <Icon name="chevron" :size="15" class="faint lc-go" />
            </button>
          </div>
        </div>
      </div>

      <!-- 自定义下载文件 -->
      <div class="glass card group">
        <h3 class="section-title"><Icon name="download" /> 自定义下载文件</h3>
        <p class="faint intro">
          输入一个直链 URL,选好目标实例和文件夹类型,用现有的下载器下载到对应位置;进度照常显示在"下载 → 任务"里。
        </p>
        <div class="field">
          <label>直链 URL</label>
          <input v-model="dlUrl" class="input" placeholder="https://example.com/some-mod.jar" spellcheck="false" />
        </div>
        <div class="two">
          <div class="field">
            <label>目标实例</label>
            <GlassSelect
              v-model="dlInstance"
              :options="instanceOptions"
              placeholder="(还没有实例)"
              empty-text="还没有实例"
            />
          </div>
          <div class="field">
            <label>目标文件夹类型</label>
            <GlassSelect v-model="dlTarget" :options="TARGET_OPTIONS" />
          </div>
        </div>
        <div v-if="dlTarget === 'save'" class="field">
          <label>存档</label>
          <GlassSelect
            v-model="dlSave"
            :options="saveOptions"
            placeholder="(该实例还没有存档)"
            empty-text="还没有存档"
          />
        </div>
        <div class="field">
          <label>文件名(可选,留空自动从 URL 或响应头解析)</label>
          <input v-model="dlFilename" class="input" placeholder="例如 my-mod.jar" spellcheck="false" />
        </div>
        <p v-if="extWarning" class="warn-text"><Icon name="alert" :size="14" /> {{ extWarning }}</p>
        <div class="row submit-row">
          <span class="spacer" />
          <button class="btn primary" :disabled="!canSubmit || dlSubmitting" @click="submitDownload">
            <span v-if="dlSubmitting" class="spinner" />
            <Icon v-else name="download" :size="15" />
            下载
          </button>
        </div>
      </div>

      <!-- 反馈 -->
      <div class="glass card group">
        <h3 class="section-title"><Icon name="heart" /> 反馈</h3>
        <button class="link-card glass-lite lift" @click="openFeedback">
          <span class="lc-ico"><Icon name="code" :size="20" /></span>
          <span class="lc-text">
            <span class="lc-title">提交 Issue</span>
            <span class="faint lc-desc">反馈问题或建议,需要 GitHub 账号登录</span>
          </span>
          <Icon name="external" :size="15" class="faint lc-go" />
        </button>
      </div>
    </div>

    <GlassDialog :open="articleOpen" :title="article?.title ?? ''" :width="620" @close="articleOpen = false">
      <div v-if="article" class="kb-article">
        <template v-for="(b, i) in article.body" :key="i">
          <h4 v-if="b.h">{{ b.h }}</h4>
          <p v-if="b.p">{{ b.p }}</p>
          <ul v-if="b.list">
            <li v-for="(item, k) in b.list" :key="k">{{ item }}</li>
          </ul>
        </template>
      </div>
    </GlassDialog>
  </section>
</template>

<style scoped>
.page {
  height: 100%;
  display: flex;
  flex-direction: column;
  padding: 22px 26px 0;
  gap: 14px;
}
.page-head h2 {
  font-size: 24px;
}
.scroll {
  flex: 1;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 2px 4px 26px 0;
}
.group {
  --radius: 24px;
  --blur: 18px;
  display: flex;
  flex-direction: column;
  gap: 12px;
  flex: none;
}
.intro {
  margin: -2px 0 2px;
  font-size: 12.5px;
  line-height: 1.6;
}
.links-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
  gap: 10px;
}
.link-card {
  --radius: 16px;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 14px;
  border: none;
  cursor: pointer;
  text-align: left;
  color: var(--text);
  transition: transform 0.45s var(--spring);
}
.link-card:hover {
  transform: translateY(-2px) scale(1.01);
}
.lc-ico {
  display: grid;
  place-items: center;
  width: 36px;
  height: 36px;
  flex: none;
  border-radius: 11px;
  color: var(--accent);
  background: color-mix(in srgb, var(--accent) 14%, transparent);
}
.lc-text {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.lc-title {
  font-weight: 650;
  font-size: 13.5px;
}
.lc-desc {
  font-size: 12px;
  line-height: 1.4;
}
.lc-go {
  flex: none;
}
.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.field label {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--text-2);
}
.two {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
}
.warn-text {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0;
  font-size: 12.5px;
  color: color-mix(in srgb, var(--warning) 75%, var(--text));
}
.submit-row {
  display: flex;
  align-items: center;
}
.kb-cat {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.kb-cat-title {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12.5px;
  font-weight: 600;
  color: var(--text-2);
}
.kb-article {
  font-size: 13px;
  line-height: 1.7;
}
.kb-article h4 {
  font-size: 14px;
  margin: 14px 0 4px;
}
.kb-article h4:first-child {
  margin-top: 0;
}
.kb-article p {
  margin: 0 0 6px;
}
.kb-article ul {
  margin: 0 0 6px;
  padding-left: 18px;
}
.kb-article li + li {
  margin-top: 3px;
}
</style>
