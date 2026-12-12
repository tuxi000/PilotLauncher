// 账户面板里 3D 皮肤预览的“动作”菜单：动作 id 与分组（不引用 skinview3d，避免把 three.js 打进账户面板的主包）。
// 每个动作的关节动画在 SkinViewer3D.vue 里实现。

export type SkinActionId =
  | 'walk'
  | 'run'
  | 'sneak'
  | 'punch'
  | 'fly'
  | 'wave'
  | 'nod'
  | 'shake'
  | 'bow'
  | 'sit'
  | 'dance'
  | 'spin'
  | 'backflip'
  | 'rave'
  | 'yangge'

export interface SkinActionGroup {
  label: string
  actions: { id: SkinActionId; label: string }[]
}

export const SKIN_ACTION_GROUPS: SkinActionGroup[] = [
  {
    label: '游戏原有动作',
    actions: [
      { id: 'walk', label: '走两步' },
      { id: 'run', label: '跑步' },
      { id: 'sneak', label: '潜行' },
      { id: 'punch', label: '挥拳' },
      { id: 'fly', label: '飞行' },
    ],
  },
  {
    label: '日常小动作',
    actions: [
      { id: 'wave', label: '挥手' },
      { id: 'nod', label: '点头' },
      { id: 'shake', label: '摇头' },
      { id: 'bow', label: '鞠躬' },
      { id: 'sit', label: '坐下' },
    ],
  },
  {
    label: '整活动作',
    actions: [
      { id: 'dance', label: '跳舞' },
      { id: 'spin', label: '转圈' },
      { id: 'backflip', label: '后空翻' },
      { id: 'rave', label: '原地蹦迪' },
      { id: 'yangge', label: '扭秧歌' },
    ],
  },
]
