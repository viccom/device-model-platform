import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import StatusBadge from './StatusBadge.vue'

describe('StatusBadge', () => {
  it('renders semantic label and class without relying on color alone', () => {
    const wrapper = mount(StatusBadge, { props: { status: 'published' } })
    expect(wrapper.text()).toBe('已发布')
    expect(wrapper.classes()).toContain('badge-published')
  })

  it('falls back to neutral styling for unknown statuses', () => {
    const wrapper = mount(StatusBadge, { props: { status: 'mystery' } })
    expect(wrapper.text()).toBe('mystery')
    expect(wrapper.classes()).toContain('badge-retired')
  })
})
