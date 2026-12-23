import { describe, expect, it } from 'vitest'
import { ApiError } from '@/api/client'
import { apiErrorText, fieldErrorMap, isPreconditionFailed } from './errors'

describe('API error helpers', () => {
  it('maps stale etag failures to a refresh instruction', () => {
    const error = new ApiError(412, 'precondition_failed', 'if-match mismatch')

    expect(isPreconditionFailed(error)).toBe(true)
    expect(apiErrorText(error)).toBe('内容已被其他人修改，请刷新后重试')
  })

  it('maps forbidden errors without leaking backend details', () => {
    const error = new ApiError(403, 'forbidden', 'missing required role')

    expect(apiErrorText(error)).toBe('权限不足：当前角色不能执行该操作')
  })

  it('keeps validation messages and exposes field errors by path', () => {
    const error = new ApiError(400, 'validation_failed', 'request validation failed', [
      { path: 'model_code', message: 'invalid slug' },
      { path: 'aliases', message: 'duplicate alias' },
    ])

    expect(apiErrorText(error)).toBe('request validation failed')
    expect(fieldErrorMap(error)).toEqual({
      model_code: 'invalid slug',
      aliases: 'duplicate alias',
    })
  })

  it('explains network failures when the platform is offline', () => {
    const error = new ApiError(0, 'network_error', '网络错误：Failed to fetch')

    expect(apiErrorText(error)).toContain('无法连接平台服务')
  })
})
