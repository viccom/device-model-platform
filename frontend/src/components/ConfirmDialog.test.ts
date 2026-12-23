import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { nextTick } from 'vue'
import { describe, expect, it } from 'vitest'
import { useUiStore } from '@/stores/ui'
import ConfirmDialog from './ConfirmDialog.vue'

describe('ConfirmDialog', () => {
  it('focuses cancel for destructive confirms and traps Tab inside the dialog', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const ui = useUiStore(pinia)
    const wrapper = mount(ConfirmDialog, { attachTo: document.body, global: { plugins: [pinia] } })

    const result = ui.confirm({ title: '删除草稿', message: '确定删除？', danger: true })
    await flushPromises()

    expect(document.activeElement?.textContent?.trim()).toBe('取消')
    const buttons = wrapper.findAll('.modal-footer button')
    ;(buttons[1].element as HTMLButtonElement).focus()
    buttons[1].element.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true }))
    await nextTick()
    expect(document.activeElement?.textContent?.trim()).toBe('取消')

    ;(wrapper.find('.modal-footer button').element as HTMLButtonElement).click()
    await expect(result).resolves.toBe(false)
    wrapper.unmount()
  })
})
