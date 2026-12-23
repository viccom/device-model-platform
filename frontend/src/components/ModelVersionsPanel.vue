<script setup lang="ts">
import { useRouter } from 'vue-router'
import AppIcon from './AppIcon.vue'
import EmptyState from './EmptyState.vue'
import StatusBadge from './StatusBadge.vue'
import type { ModelVersion } from '@/api/types'
import { useToastStore } from '@/stores/toast'
import { copyText } from '@/utils/clipboard'
import { formatTime, shortHash } from '@/utils/format'

withDefaults(defineProps<{ versions: ModelVersion[]; canWrite?: boolean }>(), { canWrite: false })

const router = useRouter()
const toast = useToastStore()

async function copyHash(hash: string | null) {
  if (!hash) return
  const ok = await copyText(hash)
  if (ok) toast.success('content_hash 已复制')
  else toast.error('复制失败，请手动选择')
}
</script>

<template>
  <div v-if="!versions.length" class="card">
    <EmptyState
      icon="layers"
      title="暂无版本"
      :sub="canWrite ? '新建草稿版本，录入点表与通讯档案。' : '等待编辑人员创建草稿版本。'"
    />
  </div>
  <div v-else class="card">
    <div v-for="version in versions" :key="version.revision" class="version-card" data-testid="version-row">
      <div class="version-rev">@{{ version.revision }}</div>
      <div style="flex: 1; min-width: 0">
        <div class="search-result-title">
          <strong>{{ version.label ?? '未命名版本' }}</strong>
          <StatusBadge :status="version.status" />
          <span v-if="version.hardware_rev" class="muted small">hw {{ version.hardware_rev }}</span>
        </div>
        <div class="muted" style="margin-top: 4px">
          {{ version.content.tags.length }} 个点位 · {{ version.content.params.length }} 个参数 ·
          {{ version.content.comm_profiles.length }} 个通讯档案
        </div>
        <div class="muted small" style="margin-top: 4px">
          {{ version.published_at ? `发布 ${formatTime(version.published_at)}` : `更新 ${formatTime(version.updated_at)}` }}
        </div>
        <div v-if="version.content_hash" style="margin-top: 6px">
          <button class="hash" type="button" title="复制完整 content_hash" @click="copyHash(version.content_hash)">
            {{ shortHash(version.content_hash) }}
          </button>
        </div>
      </div>
      <button class="btn btn-sm" @click="router.push(`/models/${encodeURIComponent(version.model_code)}/versions/${version.revision}`)">
        查看<AppIcon name="chevron" :size="14" />
      </button>
    </div>
  </div>
</template>
