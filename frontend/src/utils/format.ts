import type { Role } from '@/api/types'

export function formatTime(ts: number | null | undefined): string {
  if (!ts) return '—'
  const date = new Date(ts * 1000)
  if (Number.isNaN(date.getTime())) return '—'
  const pad = (value: number) => String(value).padStart(2, '0')
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`
}

export function shortHash(hash: string | null | undefined): string {
  if (!hash) return '—'
  if (hash.length <= 26) return hash
  return `${hash.slice(0, 18)}…${hash.slice(-8)}`
}

export function roleAllows(role: Role | undefined, required: Role): boolean {
  const rank: Record<Role, number> = { viewer: 0, editor: 1, admin: 2 }
  return rank[role ?? 'viewer'] >= rank[required]
}

export function splitList(value: string): string[] {
  return value
    .split(',')
    .map((item) => item.trim())
    .filter(Boolean)
}

export function prettyJson(value: unknown): string {
  return JSON.stringify(value, null, 2)
}

export function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message
  return String(error)
}

export function statusLabel(status: string | null | undefined): string {
  const labels: Record<string, string> = {
    draft: '草稿',
    published: '已发布',
    retired: '已退役',
    active: '启用',
    deprecated: '弃用',
    disabled: '已禁用',
  }
  return labels[status ?? ''] ?? status ?? '—'
}

export function documentTypeLabel(type: string | null | undefined): string {
  const labels: Record<string, string> = {
    datasheet: '数据手册',
    manual: '用户手册',
    wiring: '接线图',
    protocol: '协议文档',
    certificate: '认证证书',
    other: '其他',
  }
  return labels[type ?? ''] ?? type ?? '—'
}

export function ownerTypeLabel(type: string | null | undefined): string {
  const labels: Record<string, string> = {
    vendor: '厂商',
    model: '型号',
    version: '版本',
  }
  return labels[type ?? ''] ?? type ?? '—'
}

export function roleLabel(role: string | null | undefined): string {
  const labels: Record<string, string> = {
    viewer: '只读',
    editor: '编辑',
    admin: '管理员',
  }
  return labels[role ?? ''] ?? role ?? '—'
}
