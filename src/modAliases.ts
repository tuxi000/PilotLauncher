// 模组资源中文名 / 俗称 <-> 英文搜索关键词 映射表（Modrinth / CurseForge 搜索框用）。
// 这张表现在定位是"最常见模组的快速命中表"：只收录最高频、最确定的官方中文名或国内社区常见叫法
// （参考 MC百科 / 国内论坛 / 下载量长期靠前的模组和整合包），命中了直接用、不联网，最快最稳。
// 查不到的模组：CommunityBrowser.vue 的 search() 会在输入包含中文字符时联网查 MC百科搜索页兜底猜
// 几个英文关键词（有超时保护，失败/超时/没查到都安静退回原始输入，绝不能让这一步拖慢或卡住搜索体验）。
// 这张表仍然可以继续补高频条目，直接往 MOD_ALIASES 数组里加即可——
//
// 本轮（第三轮修正）把原来耦合在一个字符串里的"中文名"拆成了三个独立字段：
//   zh      —— 标准中文名，每条唯一，用于结果列表里的反查显示（英文标题 -> 中文名）
//   aliases —— 中文别名/俗称集合，用于"中文输入 -> 英文关键词"这个方向的模糊匹配
//              （translateModKeyword 用这个字段；不强制包含 zh 本身）
//   keywords —— 翻译成的英文搜索关键词（官方项目名），会拼接成一个查询串一起搜，
//               同时也是 findChineseName() 反查比对用的字段（英文标题 -> 中文名这个新方向）
// 三个字段职责完全独立，不要把中文名和英文名拼在同一个字符串里。

export interface ModAlias {
  /** 标准中文名（用于结果列表反查显示时的主标题，每条唯一） */
  zh: string
  /** 中文别名 / 俗称（全部小写化后做精确或子串匹配，不需要包含 zh 本身） */
  aliases: string[]
  /** 翻译成的搜索关键词（英文项目名），会拼接成一个查询串一起搜；同时也是 findChineseName() 反查比对用的字段 */
  keywords: string[]
}

