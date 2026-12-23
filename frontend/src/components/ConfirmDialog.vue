<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useUiStore } from '@/stores/ui'

const ui = useUiStore()
const confirmButton = ref<HTMLButtonElement | null>(null)

function onKeydown(event: KeyboardEvent) {
  if (!ui.confirmState.open) return
  if (event.key === 'Escape') {
    event.preventDefault()
    ui.resolveConfirm(false)
  }
}

watch(
  () => ui.confirmState.open,
  async (open) => {
    if (!open) return
    await nextTick()
    confirmButton.value?.focus()
  },
)

onMounted(() => window.addEventListener('keydown', onKeydown))
onUnmounted(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <div
    v-if="ui.confirmState.open"
    class="modal-backdrop"
    role="presentation"
    @click.self="ui.resolveConfirm(false)"
  >
    <div class="modal modal-sm" role="dialog" aria-modal="true" :aria-label="ui.confirmState.title">
      <div class="modal-header">
        <div class="modal-title">{{ ui.confirmState.title }}</div>
      </div>
      <div class="modal-body">{{ ui.confirmState.message }}</div>
      <div class="modal-footer">
        <button class="btn" @click="ui.resolveConfirm(false)">{{ ui.confirmState.cancelText }}</button>
        <button
          ref="confirmButton"
          class="btn"
          :class="ui.confirmState.danger ? 'btn-danger' : 'btn-primary'"
          @click="ui.resolveConfirm(true)"
        >
          {{ ui.confirmState.confirmText }}
        </button>
      </div>
    </div>
  </div>
</template>
