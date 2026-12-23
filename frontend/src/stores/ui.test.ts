import { createPinia, setActivePinia } from 'pinia'
import { describe, expect, it } from 'vitest'
import { useUiStore } from './ui'

describe('ui store', () => {
  it('cancels a pending confirm when a new one opens', async () => {
    setActivePinia(createPinia())
    const ui = useUiStore()

    const first = ui.confirm({ title: '第一个', message: 'a' })
    const second = ui.confirm({ title: '第二个', message: 'b' })

    await expect(first).resolves.toBe(false)
    expect(ui.confirmState.title).toBe('第二个')
    ui.resolveConfirm(true)
    await expect(second).resolves.toBe(true)
  })
})
