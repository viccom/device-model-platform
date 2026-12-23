<script setup lang="ts">
import { useToastStore } from '@/stores/toast'

const toast = useToastStore()
</script>

<template>
  <div class="toast-root" aria-live="polite" aria-atomic="true">
    <div v-for="item in toast.items" :key="item.id" class="toast" :class="item.kind">
      {{ item.message }}
    </div>
  </div>
</template>
