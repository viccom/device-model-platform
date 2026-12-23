<script setup lang="ts">
import { computed } from 'vue'
import { safeExternalUrl } from '@/utils/url'

const props = defineProps<{ uri: string; title?: string }>()
const safe = computed(() => safeExternalUrl(props.uri))
const insecure = computed(() => safe.value?.startsWith('http://') ?? false)
</script>

<template>
  <span class="document-link">
    <a v-if="safe" :href="safe" :title="title ?? uri" target="_blank" rel="noreferrer">{{ uri }}</a>
    <span v-else class="muted">无效链接</span>
    <span v-if="insecure" class="badge badge-draft">非 HTTPS</span>
  </span>
</template>
