<script setup lang="ts">
import { computed } from 'vue'
import AppIcon from './AppIcon.vue'
import { useToastStore } from '@/stores/toast'
import { copyText } from '@/utils/clipboard'
import { prettyJson } from '@/utils/format'

const props = withDefaults(
  defineProps<{ value: unknown; label?: string; maxHeight?: string; downloadName?: string }>(),
  {
    label: 'JSON',
    maxHeight: '420px',
  },
)

const toast = useToastStore()
const text = computed(() => prettyJson(props.value))

async function copy() {
  const ok = await copyText(text.value)
  if (ok) toast.success(`${props.label} 已复制`)
  else toast.error('复制失败，请手动选择')
}

function download() {
  if (!props.downloadName) return
  const blob = new Blob([text.value], { type: 'application/json;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const anchor = document.createElement('a')
  anchor.href = url
  anchor.download = props.downloadName
  anchor.click()
  URL.revokeObjectURL(url)
  toast.success('JSON 已下载')
}
</script>

<template>
  <div class="card">
    <div class="card-header">
      <div class="card-title">{{ label }}</div>
      <div class="card-actions">
        <button class="btn btn-sm" @click="copy"><AppIcon name="copy" :size="14" />复制</button>
        <button v-if="downloadName" class="btn btn-sm" @click="download">
          <AppIcon name="download" :size="14" />下载
        </button>
      </div>
    </div>
    <div class="card-body">
      <pre class="json-viewer" :style="{ maxHeight }">{{ text }}</pre>
    </div>
  </div>
</template>
