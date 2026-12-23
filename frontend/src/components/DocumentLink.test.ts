import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import DocumentLink from './DocumentLink.vue'

describe('DocumentLink', () => {
  it('renders a safe https link without a warning', () => {
    const wrapper = mount(DocumentLink, { props: { uri: 'https://example.com/a.pdf' } })
    expect(wrapper.find('a').attributes('href')).toBe('https://example.com/a.pdf')
    expect(wrapper.text()).not.toContain('非 HTTPS')
  })

  it('warns about insecure http links', () => {
    const wrapper = mount(DocumentLink, { props: { uri: 'http://example.com/a.pdf' } })
    expect(wrapper.text()).toContain('非 HTTPS')
  })

  it('refuses to render unsafe schemes as a link', () => {
    const wrapper = mount(DocumentLink, { props: { uri: 'javascript:alert(1)' } })
    expect(wrapper.find('a').exists()).toBe(false)
    expect(wrapper.text()).toContain('无效链接')
  })
})
