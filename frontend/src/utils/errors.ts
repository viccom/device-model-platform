import { ApiError } from '@/api/client'

const KNOWN_STATE_MESSAGES: Record<string, string> = {
  'only draft versions can be edited': '只有草稿版本可以编辑',
  'only draft versions can be deleted': '只有草稿版本可以删除',
  'only published projections can be compiled': '只有已发布投影可以编译',
  'requested version is not published': '请求的版本未发布',
  'only draft projections can be edited': '只有草稿投影可以编辑',
  'only draft projections can be deleted': '只有草稿投影可以删除',
  'only draft business profiles can be edited': '只有草稿业务子集可以编辑',
  'only draft business profiles can be deleted': '只有草稿业务子集可以删除',
}

function humanize(message: string): string {
  const trimmed = message.trim()
  return KNOWN_STATE_MESSAGES[trimmed] ?? trimmed
}

export function isPreconditionFailed(error: unknown): boolean {
  return error instanceof ApiError && (error.status === 412 || error.code === 'precondition_failed')
}

export function fieldErrorMap(error: unknown): Record<string, string> {
  if (!(error instanceof ApiError)) return {}
  const result: Record<string, string> = {}
  for (const detail of error.details) {
    if (detail.path) result[detail.path] = detail.message
  }
  return result
}

export function apiErrorText(error: unknown): string {
  if (error instanceof ApiError) {
    if (isPreconditionFailed(error)) return '内容已被其他人修改，请刷新后重试'
    if (error.status === 401 || error.code === 'unauthorized') return '登录已失效，请重新登录'
    if (error.status === 403 || error.code === 'forbidden') return '权限不足：当前角色不能执行该操作'
    if (error.status === 404 || error.code === 'not_found') return '资源不存在或已被删除'
    if (error.code === 'network_error') return `无法连接平台服务：${error.message}`
    if (error.code === 'immutable') return `当前状态不可修改：${humanize(error.message)}`
    if (error.code === 'conflict') return `冲突：${humanize(error.message)}`
    return humanize(error.message) || `请求失败（HTTP ${error.status}）`
  }
  if (error instanceof Error) return error.message
  return String(error)
}
