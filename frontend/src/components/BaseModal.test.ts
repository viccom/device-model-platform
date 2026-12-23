import { mount } from '@vue/test-utils'
import { nextTick } from 'vue'
import { describe, expect, it } from 'vitest'
import BaseModal from './BaseModal.vue'

describe('BaseModal', () => {
  it('traps focus, locks body scrolling and restores the trigger focus', async () => {
    const trigger = document.createElement('button')
    document.body.appendChild(trigger)
    trigger.focus()

    const wrapper = mount(BaseModal, {
      attachTo: document.body,
      props: { open: true, title: '测试弹窗', dismissible: false },
      slots: { default: '<input id="first" /><button id="last">最后</button>' },
    })
    await nextTick()

    expect(document.activeElement?.id).toBe('first')
    expect(document.body.style.overflow).toBe('hidden')

    const last = document.getElementById('last')!
    last.focus()
    last.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true }))
    await nextTick()
    expect(document.activeElement?.id).toBe('first')

    await wrapper.setProps({ open: false })
    await nextTick()
    expect(document.body.style.overflow).toBe('')
    expect(document.activeElement).toBe(trigger)
    wrapper.unmount()
  })
})
