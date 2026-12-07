// 轻量拼音搜索：把启动器里实际会用到的高频中文字符（版本类型、实例管理、设置项、更多页等）
// 做成一个精简的单字 -> 拼音映射表，搜索时同时匹配“原文包含” / “全拼包含” / “首字母包含”（大小写不敏感）。
//
// 故意不收录完整汉字集（避免引入体积很大的第三方拼音库，如完整 pinyin.js 词库可能上百 KB）：
// 没有收录的字符会被 toPinyin() 直接跳过（不参与拼音匹配），只还会参与原文匹配；
// 多音字只取最常用的一个读音，不追求 100% 准确，够搜索用就行。
//
// 以后要扩充，直接往 PINYIN_MAP 里加 "字": "拼音" 即可，不用改匹配逻辑。

/** 单字 -> 全拼（小写，无声调） */
export const PINYIN_MAP: Record<string, string> = {
  // 版本 / 类型
  正: 'zheng', 式: 'shi', 版: 'ban', 本: 'ben', 快: 'kuai', 照: 'zhao',
  远: 'yuan', 古: 'gu', 愚: 'yu', 人: 'ren', 节: 'jie', 测: 'ce', 试: 'shi',
  类: 'lei', 型: 'xing', 新: 'xin', 最: 'zui',
  // 排序 / 筛选
  相: 'xiang', 关: 'guan', 度: 'du', 下: 'xia', 载: 'zai', 量: 'liang',
  注: 'zhu', 气: 'qi', 近: 'jin', 更: 'geng', 发: 'fa', 布: 'bu',
  搜: 'sou', 索: 'suo', 筛: 'shai', 选: 'xuan', 排: 'pai', 序: 'xu',
  分: 'fen', 全: 'quan', 部: 'bu', 推: 'tui', 荐: 'jian', 滤: 'lv',
  // 资源种类
  模: 'mo', 组: 'zu', 整: 'zheng', 合: 'he', 包: 'bao', 资: 'zi', 源: 'yuan',
  光: 'guang', 影: 'ying', 数: 'shu', 据: 'ju', 地: 'di', 图: 'tu', 存: 'cun', 档: 'dang',
  配: 'pei', 置: 'zhi', 加: 'jia', 器: 'qi', 社: 'she', 区: 'qu',
  // 实例 / 任务 / 账户
  实: 'shi', 例: 'li', 设: 'she', 任: 'ren', 务: 'wu', 账: 'zhang', 户: 'hu',
  清: 'qing', 理: 'li', 启: 'qi', 动: 'dong', 游: 'you', 戏: 'xi',
  安: 'an', 装: 'zhuang', 卸: 'xie', 删: 'shan', 除: 'chu', 修: 'xiu', 复: 'fu',
  重: 'chong', 命: 'ming', 名: 'ming', 目: 'mu', 录: 'lu', 文: 'wen', 件: 'jian', 夹: 'jia',
  离: 'li', 线: 'xian', 登: 'deng', 微: 'wei', 软: 'ruan', 皮: 'pi', 肤: 'fu',
  头: 'tou', 像: 'xiang', 已: 'yi', 失: 'shi', 败: 'bai', 功: 'gong', 成: 'cheng',
  首: 'shou', 次: 'ci', 标: 'biao', 记: 'ji', 跳: 'tiao', 过: 'guo', 直: 'zhi', 链: 'lian',
  运: 'yun', 行: 'xing', 中: 'zhong', 结: 'jie', 束: 'shu', 取: 'qu', 消: 'xiao',
  // 更多页 / 设置页
  多: 'duo', 语: 'yu', 言: 'yan', 主: 'zhu', 题: 'ti', 外: 'wai', 观: 'guan',
  内: 'nei', 网: 'wang', 络: 'luo', 联: 'lian', 机: 'ji', 反: 'fan', 馈: 'kui',
  帮: 'bang', 助: 'zhu', 自: 'zi', 定: 'ding', 义: 'yi', 玻: 'bo', 璃: 'li',
  折: 'zhe', 射: 'she', 窗: 'chuang', 口: 'kou', 画: 'hua', 背: 'bei', 景: 'jing',
  镜: 'jing', 并: 'bing', 官: 'guan', 方: 'fang', 于: 'yu',
  检: 'jian', 查: 'cha', 立: 'li', 即: 'ji', 看: 'kan', 说: 'shuo', 明: 'ming', 号: 'hao',
  // 常用动词 / 提示
  没: 'mei', 有: 'you', 匹: 'pi', 项: 'xiang', 退: 'tui', 回: 'hui', 点: 'dian', 击: 'ji',
  // 其它常用字（人气 / 收藏等）
  收: 'shou', 藏: 'cang', 导: 'dao', 入: 'ru', 出: 'chu',
}

/** 单字 -> 全拼（char 粒度，内部用，非导出）：按字符一个个查表，查不到的字符整体跳过 */
function pinyinOf(text: string): { full: string; initials: string } {
  let full = ''
  let initials = ''
  for (const ch of text) {
    const py = PINYIN_MAP[ch]
    if (!py) continue
    full += py
    initials += py[0]
  }
  return { full, initials }
}

const cache = new Map<string, { full: string; initials: string }>()
function cachedPinyin(text: string) {
  let hit = cache.get(text)
  if (!hit) {
    hit = pinyinOf(text)
    cache.set(text, hit)
  }
  return hit
}

/**
 * 中文/拼音搜索匹配：query 为空总是匹配；否则依次尝试原文包含、全拼包含、首字母包含（都不区分大小写）。
 * text 为 null/undefined 时视为空字符串，不会抛错。
 */
export function pinyinMatch(text: string | null | undefined, query: string): boolean {
  const q = query.trim().toLowerCase()
  if (!q) return true
  const t = (text ?? '').toLowerCase()
  if (t.includes(q)) return true
  const { full, initials } = cachedPinyin(text ?? '')
  return full.includes(q) || initials.includes(q)
}

/** 多字段版本：任意一个字段命中就算匹配，方便列表项同时按名称、子标题等搜索 */
export function pinyinMatchAny(fields: (string | null | undefined)[], query: string): boolean {
  const q = query.trim()
  if (!q) return true
  return fields.some((f) => pinyinMatch(f, q))
}
