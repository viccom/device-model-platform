import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import IdentifierRows from './IdentifierRows.vue'

describe('IdentifierRows', () => {
  it('preserves spaces while typing a note', async () => {
    const wrapper = mount(IdentifierRows, {
      props: {
        modelValue: [{ scheme: 'vendor_model', issuer: 'acme', value: 'DTZ341', note: null }],
      },
    })

    const note = wrapper.find('input[aria-label="第 1 个候选键备注"]')
    await note.setValue('hello world')

    const emitted = wrapper.emitted('update:modelValue')
    expect(emitted).toBeTruthy()
    const rows = emitted!.at(-1)?.[0] as Array<{ note: string | null }>
    expect(rows[0]?.note).toBe('hello world')
  })
})
