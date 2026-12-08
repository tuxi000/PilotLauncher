// 皮肤：默认占位形象、外置/微软账户皮肤缓存、头像（皮肤的头部 + 帽子层）
import { reactive } from 'vue'
import { api, type AccountView, type SkinView } from './api'

/**
 * 默认占位形象（离线账户、没有设置皮肤的外置账户）。
 *
 * 不再内置 Minecraft 的 Steve / Alex 默认皮肤贴图——那是 Mojang 的素材，启动器不能自己打包分发。
 * 这里改成运行时用 canvas 画一张启动器自己的 64×64 占位贴图：按标准皮肤 UV 布局给头、身体、
 * 手臂、腿各填一块纯色（配色取启动器图标的蓝色系），脸上画两个像素眼睛；第二层（帽子、外套等）
 * 区域保持透明。头像和 3D 预览都用这一张图，不需要网络，也不涉及任何第三方素材。
 */
let placeholderUrl: string | null = null
function placeholderSkin(): string {
  if (placeholderUrl) return placeholderUrl
  const cv = document.createElement('canvas')
  cv.width = 64
  cv.height = 64
  const g = cv.getContext('2d')
  if (g) {
    const fill = (color: string, x: number, y: number, w: number, h: number) => {
      g.fillStyle = color
      g.fillRect(x, y, w, h)
    }
    fill('#e8ecf8', 0, 0, 32, 16) // 头（六个面）
    fill('#3d4f9e', 0, 16, 16, 16) // 右腿
    fill('#5a7bf2', 16, 16, 24, 16) // 身体
    fill('#7b95f5', 40, 16, 16, 16) // 右臂
    fill('#3d4f9e', 16, 48, 16, 16) // 左腿
    fill('#7b95f5', 32, 48, 16, 16) // 左臂
    // 正脸在 (8,8)-(16,16)，画两只眼睛
    fill('#2a3352', 9, 12, 2, 1)
    fill('#2a3352', 13, 12, 2, 1)
  }
  placeholderUrl = cv.toDataURL('image/png')
  return placeholderUrl
}

export interface ResolvedSkin {
  /** 皮肤贴图地址（data URL；没有自定义皮肤时是启动器自己画的占位贴图） */
  url: string
  slim: boolean
  /** 只有微软账户的官方披风会显示；外置登录（第三方皮肤站）的披风不显示 */
  cape: string | null
  /** 是否为账户自己的皮肤（false 表示占位形象） */
  custom: boolean
}

const state = reactive({
  skins: {} as Record<string, SkinView>,
  loading: {} as Record<string, boolean>,
})

export function defaultSkin(): ResolvedSkin {
  return { url: placeholderSkin(), slim: false, cape: null, custom: false }
}

/** 账户当前应显示的皮肤（外置皮肤还没取到时先显示占位形象） */
export function resolveSkin(acc: AccountView | null | undefined): ResolvedSkin {
  if (!acc) return defaultSkin()
  const s = state.skins[acc.id]
  // 后端已经不会返回第三方披风，这里再按账户类型兜一层：只有微软账户显示披风
  const cape = acc.kind === 'microsoft' ? (s?.cape ?? null) : null
  if (s?.skin) return { url: s.skin, slim: s.slim, cape, custom: true }
  return defaultSkin()
}

export function skinLoading(id: string | null | undefined): boolean {
  return !!id && !!state.loading[id]
}

export function skinError(id: string | null | undefined): string | null {
  if (!id) return null
  return state.skins[id]?.error ?? null
}

/** 读取外置登录账户的皮肤（后端会缓存到 cache/skins/）；离线账户不需要请求 */
export async function loadSkin(acc: AccountView, force = false) {
  // 离线账户没有真正的皮肤来源；外置登录和微软账户都走后端的 get_account_skin
  if (acc.kind === 'offline') return
  if (state.loading[acc.id]) return
  if (!force && state.skins[acc.id]) return
  state.loading[acc.id] = true
  try {
    state.skins[acc.id] = await api.accountSkin(acc.id, force)
  } catch (e) {
    console.warn('读取皮肤失败', e)
  } finally {
    delete state.loading[acc.id]
  }
}

export function loadSkins(list: AccountView[]) {
  for (const a of list) void loadSkin(a)
  // 已删除账户的缓存一并清掉
  const ids = new Set(list.map((a) => a.id))
  for (const id of Object.keys(state.skins)) if (!ids.has(id)) delete state.skins[id]
}

// ───── 头像：取皮肤的 8×8 头部，叠加帽子层（第二层），按像素放大显示 ─────

const heads = new Map<string, Promise<string>>()

function loadImage(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image()
    img.decoding = 'async'
    img.onload = () => resolve(img)
    img.onerror = () => reject(new Error('皮肤图片加载失败'))
    img.src = src
  })
}

async function renderHead(src: string): Promise<string> {
  const img = await loadImage(src)
  const w = img.naturalWidth
  const h = img.naturalHeight
  if (w < 64 || h < 32 || (h !== w && h * 2 !== w)) throw new Error('不是有效的皮肤贴图')
  // 高清皮肤（128×128 等）按比例取
  const k = w / 64
  const s = Math.round(8 * k)
  const sheet = document.createElement('canvas')
  sheet.width = w
  sheet.height = h
  const sctx = sheet.getContext('2d', { willReadFrequently: true })
  if (!sctx) throw new Error('无法创建画布')
  sctx.drawImage(img, 0, 0)

  const out = document.createElement('canvas')
  out.width = s
  out.height = s
  const ctx = out.getContext('2d')
  if (!ctx) throw new Error('无法创建画布')
  ctx.imageSmoothingEnabled = false
  ctx.drawImage(sheet, 8 * k, 8 * k, s, s, 0, 0, s, s)

  // 帽子层：64×32 的旧格式皮肤如果这一块完全不透明，游戏会当作没有帽子（否则常见的黑色底会盖住脸）
  const hat = sctx.getImageData(40 * k, 8 * k, s, s).data
  let opaque = true
  let visible = false
  for (let i = 3; i < hat.length; i += 4) {
    if (hat[i] < 255) opaque = false
    if (hat[i] > 0) visible = true
  }
  const legacy = h * 2 === w
  if (visible && !(legacy && opaque)) ctx.drawImage(sheet, 40 * k, 8 * k, s, s, 0, 0, s, s)
  return out.toDataURL('image/png')
}

/** 皮肤贴图 → 头像 data URL（结果缓存） */
export function headUrl(skinUrl: string): Promise<string> {
  let p = heads.get(skinUrl)
  if (!p) {
    p = renderHead(skinUrl)
    heads.set(skinUrl, p)
    p.catch(() => heads.delete(skinUrl))
    if (heads.size > 64) {
      const oldest = heads.keys().next().value
      if (oldest !== undefined && oldest !== skinUrl) heads.delete(oldest)
    }
  }
  return p
}
