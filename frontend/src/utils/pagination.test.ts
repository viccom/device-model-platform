import { describe, expect, it, vi } from 'vitest'
import { fetchPageWithBackoff } from './pagination'

describe('fetchPageWithBackoff', () => {
  it('returns the requested page when it has items', async () => {
    const fetchPage = vi.fn().mockResolvedValue({ items: [{ id: 1 }], limit: 50, offset: 50 })
    const page = await fetchPageWithBackoff(fetchPage, 50, 50)
    expect(page.items).toEqual([{ id: 1 }])
    expect(fetchPage).toHaveBeenCalledTimes(1)
  })

  it('falls back to the previous page when the requested page is empty', async () => {
    const fetchPage = vi
      .fn()
      .mockResolvedValueOnce({ items: [], limit: 50, offset: 50 })
      .mockResolvedValueOnce({ items: [{ id: 2 }], limit: 50, offset: 0 })
    const page = await fetchPageWithBackoff(fetchPage, 50, 50)
    expect(page.items).toEqual([{ id: 2 }])
    expect(page.offset).toBe(0)
    expect(fetchPage).toHaveBeenLastCalledWith(0)
  })

  it('does not recurse when the first page is empty', async () => {
    const fetchPage = vi.fn().mockResolvedValue({ items: [], limit: 50, offset: 0 })
    const page = await fetchPageWithBackoff(fetchPage, 0, 50)
    expect(page.items).toEqual([])
    expect(fetchPage).toHaveBeenCalledTimes(1)
  })
})
