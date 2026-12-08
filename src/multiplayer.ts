// 联机（EasyTier）相关的文案与工具函数
import type { MpMember, MultiplayerView } from './api'

/** 房间进行中（用于首页 / 导航栏的状态提示） */
export function roomSummary(v: MultiplayerView | null | undefined): { text: string; live: boolean } | null {
  if (!v) return null
  if (v.phase === 'starting') return { text: '正在进入联机房间', live: false }
  const room = v.room
  if (!room || v.phase !== 'running') return null
  const count = Math.max(1, room.members.length)
  return { text: `${room.role === 'host' ? '房主' : '房客'} · ${room.name} · ${count} 人`, live: true }
}

/** 从一段文字里找出邀请码（PL- 开头），找不到返回 null */
export function extractInviteCode(text: string): string | null {
  const m = /PL-[A-Za-z0-9_-]+/.exec(text)
  return m && m[0].length > 10 ? m[0] : null
}

/** 服务器地址的基本格式检查（EasyTier 支持的协议） */
export function validServerUrl(url: string): boolean {
  return /^(tcp|udp|ws|wss|quic|wg):\/\/\S+$/.test(url.trim())
}

export const CONN_LABEL: Record<string, string> = {
  local: '本机',
  p2p: '直连 P2P',
  relay: '中继',
}

export function memberLatency(m: MpMember): string {
  if (m.conn === 'local') return '—'
  return m.latencyMs === null ? '—' : `${Math.round(m.latencyMs)} ms`
}

export const EASYTIER_URL = 'https://github.com/EasyTier/EasyTier'
export const EASYTIER_LICENSE_URL = 'https://github.com/EasyTier/EasyTier/blob/main/LICENSE'
