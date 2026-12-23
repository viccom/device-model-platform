<script setup lang="ts">
import { computed } from 'vue'
import { statusLabel } from '@/utils/format'

const props = defineProps<{ status?: string | null; label?: string; plain?: boolean }>()

const allowed = ['draft', 'published', 'retired', 'active', 'deprecated', 'error', 'info']
const cls = computed(() => {
  const key = String(props.status ?? 'retired').toLowerCase()
  return allowed.includes(key) ? key : 'retired'
})
</script>

<template>
  <span class="badge" :class="[`badge-${cls}`, { 'badge-plain': plain }]">
    {{ label ?? statusLabel(status) }}
  </span>
</template>
