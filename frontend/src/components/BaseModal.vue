<script setup lang="ts">
import { computed, ref } from 'vue'
import AppIcon from './AppIcon.vue'
import { useFocusTrap } from '@/composables/useFocusTrap'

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
const openRef = computed(() => props.open)

useFocusTrap(openRef, rootRef, {
  onEscape: () => {
    if (props.dismissible) emit('close')
  },
  initialFocus: () =>
    rootRef.value?.querySelector<HTMLElement>('input:not(:disabled), select:not(:disabled), textarea:not(:disabled)'),
})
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
