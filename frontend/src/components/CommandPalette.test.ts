import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import { describe, expect, it, vi } from 'vitest'

vi.mock('@/api', () => ({
  api: {
    models: {
      list: vi.fn().mockResolvedValue({ data: { items: [] }, etag: null }),
    },
  },
}))

import { useUiStore } from '@/stores/ui'
import CommandPalette from './CommandPalette.vue'

async function mountPalette() {
  const pinia = createPinia()
  setActivePinia(pinia)
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/', component: { template: '<div />' } },
      { path: '/locate', component: { template: '<div />' } },
    ],
  })
  await router.push('/')
  await router.isReady()
  const ui = useUiStore(pinia)
  ui.paletteOpen = true
  const wrapper = mount(CommandPalette, { attachTo: document.body, global: { plugins: [pinia, router] } })
  await flushPromises()
  return { wrapper, ui, router }
}

describe('CommandPalette', () => {
  it('focuses the input, exposes listbox semantics and navigates with the keyboard', async () => {
    const { wrapper, ui, router } = await mountPalette()
    const input = wrapper.find('input')

    expect(document.activeElement).toBe(input.element)
    expect(wrapper.find('[role="listbox"]').exists()).toBe(true)

    await input.trigger('keydown', { key: 'ArrowDown' })
    expect(input.attributes('aria-activedescendant')).toBe('palette-option-1')

    await input.trigger('keydown', { key: 'Enter' })
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/locate')
    expect(ui.paletteOpen).toBe(false)
    wrapper.unmount()
  })
})
