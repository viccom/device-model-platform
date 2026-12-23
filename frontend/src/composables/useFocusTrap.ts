import { nextTick, onMounted, onUnmounted, watch, type Ref } from 'vue'

interface FocusTrapOptions {
  onEscape?: () => void
  initialFocus?: () => HTMLElement | null | undefined
}

let scrollLocks = 0

function focusableElements(root: HTMLElement | null): HTMLElement[] {
  if (!root) return []
  return Array.from(
    root.querySelectorAll<HTMLElement>(
      'a[href], button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])',
    ),
  ).filter(
    (element) =>
      !element.closest('[hidden]') &&
      element.getAttribute('aria-hidden') !== 'true' &&
      element.style.display !== 'none',
  )
}

export function useFocusTrap(
  open: Readonly<Ref<boolean>>,
  root: Readonly<Ref<HTMLElement | null>>,
  options: FocusTrapOptions = {},
) {
  let previous: HTMLElement | null = null
  let locked = false

  async function focusFirst() {
    await nextTick()
    const items = focusableElements(root.value)
    const preferred = options.initialFocus?.()
    ;(preferred ?? items[0])?.focus()
  }

  function lock() {
    previous = document.activeElement instanceof HTMLElement ? document.activeElement : null
    locked = true
    scrollLocks += 1
    document.body.style.overflow = 'hidden'
  }

  function unlock() {
    if (!locked) return
    locked = false
    if (scrollLocks > 0) scrollLocks -= 1
    if (scrollLocks === 0) document.body.style.overflow = ''
    previous?.focus()
    previous = null
  }

  function onKeydown(event: KeyboardEvent) {
    if (!open.value) return
    if (event.key === 'Escape' && options.onEscape) {
      event.preventDefault()
      options.onEscape()
      return
    }
    if (event.key !== 'Tab') return
    const items = focusableElements(root.value)
    if (!items.length) return
    const first = items[0]
    const last = items[items.length - 1]
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault()
      last.focus()
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault()
      first.focus()
    }
  }

  watch(
    open,
    (value) => {
      if (value) {
        lock()
        void focusFirst()
      } else {
        unlock()
      }
    },
    { immediate: true },
  )

  onMounted(() => window.addEventListener('keydown', onKeydown))
  onUnmounted(() => {
    window.removeEventListener('keydown', onKeydown)
    if (open.value) unlock()
  })
}
