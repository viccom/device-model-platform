<script setup lang="ts">
import { nextTick, ref } from 'vue'

const props = defineProps<{ modelValue: string; tabs: Array<{ id: string; label: string }> }>()
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()
const tabRefs = ref<HTMLButtonElement[]>([])

async function selectAt(index: number) {
  const tab = props.tabs[(index + props.tabs.length) % props.tabs.length]
  if (!tab) return
  emit('update:modelValue', tab.id)
  await nextTick()
  tabRefs.value[(index + props.tabs.length) % props.tabs.length]?.focus()
}

function onKeydown(event: KeyboardEvent) {
  const index = props.tabs.findIndex((tab) => tab.id === props.modelValue)
  if (index < 0) return
  if (event.key === 'ArrowRight') {
    event.preventDefault()
    selectAt(index + 1)
  } else if (event.key === 'ArrowLeft') {
    event.preventDefault()
    selectAt(index - 1)
  } else if (event.key === 'Home') {
    event.preventDefault()
    selectAt(0)
  } else if (event.key === 'End') {
    event.preventDefault()
    selectAt(props.tabs.length - 1)
  }
}
</script>

<template>
  <div class="tabs" role="tablist" @keydown="onKeydown">
    <button
      v-for="tab in tabs"
      :key="tab.id"
      type="button"
      class="tab"
      :class="{ active: modelValue === tab.id }"
      :id="`tab-${tab.id}`"
      role="tab"
      :aria-selected="modelValue === tab.id"
      :aria-controls="`panel-${tab.id}`"
      :tabindex="modelValue === tab.id ? 0 : -1"
      :data-tab="tab.id"
      ref="tabRefs"
      @click="emit('update:modelValue', tab.id)"
    >
      {{ tab.label }}
    </button>
  </div>
</template>
