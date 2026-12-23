<script setup lang="ts">
const props = defineProps<{ modelValue: string; tabs: Array<{ id: string; label: string }> }>()
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()

function selectAt(index: number) {
  const tab = props.tabs[(index + props.tabs.length) % props.tabs.length]
  if (tab) emit('update:modelValue', tab.id)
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
      role="tab"
      :aria-selected="modelValue === tab.id"
      :data-tab="tab.id"
      @click="emit('update:modelValue', tab.id)"
    >
      {{ tab.label }}
    </button>
  </div>
</template>
