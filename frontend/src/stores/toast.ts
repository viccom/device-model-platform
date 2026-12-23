import { ref } from 'vue'
import { defineStore } from 'pinia'

export type ToastKind = 'info' | 'success' | 'error'

export interface ToastItem {
  id: number
  message: string
  kind: ToastKind
}

let nextId = 1

export const useToastStore = defineStore('toast', () => {
  const items = ref<ToastItem[]>([])

  function remove(id: number) {
    items.value = items.value.filter((item) => item.id !== id)
  }

  function push(message: string, kind: ToastKind = 'info') {
    const id = nextId++
    items.value.push({ id, message, kind })
    window.setTimeout(() => remove(id), 3200)
  }

  return {
    items,
    push,
    remove,
    success: (message: string) => push(message, 'success'),
    error: (message: string) => push(message, 'error'),
    info: (message: string) => push(message, 'info'),
  }
})
