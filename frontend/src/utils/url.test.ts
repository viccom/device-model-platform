import { describe, expect, it } from 'vitest'
import { safeExternalUrl, safeRedirect } from './url'

describe('url safety helpers', () => {
  it('allows only http(s) external urls', () => {
    expect(safeExternalUrl('https://example.com/a.pdf')).toBe('https://example.com/a.pdf')
    expect(safeExternalUrl('http://example.com/a.pdf')).toBe('http://example.com/a.pdf')
    expect(safeExternalUrl('javascript:alert(1)')).toBeNull()
    expect(safeExternalUrl('file:///tmp/a')).toBeNull()
    expect(safeExternalUrl('not a url')).toBeNull()
    expect(safeExternalUrl(null)).toBeNull()
  })

  it('accepts only same-origin absolute paths for redirects', () => {
    expect(safeRedirect('/models/acme-dtz341')).toBe('/models/acme-dtz341')
    expect(safeRedirect('//evil.example/path')).toBeNull()
    expect(safeRedirect('https://evil.example')).toBeNull()
    expect(safeRedirect(undefined)).toBeNull()
  })
})
