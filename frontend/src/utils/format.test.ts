import { describe, expect, it } from 'vitest'
import {
  documentTypeLabel,
  formatTime,
  ownerTypeLabel,
  roleAllows,
  roleLabel,
  shortHash,
  splitList,
  statusLabel,
} from './format'

describe('format helpers', () => {
  it('formats unix seconds and tolerates empty values', () => {
    expect(formatTime(null)).toBe('—')
    expect(formatTime(0)).toBe('—')
    expect(formatTime(1_700_000_000)).toMatch(/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}$/)
  })

  it('shortens long hashes while keeping a recognizable prefix and suffix', () => {
    const hash = `sha256:${'a'.repeat(56)}12345678`
    expect(shortHash(hash)).toBe('sha256:aaaaaaaaaaa…12345678')
    expect(shortHash('sha256:short')).toBe('sha256:short')
    expect(shortHash(null)).toBe('—')
  })

  it('orders roles viewer < editor < admin', () => {
    expect(roleAllows('admin', 'editor')).toBe(true)
    expect(roleAllows('editor', 'editor')).toBe(true)
    expect(roleAllows('editor', 'admin')).toBe(false)
    expect(roleAllows(undefined, 'viewer')).toBe(true)
  })

  it('splits comma separated lists and drops blanks', () => {
    expect(splitList(' DTZ341, DTZ-341 ,, ')).toEqual(['DTZ341', 'DTZ-341'])
  })

  it('labels statuses, document types, owner types and roles for display', () => {
    expect(statusLabel('published')).toBe('已发布')
    expect(documentTypeLabel('wiring')).toBe('接线图')
    expect(ownerTypeLabel('version')).toBe('版本')
    expect(roleLabel('viewer')).toBe('只读')
    expect(roleLabel('admin')).toBe('管理员')
  })
})
