import { describe, expect, it } from 'vitest'
import { ApiError } from '@/api/client'
import { useFormSubmit } from './useFormSubmit'

describe('useFormSubmit', () => {
  it('maps field errors and messages from a rejected action', async () => {
    const form = useFormSubmit()

    await form.run(async () => {
      throw new ApiError(400, 'validation_failed', 'invalid', [
        { path: 'name', message: 'required' },
      ])
    })

    expect(form.submitting.value).toBe(false)
    expect(form.error.value).toBe('invalid')
    expect(form.errors.value).toEqual({ name: 'required' })
  })

  it('clears previous errors on success', async () => {
    const form = useFormSubmit()
    form.error.value = 'old'
    form.errors.value = { name: 'old' }
    let calls = 0

    await form.run(async () => {
      calls += 1
    })

    expect(calls).toBe(1)
    expect(form.error.value).toBeNull()
    expect(form.errors.value).toEqual({})
    expect(form.submitting.value).toBe(false)
  })

  it('ignores a second submit while the first is pending', async () => {
    const form = useFormSubmit()
    let release!: () => void
    let calls = 0

    const first = form.run(async () => {
      calls += 1
      await new Promise<void>((resolve) => {
        release = resolve
      })
    })
    await form.run(async () => {
      calls += 1
    })

    expect(calls).toBe(1)
    release()
    await first
    expect(form.submitting.value).toBe(false)
  })
})
