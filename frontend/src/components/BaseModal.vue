<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import AppIcon from './AppIcon.vue'

const props = withDefaults(
  defineProps<{
    open: boolean
    title: string
    size?: 'sm' | 'md' | 'lg' | 'xl'
    closeOnBackdrop?: boolean
    dismissible?: boolean
  }>(),
  { size: 'md', closeOnBackdrop: true, dismissible: true },
)

const emit = defineEmits<{ close: [] }>()
const rootRef = ref<HTMLElement | null>(null)

function focusableItems(): HTMLElement[] {
  if (!rootRef.value) return []
  return Array.from(
    rootRef.value.querySelectorAll<HTMLElement>(
      'a[href], button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])',
    ),
  ).filter((element) => element.offsetParent !== null)
}

async function focusFirst() {
  await nextTick()
  const items = focusableItems()
  const preferred = items.find((element) => element.matches('input, select, textarea'))
  ;(preferred ?? items[0])?.focus()
}

function onKeydown(event: KeyboardEvent) {
  if (!props.open) return
  if (event.key === 'Escape' && props.dismissible) {
    event.preventDefault()
    emit('close')
    return
  }
  if (event.key !== 'Tab') return
  const items = focusableItems()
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
  () => props.open,
  (open) => {
    if (open) void focusFirst()
  },
  { immediate: true },
)

onMounted(() => window.addEventListener('keydown', onKeydown))
onUnmounted(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <div
    v-if="open"
    class="modal-backdrop"
    role="presentation"
    @click.self="closeOnBackdrop && emit('close')"
  >
    <div
      ref="rootRef"
      class="modal"
      :class="`modal-${size}`"
      role="dialog"
      aria-modal="true"
      :aria-label="title"
    >
      <div class="modal-header">
        <div class="modal-title">{{ title }}</div>
        <button
          v-if="dismissible"
          type="button"
          class="icon-btn modal-close"
          aria-label="关闭"
          @click="emit('close')"
        >
          <AppIcon name="x" :size="16" />
        </button>
      </div>
      <div class="modal-body">
        <slot />
      </div>
      <div v-if="$slots.footer" class="modal-footer">
        <slot name="footer" />
      </div>
    </div>
  </div>
</template>
