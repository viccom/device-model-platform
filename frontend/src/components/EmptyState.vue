<script setup lang="ts">
import AppIcon from './AppIcon.vue'

withDefaults(defineProps<{ icon?: string; title: string; sub?: string }>(), { icon: 'box' })
</script>

<template>
  <div class="empty-state">
    <AppIcon :name="icon" :size="32" />
    <div class="empty-title">{{ title }}</div>
    <div v-if="sub">{{ sub }}</div>
  </div>
</template>
