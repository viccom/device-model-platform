import { describe, expect, it } from 'vitest'
import { hubScriptSearchUrl } from './hub'

describe('hubScriptSearchUrl', () => {
  it('生成 Hub 店面的适用性检索深链', () => {
    expect(hubScriptSearchUrl('https://hub.example', 'acme-dtz341')).toBe(
      'https://hub.example/?applicability_type=model&applicability_id=acme-dtz341',
    )
  })

  it('保留基址子路径且规范化末尾斜杠', () => {
    expect(hubScriptSearchUrl('https://example.com/hub/', 'm-1')).toBe(
      'https://example.com/hub/?applicability_type=model&applicability_id=m-1',
    )
    expect(hubScriptSearchUrl('https://example.com/hub', 'm-1')).toBe(
      'https://example.com/hub/?applicability_type=model&applicability_id=m-1',
    )
  })

  it('编码特殊字符，不拼接出可注入的 URL', () => {
    const url = hubScriptSearchUrl('https://hub.example', 'a b&c?d')
    expect(url).toContain('applicability_id=a+b%26c%3Fd')
    expect(new URL(url as string).searchParams.get('applicability_type')).toBe('model')
  })

  it('丢弃基址自带的 query / hash，避免污染深链', () => {
    const url = hubScriptSearchUrl('https://hub.example/?admin=1#x', 'm')
    expect(url).toBe('https://hub.example/?applicability_type=model&applicability_id=m')
  })

  it('基址缺失或非 http(s) 时返回 null（调用方隐藏入口）', () => {
    expect(hubScriptSearchUrl(null, 'm')).toBeNull()
    expect(hubScriptSearchUrl(undefined, 'm')).toBeNull()
    expect(hubScriptSearchUrl('javascript:alert(1)', 'm')).toBeNull()
    expect(hubScriptSearchUrl('not a url', 'm')).toBeNull()
  })

  it('型号编码为空时返回 null', () => {
    expect(hubScriptSearchUrl('https://hub.example', '   ')).toBeNull()
  })
})
