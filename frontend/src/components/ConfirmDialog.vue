<script setup lang="ts">
import { computed, ref } from 'vue'
import { useUiStore } from '@/stores/ui'
import { useFocusTrap } from '@/composables/useFocusTrap'

const ui = useUiStore()
const rootRef = ref<HTMLElement | null>(null)
const confirmButton = ref<HTMLButtonElement | null>(null)
const cancelButton = ref<HTMLButtonElement | null>(null)
const openRef = computed(() => ui.confirmState.open)

useFocusTrap(openRef, rootRef, {
  onEscape: () => ui.resolveConfirm(false),
  initialFocus: () => (ui.confirmState.danger ? cancelButton.value : confirmButton.value),
})
</script>

<template>
  <div
    v-if="ui.confirmState.open"
    class="modal-backdrop"
    role="presentation"
    @click.self="ui.resolveConfirm(false)"
  >
    <div ref="rootRef" class="modal modal-sm" role="dialog" aria-modal="true" :aria-label="ui.confirmState.title">
      <div class="modal-header">
        <div class="modal-title">{{ ui.confirmState.title }}</div>
      </div>
      <div class="modal-body">{{ ui.confirmState.message }}</div>
      <div class="modal-footer">
        <button ref="cancelButton" class="btn" @click="ui.resolveConfirm(false)">{{ ui.confirmState.cancelText }}</button>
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
