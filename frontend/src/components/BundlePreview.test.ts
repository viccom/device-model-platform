import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { describe, expect, it, vi } from 'vitest'

const { rawBundle } = vi.hoisted(() => ({
  rawBundle: '{\n  "schema": 1,\n  "projection": "rs-iot-edge@3",\n  "models": []\n}\n',
}))

vi.mock('@/api', () => ({
  api: {
    bundleText: vi.fn().mockResolvedValue({ text: rawBundle, etag: null }),
  },
}))

vi.mock('@/utils/download', () => ({
  downloadTextFile: vi.fn(),
}))

vi.mock('@/utils/clipboard', () => ({
  copyText: vi.fn().mockResolvedValue(true),
}))

import { downloadTextFile } from '@/utils/download'
import { copyText } from '@/utils/clipboard'
import { api } from '@/api'
import BundlePreview from './BundlePreview.vue'

describe('BundlePreview', () => {
  it('copies and downloads the byte-exact server response', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const wrapper = mount(BundlePreview, {
      props: { projection: 'rs-iot-edge@3' },
      global: { plugins: [pinia] },
    })
    await flushPromises()

    expect(wrapper.find('pre.json-viewer').text()).toContain('"schema": 1')

    const buttons = wrapper.findAll('.card-actions button')
    await buttons.find((button) => button.text().includes('复制'))!.trigger('click')
    await buttons.find((button) => button.text().includes('下载'))!.trigger('click')
    await flushPromises()

    expect(copyText).toHaveBeenCalledWith(rawBundle)
    expect(downloadTextFile).toHaveBeenCalledWith(
      rawBundle,
      'bundle-rs-iot-edge-3.json',
    )
  })

  it('ignores an in-flight response after the projection is cleared', async () => {
    let resolveRequest!: (value: { text: string; etag: string | null }) => void
    vi.mocked(api.bundleText).mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          resolveRequest = resolve
        }),
    )
    const pinia = createPinia()
    setActivePinia(pinia)
    const wrapper = mount(BundlePreview, {
      props: { projection: 'rs-iot-edge@3' },
      global: { plugins: [pinia] },
    })

    await wrapper.setProps({ projection: '' })
    resolveRequest({ text: rawBundle, etag: null })
    await flushPromises()

    expect(wrapper.find('pre.json-viewer').exists()).toBe(false)
  })
})