export const MOD_ALIASES: ModAlias[] = [
  // ── 机械/建筑/地图/光影/物品图鉴等（高频基础条目，原表扩充） ──
  { zh: '机械动力', aliases: ['机械动力'], keywords: ['Create'] },
  { zh: '匠魂', aliases: ['匠魂'], keywords: ['Tinkers\' Construct'] },
  { zh: '植物魔法', aliases: ['植物魔法'], keywords: ['Botania'] },
  { zh: '血魔法', aliases: ['血魔法'], keywords: ['Blood Magic'] },
  { zh: '暮色森林', aliases: ['暮色森林'], keywords: ['Twilight Forest'] },
  { zh: '沉浸工程', aliases: ['沉浸工程'], keywords: ['Immersive Engineering'] },
  { zh: '应用能源2', aliases: ['应用能源2', 'ae2'], keywords: ['Applied Energistics 2'] },
  { zh: '群峰', aliases: ['群峰'], keywords: ['Biomes O\' Plenty'] },
  { zh: '传送石', aliases: ['传送石'], keywords: ['Waystones'] },
  { zh: '收纳抽屉', aliases: ['收纳抽屉'], keywords: ['Storage Drawers'] },
  { zh: '铁箱子', aliases: ['铁箱子'], keywords: ['Iron Chests'] },
  { zh: '起源', aliases: ['起源'], keywords: ['Origins'] },
  { zh: '农夫乐事', aliases: ['农夫乐事'], keywords: ['Farmer\'s Delight'] },
  { zh: '投影', aliases: ['投影'], keywords: ['Litematica'] },
  { zh: '小地图', aliases: ['小地图'], keywords: ['Xaero\'s Minimap'] },
  { zh: '地图模组', aliases: ['地图模组'], keywords: ['JourneyMap'] },
  { zh: '光影', aliases: ['光影', '光影包'], keywords: ['Iris Shaders'] },
  { zh: '钠', aliases: ['渲染优化', '钠'], keywords: ['Sodium'] },
  { zh: '锂', aliases: ['锂'], keywords: ['Lithium'] },
  { zh: '星光', aliases: ['星光'], keywords: ['Starlight'] },
  { zh: '物品图鉴', aliases: ['物品图鉴', '配方查询'], keywords: ['Just Enough Items', 'JEI'] },
  { zh: '语音聊天', aliases: ['语音聊天', '语音模组'], keywords: ['Simple Voice Chat'] },
  { zh: '超视距', aliases: ['超视距'], keywords: ['Distant Horizons'] },
  { zh: '电脑模组', aliases: ['电脑模组'], keywords: ['CC: Tweaked'] },
  { zh: '星术', aliases: ['星术'], keywords: ['Astral Sorcery'] },
  { zh: '天境', aliases: ['天境'], keywords: ['The Aether'] },
  // ── 性能优化类 ──
  { zh: '磷', aliases: ['磷', '照明优化'], keywords: ['Phosphor'] },
  { zh: '铁氧体核心', aliases: ['内存优化'], keywords: ['FerriteCore'] },
  { zh: '氪', aliases: ['网络优化'], keywords: ['Krypton'] },
  { zh: '经验球合并', aliases: ['经验球合并', '经验簇'], keywords: ['Clumps'] },
  { zh: '实体剔除', aliases: ['实体剔除'], keywords: ['EntityCulling'] },
  { zh: '铷', aliases: ['铷', 'Forge版光锐'], keywords: ['Rubidium'] },
  { zh: '地毯模组', aliases: ['地毯模组', '地毯'], keywords: ['Carpet Mod', 'Carpet'] },
  { zh: '区块预生成', aliases: ['区块预生成', '预生成'], keywords: ['Chunky'] },
  { zh: '动态地图', aliases: ['动态地图', '网页地图'], keywords: ['Dynmap'] },
  // ── 建筑辅助类 ──
  { zh: '凿子', aliases: ['凿子'], keywords: ['Chisel'] },
  { zh: '回放模组', aliases: ['回放模组', '录像模组'], keywords: ['Replay Mod'] },
  { zh: '木匠方块', aliases: ['木匠方块'], keywords: ['Carpenter\'s Blocks'] },
  { zh: '建筑小工具', aliases: ['建筑小工具'], keywords: ['Building Gadgets'] },
  { zh: '投影模组', aliases: ['投影模组', '老投影'], keywords: ['Schematica'] },
  // ── 科技类 ──
  { zh: '格雷科技', aliases: ['格雷科技', '格雷'], keywords: ['GregTech'] },
  { zh: '工业时代2', aliases: ['工业时代2', '工业时代'], keywords: ['IndustrialCraft 2', 'IC2'] },
  { zh: '热力膨胀', aliases: ['热力膨胀', '热力系列'], keywords: ['Thermal Expansion'] },
  { zh: '热力基础', aliases: ['热力基础'], keywords: ['Thermal Foundation'] },
  { zh: '末影接口', aliases: ['末影接口'], keywords: ['EnderIO'] },
  { zh: '机械装置', aliases: ['机械装置'], keywords: ['Mekanism'] },
  { zh: '铁路模组', aliases: ['铁路模组', '铁路工艺'], keywords: ['Railcraft'] },
  { zh: '林业', aliases: ['林业'], keywords: ['Forestry'] },
  { zh: '等价交换2', aliases: ['等价交换2', '等价交换'], keywords: ['Equivalent Exchange 2', 'EE2'] },
  { zh: '投影E', aliases: ['投影e'], keywords: ['ProjectE'] },
  { zh: 'RF工具', aliases: ['rf工具'], keywords: ['RFTools'] },
  { zh: '神秘农业', aliases: ['神秘农业'], keywords: ['Mystical Agriculture'] },
  { zh: '高产蜜蜂', aliases: ['高产蜜蜂'], keywords: ['Productive Bees'] },
  { zh: '高级火箭', aliases: ['高级火箭'], keywords: ['Advanced Rocketry'] },
  // ── 魔法类 ──
  { zh: '神秘时代', aliases: ['神秘时代'], keywords: ['Thaumcraft'] },
  { zh: '新生魔法', aliases: ['新生魔法'], keywords: ['Ars Nouveau'] },
  { zh: '巫术', aliases: ['巫术'], keywords: ['Electroblob\'s Wizardry'] },
  // ── 冒险/生物/世界生成类 ──
  { zh: '亚历克斯生物集', aliases: ['亚历克斯的生物', '亚历克斯生物'], keywords: ['Alex\'s Mobs'] },
  { zh: '亚历克斯的洞穴', aliases: ['亚历克斯洞穴'], keywords: ['Alex\'s Caves'] },
  { zh: '天灾', aliases: ['天灾', '大灭绝'], keywords: ['L_Ender\'s Cataclysm', 'Cataclysm'] },
  { zh: '奇趣', aliases: ['奇趣'], keywords: ['Quark'] },
  { zh: '史诗战斗', aliases: ['史诗战斗'], keywords: ['Epic Fight Mod', 'Epic Fight'] },
  { zh: '更好的末地', aliases: ['更好的末地'], keywords: ['BetterEnd'] },
  { zh: '更好的下界', aliases: ['更好的下界'], keywords: ['BetterNether'] },
  { zh: '补充模组', aliases: ['补充模组', '补充细节'], keywords: ['Supplementaries'] },
  // ── 农场/食物类 ──
  { zh: '帕姆丰收', aliases: ['帕姆的丰收', '帕姆丰收工艺'], keywords: ['Pam\'s HarvestCraft'] },
  { zh: '厨房模组', aliases: ['厨房模组'], keywords: ['Cooking for Blockheads'] },
  { zh: '旅行者背包', aliases: ['旅行者背包'], keywords: ['Traveler\'s Backpack'] },
  { zh: '高级背包', aliases: ['高级背包', '精致背包'], keywords: ['Sophisticated Backpacks'] },
  // ── UI/HUD/信息类 ──
  { zh: '模组菜单', aliases: ['模组菜单'], keywords: ['Mod Menu', 'ModMenu'] },
  { zh: '玉', aliases: ['玉'], keywords: ['Jade'] },
  { zh: '苹果皮', aliases: ['苹果皮'], keywords: ['AppleSkin'] },
  { zh: '垃圾槽', aliases: ['垃圾槽'], keywords: ['Trash Slot'] },
  { zh: '饰品栏', aliases: ['饰品栏', '饰品api'], keywords: ['Curios API'] },
  { zh: '饰品', aliases: ['饰品'], keywords: ['Trinkets'] },
  { zh: '鼠标调整', aliases: ['鼠标调整'], keywords: ['Mouse Tweaks'] },
  { zh: '背包整理', aliases: ['背包整理', '物品栏调整'], keywords: ['Inventory Tweaks'] },
  { zh: '不够的物品', aliases: ['不够的物品'], keywords: ['Not Enough Items', 'NEI'] },
  { zh: '太多的物品', aliases: ['太多的物品'], keywords: ['Too Many Items', 'TMI'] },
  { zh: '差强人意的物品', aliases: ['差强人意的物品'], keywords: ['Roughly Enough Items', 'REI'] },
  { zh: '尸体模组', aliases: ['尸体模组'], keywords: ['Corpse'] },
  { zh: '高级外围设备', aliases: ['高级外围设备'], keywords: ['Advanced Peripherals'] },
  { zh: '开放电脑', aliases: ['开放电脑', '开源电脑'], keywords: ['OpenComputers'] },
  // ── 着色器/光影类 ──
  { zh: '互补光影', aliases: ['互补光影'], keywords: ['Complementary Shaders', 'Complementary Reimagined'] },
  { zh: 'BSL光影', aliases: ['bsl光影'], keywords: ['BSL Shaders'] },
  // ── 常见整合包 ──
  { zh: '天空工厂', aliases: ['天空工厂'], keywords: ['SkyFactory'] },
  { zh: '像素宝可梦', aliases: ['像素宝可梦'], keywords: ['Pixelmon'] },
  { zh: '宝可梦模组', aliases: ['宝可梦模组'], keywords: ['Cobblemon'] },
  { zh: '密室猎人', aliases: ['密室猎人', '寻宝猎人'], keywords: ['Vault Hunters'] },
  { zh: '一切模组', aliases: ['一切模组'], keywords: ['All the Mods'] },
  { zh: '更好的我的世界', aliases: ['更好的我的世界'], keywords: ['Better Minecraft'] },
  // ── 更多性能优化/实用类 ──
  { zh: '大地图', aliases: ['大地图', '世界地图'], keywords: ['Xaero\'s World Map'] },
  { zh: '启动加速', aliases: ['启动加速'], keywords: ['LazyDFU'] },
  { zh: '大型反应堆', aliases: ['大型反应堆'], keywords: ['Big Reactors'] },
  { zh: '极限反应堆', aliases: ['极限反应堆'], keywords: ['Extreme Reactors'] },
  { zh: '核能模组', aliases: ['核能模组', '核能工艺'], keywords: ['NuclearCraft'] },
  { zh: '通量网络', aliases: ['通量网络'], keywords: ['Flux Networks'] },
  { zh: '管道模组', aliases: ['管道模组'], keywords: ['Pipez'] },
  { zh: '根源魔法', aliases: ['根源魔法'], keywords: ['Roots'] },
  { zh: '神秘学模组', aliases: ['神秘学模组'], keywords: ['Occultism'] },
  { zh: '冰与火', aliases: ['冰与火'], keywords: ['Ice and Fire'] },
  { zh: '更好的地牢', aliases: ['更好的地牢'], keywords: ['Better Dungeons'] },
  { zh: '作物乌托邦', aliases: ['作物乌托邦'], keywords: ['Croptopia'] },
  { zh: '更好的成就', aliases: ['更好的成就'], keywords: ['Better Advancements'] },
  { zh: '批量挖矿', aliases: ['批量挖矿'], keywords: ['FTB Ultimine'] },
  { zh: '怀旧调整', aliases: ['怀旧调整'], keywords: ['Nostalgic Tweaks'] },
  { zh: '石块世界', aliases: ['石块世界'], keywords: ['Stoneblock'] },
  { zh: '万能工厂', aliases: ['万能工厂'], keywords: ['Omnifactory'] },
  { zh: '新视野', aliases: ['新视野', '格雷新视野'], keywords: ['GregTech: New Horizons', 'GTNH'] },
  // ── 季节/生物/温度/结构/QoL/科技补充类 ──
  { zh: '四季模组', aliases: ['四季模组'], keywords: ['Serene Seasons'] },
  { zh: '寄生模组', aliases: ['寄生模组'], keywords: ['Scape and Run: Parasites'] },
  { zh: '温度模组', aliases: ['温度模组'], keywords: ['Cold Sweat'] },
  { zh: '生活的香料', aliases: ['生活的香料'], keywords: ['Spice of Life'] },
  { zh: '地牢与酒馆', aliases: ['地牢与酒馆'], keywords: ['Dungeons and Taverns'] },
  { zh: '地牢探险', aliases: ['地牢探险'], keywords: ['Dungeon Crawl'] },
  { zh: '动画不足', aliases: ['动画不足'], keywords: ['Not Enough Animations'] },
  { zh: '物理模组', aliases: ['物理模组'], keywords: ['Physics Mod'] },
  { zh: '倒树模组', aliases: ['倒树模组', '伐木模组'], keywords: ['FallingTree'] },
  { zh: '工业拓荒', aliases: ['工业拓荒'], keywords: ['Industrial Foregoing'] },
  { zh: '龙息进化', aliases: ['龙息进化'], keywords: ['Draconic Evolution'] },
  { zh: '真实附加', aliases: ['真实附加'], keywords: ['Actually Additions'] },
]

