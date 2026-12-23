import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import AppTabs from './AppTabs.vue'

describe('AppTabs', () => {
  it('uses roving tabindex and ARIA controls', () => {
    const wrapper = mount(AppTabs, {
      attachTo: document.body,
      props: {
        modelValue: 'a',
        tabs: [
          { id: 'a', label: 'A' },
          { id: 'b', label: 'B' },
        ],
      },
    })
    const tabs = wrapper.findAll('[role="tab"]')
    expect(tabs[0].attributes('tabindex')).toBe('0')
    expect(tabs[1].attributes('tabindex')).toBe('-1')
    expect(tabs[0].attributes('aria-controls')).toBe('panel-a')
    expect(tabs[0].attributes('id')).toBe('tab-a')
  })

  it('moves selection with arrow keys', async () => {
    const wrapper = mount(AppTabs, {
      attachTo: document.body,
      props: {
        modelValue: 'a',
        tabs: [
          { id: 'a', label: 'A' },
          { id: 'b', label: 'B' },
        ],
      },
    })
    await wrapper.find('[role="tablist"]').trigger('keydown', { key: 'ArrowRight' })
    await wrapper.vm.$nextTick()
    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual(['b'])
    expect(document.activeElement?.textContent?.trim()).toBe('B')
  })
})
