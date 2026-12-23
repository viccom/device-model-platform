<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{ errors: Record<string, string> }>()
const entries = computed(() => Object.entries(props.errors))
</script>

<template>
  <ul v-if="entries.length" class="error-summary" role="alert">
    <li v-for="[path, message] in entries" :key="path">
      <span class="mono">{{ path }}</span>：{{ message }}
    </li>
  </ul>
</template>
