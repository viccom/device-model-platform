<script setup lang="ts">
import { ref, watch } from 'vue'
import AppIcon from './AppIcon.vue'
import EmptyState from './EmptyState.vue'
import { api } from '@/api'
import type { BundleEnvelope } from '@/api/types'
import { useToastStore } from '@/stores/toast'
import { copyText } from '@/utils/clipboard'
import { downloadTextFile } from '@/utils/download'
import { apiErrorText } from '@/utils/errors'
import { prettyJson } from '@/utils/format'

const props = withDefaults(
  defineProps<{
    projection: string
    models?: string
    title?: string
    sub?: string
  }>(),
  {
    title: 'Bundle 预览',
    models: '',
    sub: '复制/下载为服务端原始字节；预览为格式化显示',
  },
)

const toast = useToastStore()
const data = ref<BundleEnvelope | null>(null)
const rawText = ref('')
const loading = ref(false)
const error = ref<string | null>(null)
let requestSeq = 0

function queryModels(): string | undefined {
  const value = props.models.trim()
  return value || undefined
}

async function load() {
  const seq = ++requestSeq
  if (!props.projection) {
    data.value = null
    rawText.value = ''
    error.value = null
    loading.value = false
    return
  }
  loading.value = true
  error.value = null
  try {
    const response = await api.bundleText({ projection: props.projection, models: queryModels() })
    if (seq !== requestSeq) return
    rawText.value = response.text
    data.value = JSON.parse(response.text) as BundleEnvelope
  } catch (err) {
    if (seq !== requestSeq) return
    data.value = null
    rawText.value = ''
    error.value = apiErrorText(err)
  } finally {
    if (seq === requestSeq) loading.value = false
  }
}

async function copy() {
  if (!rawText.value) return
  const ok = await copyText(rawText.value)
  if (ok) toast.success('Bundle JSON 已复制')
  else toast.error('复制失败，请手动选择')
}

function download() {
  if (!data.value || !rawText.value) return
  downloadTextFile(
    rawText.value,
    `bundle-${data.value.projection.replace(/[^a-zA-Z0-9._-]/g, '-')}.json`,
  )
  toast.success('Bundle JSON 已下载')
}

watch(
  () => [props.projection, props.models],
  () => void load(),
  { immediate: true },
)
</script>

<template>
  <div class="card">
    <div class="card-header">
      <div>
        <div class="card-title">{{ title }}</div>
        <div class="card-sub">{{ sub }}</div>
      </div>
      <div class="card-actions">
        <slot name="controls" />
        <button class="btn btn-sm" :disabled="loading" @click="load">
          <AppIcon name="refresh" :size="14" />刷新
        </button>
        <button class="btn btn-sm" :disabled="!data" @click="copy">
          <AppIcon name="copy" :size="14" />复制
        </button>
        <button class="btn btn-sm" :disabled="!data" @click="download">
          <AppIcon name="download" :size="14" />下载
        </button>
      </div>
    </div>
    <div class="card-body">
      <div v-if="loading" class="loading-block" aria-label="正在编译 Bundle">
        <div class="skeleton" style="width: 42%" />
        <div class="skeleton" style="width: 86%" />
        <div class="skeleton" style="width: 72%" />
        <div class="skeleton" style="width: 60%" />
      </div>
      <div v-else-if="error" class="banner error" role="alert">
        <AppIcon name="alert" :size="16" />{{ error }}
        <button class="btn btn-sm banner-action" @click="load">重试</button>
      </div>
      <EmptyState
        v-else-if="!projection"
        icon="layers"
        title="请选择已发布投影"
        sub="只有已发布的命名投影才能编译 bundle。"
      />
      <pre v-else-if="data" class="json-viewer" style="max-height: 520px">{{ prettyJson(data) }}</pre>
    </div>
  </div>
</template>