const KEYWORD_CACHE = new Map<string, string>()
const CHINESE_NAME_CACHE = new Map<string, string | null>()

function normalize(s: string): string {
  return s.trim().toLowerCase()
}

/**
 * 把用户输入翻译成搜索关键词（中文 -> 英文方向）：
 * - 精确匹配到某个条目的 zh 或某个别名，直接用它的 keywords（多个关键词拼成一个查询串，近似"一起搜，取并集"）
 * - 没有精确匹配但用户输入是某个 zh/别名的子串（或 zh/别名包含用户输入），也按该条目翻译
 * - 完全没命中就原样返回用户输入，不强行翻译
 */
export function translateModKeyword(input: string): string {
  const raw = input.trim()
  if (!raw) return raw
  const cached = KEYWORD_CACHE.get(raw)
  if (cached !== undefined) return cached

  const q = normalize(raw)
  const nameMatches = (m: ModAlias) => normalize(m.zh) === q || m.aliases.some((a) => normalize(a) === q)
  const nameContains = (m: ModAlias) =>
    normalize(m.zh) === q ||
    q.includes(normalize(m.zh)) ||
    normalize(m.zh).includes(q) ||
    m.aliases.some((a) => q.includes(normalize(a)) || normalize(a).includes(q))

  let hit: ModAlias | undefined = MOD_ALIASES.find(nameMatches)
  if (!hit) {
    hit = MOD_ALIASES.find(nameContains)
  }
  const out = hit ? hit.keywords.join(' ') : raw
  KEYWORD_CACHE.set(raw, out)
  return out
}

