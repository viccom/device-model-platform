import { ref } from 'vue'
import { apiErrorText, fieldErrorMap } from '@/utils/errors'

export function useFormSubmit() {
  const submitting = ref(false)
  const error = ref<string | null>(null)
  const errors = ref<Record<string, string>>({})

  function reset(): void {
    error.value = null
    errors.value = {}
  }

  async function run(action: () => Promise<void>): Promise<void> {
    if (submitting.value) return
    submitting.value = true
    error.value = null
    errors.value = {}
    try {
      await action()
    } catch (err) {
      errors.value = fieldErrorMap(err)
      error.value = apiErrorText(err)
    } finally {
      submitting.value = false
    }
  }

  return { submitting, error, errors, reset, run }
}