/** 输入里是否包含中文字符(简单判断:命中 CJK 统一汉字基本区即可,不需要严谨区分中/日/韩) */
export function hasChinese(input: string): boolean {
  return /[\u4e00-\u9fff]/.test(input)
}

/** 把一个英文关键词转成能安全用在 RegExp 里的字符串(转义所有正则特殊字符) */
function escapeRegExp(s: string): string {
  return s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
}

/**
 * 结果列表里的反查(英文 -> 中文方向,和 translateModKeyword 正好反过来):
 * 拿搜索结果返回的英文标题(Modrinth/CurseForge 的 title/name)去查 MOD_ALIASES 的 keywords 字段,
 * 命中就返回对应的中文名,查不到返回 null(调用方按原来的逻辑只显示英文名,不受影响)。
 *
 * 纯本地字典查找(Map 缓存 + 数组扫描),不涉及任何网络请求,不会拖慢列表渲染。
 *
 * 匹配策略:
 * 1. 先找 keywords 里有没有和标题完全相等的(大小写/首尾空格不敏感)——最常见,比如标题就是
 *    "Create" 或 "Applied Energistics 2"。
 * 2. 没有精确匹配时,再按"整词边界"做子串匹配(标题包含某个 keyword,或 keyword 包含标题),
 *    用正则 \b 词边界而不是裸 includes,这样像整合包标题 "SkyFactory 4" "All the Mods 9" 这种带
 *    版本号后缀的也能命中"天空工厂""一切模组",同时避免"Create"误命中"Createrim"这种
 *    中间没有词边界的无关标题。多个候选都命中时,优先选匹配到的 keyword 更长(更具体)的那条,
 *    减少短泛用词(比如缩写)抢到不该匹配的结果。
 */
export function findChineseName(title: string): string | null {
  const raw = (title ?? '').trim()
  if (!raw) return null
  const cached = CHINESE_NAME_CACHE.get(raw)
  if (cached !== undefined) return cached

  const q = normalize(raw)
  let result: string | null = null

  // 1) 精确匹配
  for (const m of MOD_ALIASES) {
    if (m.keywords.some((k) => normalize(k) === q)) {
      result = m.zh
      break
    }
  }

  // 2) 整词边界子串匹配,优先取匹配到的 keyword 最长的一条
  if (!result) {
    let bestLen = 0
    for (const m of MOD_ALIASES) {
      for (const k of m.keywords) {
        const nk = normalize(k)
        if (nk.length < 2 || nk.length <= bestLen) continue
        const re = new RegExp(`\\b${escapeRegExp(nk)}\\b`, 'i')
        if (re.test(raw) || re.test(q)) {
          result = m.zh
          bestLen = nk.length
        }
      }
    }
  }

  CHINESE_NAME_CACHE.set(raw, result)
  return result
}
