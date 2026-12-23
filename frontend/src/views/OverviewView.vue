<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { useRouter } from 'vue-router'
import PageHeader from '@/components/PageHeader.vue'
import AppIcon from '@/components/AppIcon.vue'
import EmptyState from '@/components/EmptyState.vue'
import StatusBadge from '@/components/StatusBadge.vue'
import { api } from '@/api'
import type { AuditRecord, DeviceModel, ModelVersion } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import { useCatalogStore } from '@/stores/catalog'
import { useToastStore } from '@/stores/toast'
import { apiErrorText } from '@/utils/errors'
import { formatTime } from '@/utils/format'

const router = useRouter()
const auth = useAuthStore()
const catalog = useCatalogStore()
const toast = useToastStore()

const loading = ref(true)
const error = ref<string | null>(null)
const health = reactive<{ api: boolean | null; ready: boolean | null }>({ api: null, ready: null })
const audits = ref<AuditRecord[]>([])
const versions = ref<ModelVersion[]>([])
const versionFailures = ref(0)
const quickQuery = ref('')
const quickLoading = ref(false)
let loadSeq = 0
const VERSION_SAMPLE_LIMIT = 200

async function fetchVersionIndex(models: DeviceModel[]): Promise<{ versions: ModelVersion[]; failed: number }> {
  const output: ModelVersion[] = []
  let failed = 0
  let cursor = 0
  const workers = Array.from({ length: Math.min(6, models.length) }, async () => {
    while (cursor < models.length) {
      const model = models[cursor]
      cursor += 1
      try {
        const response = await api.versions.list(model.model_code)
        output.push(...response.data.items)
      } catch {
        failed += 1
      }
    }
  })
  await Promise.all(workers)
  return { versions: output, failed }
}

async function load() {
  const seq = ++loadSeq
  loading.value = true
  error.value = null
  versionFailures.value = 0
  try {
    await Promise.all([
      catalog.loadVendors(true),
      catalog.loadCategories(true),
      catalog.loadProjections(true),
      catalog.loadModels(true),
    ])
    const [healthRes, readyRes, versionIndex, auditRes] = await Promise.all([
      api.health().catch(() => null),
      api.ready().catch(() => null),
      fetchVersionIndex(catalog.models.slice(0, VERSION_SAMPLE_LIMIT)),
      auth.can('admin') ? api.audit.list({ limit: 5 }).catch(() => null) : Promise.resolve(null),
    ])
    if (seq !== loadSeq) return
    health.api = Boolean(healthRes)
    health.ready = Boolean(readyRes)
    versions.value = versionIndex.versions
    versionFailures.value = versionIndex.failed
    audits.value = auditRes?.data.items ?? []
  } catch (err) {
    if (seq !== loadSeq) return
    error.value = apiErrorText(err)
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

const publishedCount = computed(() => versions.value.filter((version) => version.status === 'published').length)
const draftCount = computed(() => versions.value.filter((version) => version.status === 'draft').length)
const indexedModelCount = computed(() => Math.min(catalog.models.length, VERSION_SAMPLE_LIMIT))
const defaultProjection = computed(() => {
  const projection = catalog.publishedProjections[0] ?? catalog.projections[0]
  return projection ? `${projection.name}@${projection.version}` : '—'
})
const drafts = computed(() => {
  const modelByCode = new Map(catalog.models.map((model) => [model.model_code, model]))
  return versions.value
    .filter((version) => version.status === 'draft')
    .sort((left, right) => right.updated_at - left.updated_at)
    .slice(0, 6)
    .map((version) => ({ version, model: modelByCode.get(version.model_code) }))
})

async function quickLocate() {
  const query = quickQuery.value.trim()
  if (!query) {
    await router.push('/locate')
    return
  }
  quickLoading.value = true
  try {
    const { data } = await api.search({ q: query, limit: 10 })
    if (data.status === 'unique' && data.candidates[0]) {
      await router.push(`/models/${encodeURIComponent(data.candidates[0].model_code)}`)
    } else {
      await router.push({ path: '/locate', query: { q: query } })
    }
  } catch (err) {
    toast.error(apiErrorText(err))
    await router.push({ path: '/locate', query: { q: query } })
  } finally {
    quickLoading.value = false
  }
}

onMounted(() => void load())
</script>

<template>
  <PageHeader title="总览" sub="设备型号目录的健康状态、待办与最近操作。">
    <template #actions>
      <button class="btn" @click="router.push('/locate')"><AppIcon name="search" :size="15" />定位型号</button>
    </template>
  </PageHeader>

  <div v-if="error" class="banner error" role="alert">
    <AppIcon name="alert" :size="16" />{{ error }}
    <button class="btn btn-sm banner-action" @click="load">重试</button>
  </div>
  <div v-if="versionFailures" class="banner warning" role="status">
    <AppIcon name="alert" :size="16" />{{ versionFailures }} 个型号的版本读取失败，统计可能不完整。
    <button class="btn btn-sm banner-action" @click="load">重试</button>
  </div>

  <div v-if="loading" class="stat-grid" aria-label="正在加载总览">
    <div v-for="index in 4" :key="index" class="card stat-card">
      <div class="skeleton" style="width: 42%" />
      <div class="skeleton" style="width: 32%; height: 28px; margin-top: 12px" />
      <div class="skeleton" style="width: 70%; margin-top: 10px" />
    </div>
  </div>
  <div v-else class="stat-grid">
    <div class="card stat-card">
      <div class="stat-label"><AppIcon name="box" :size="14" />型号</div>
      <div class="stat-value">{{ catalog.models.length }}</div>
      <div class="stat-foot">{{ catalog.vendors.length }} 家厂商 · {{ catalog.categoryOptions.length }} 个品类</div>
    </div>
    <div class="card stat-card">
      <div class="stat-label"><AppIcon name="layers" :size="14" />已发布版本</div>
      <div class="stat-value">{{ publishedCount }}</div>
      <div class="stat-foot">已索引 {{ indexedModelCount }} 个型号</div>
    </div>
    <div class="card stat-card">
      <div class="stat-label"><AppIcon name="file" :size="14" />待发布草稿</div>
      <div class="stat-value">{{ draftCount }}</div>
      <div class="stat-foot">需要 admin 审核发布</div>
    </div>
    <div class="card stat-card">
      <div class="stat-label"><AppIcon name="tag" :size="14" />命名投影</div>
      <div class="stat-value">{{ catalog.projections.length }}</div>
      <div class="stat-foot">默认：<span class="mono">{{ defaultProjection }}</span></div>
    </div>
  </div>

  <div class="card" style="margin-bottom: 16px">
    <div class="card-header">
      <div>
        <div class="card-title">快速定位</div>
        <div class="card-sub">型号编码、厂商型号、标准码、别名或 OEM 等价均可</div>
      </div>
    </div>
    <div class="card-body">
      <form class="search-row" @submit.prevent="quickLocate">
        <input
          v-model="quickQuery"
          class="input input-lg"
          placeholder="例如 DTZ341 / 6951234567890 / DTZ-341"
          aria-label="快速定位型号"
        />
        <button class="btn btn-primary" type="submit" :disabled="quickLoading">
          <AppIcon name="search" :size="15" />{{ quickLoading ? '定位中…' : '定位' }}
        </button>
      </form>
      <div class="search-row" style="margin-top: 10px">
        <span class="muted">示例：</span>
        <button class="chip" type="button" @click="quickQuery = 'dtz341'">dtz341</button>
        <button class="chip" type="button" @click="quickQuery = '6951234567890'">GTIN</button>
        <button class="chip" type="button" @click="quickQuery = 'DTZ-341'">别名</button>
      </div>
    </div>
  </div>

  <div class="card" style="margin-bottom: 16px">
    <div class="health-strip">
      <div class="health-item">
        <span class="dot" :class="{ danger: health.api === false, warn: health.api === null }" />
        API <strong>{{ health.api === null ? '检查中…' : health.api ? 'ok' : '不可用' }}</strong>
      </div>
      <div class="health-item">
        <span class="dot" :class="{ danger: health.ready === false, warn: health.ready === null }" />
        数据库 <strong>{{ health.ready === null ? '检查中…' : health.ready ? 'ready' : '未就绪' }}</strong>
      </div>
      <div class="health-item">
        <span class="dot" />
        默认投影 <strong class="mono">{{ defaultProjection }}</strong>
      </div>
      <div class="health-item muted">/healthz · /readyz · <a href="/metrics" target="_blank" rel="noreferrer">/metrics</a></div>
    </div>
  </div>

  <div class="grid-2">
    <div class="card">
      <div class="card-header">
        <div class="card-title">最近审计</div>
        <div class="card-actions">
          <button v-if="auth.can('admin')" class="btn btn-sm btn-ghost" @click="router.push('/audit')">
            全部<AppIcon name="chevron" :size="14" />
          </button>
        </div>
      </div>
      <div v-if="!auth.can('admin')" class="card-body">
        <EmptyState icon="shield" title="审计查询需要 admin 角色" sub="当前角色仍可浏览目录、版本与投影。" />
      </div>
      <div v-else-if="!audits.length" class="card-body">
        <EmptyState icon="activity" title="暂无审计记录" sub="写操作完成后会出现在这里。" />
      </div>
      <div v-else class="table-wrap">
        <table class="data-table">
          <thead><tr><th>时间</th><th>Actor</th><th>动作</th><th>实体</th></tr></thead>
          <tbody>
            <tr v-for="record in audits" :key="record.id">
              <td class="muted nowrap">{{ formatTime(record.ts) }}</td>
              <td>{{ record.actor }}</td>
              <td class="mono">{{ record.action }}</td>
              <td class="mono">{{ record.entity_type }}:{{ record.entity_id }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <div class="card">
      <div class="card-header">
        <div class="card-title">待发布草稿</div>
        <div class="card-sub">{{ draftCount }} 项</div>
      </div>
      <div v-if="!drafts.length" class="card-body">
        <EmptyState icon="check" title="没有待发布草稿" sub="所有变更都已发布或归档。" />
      </div>
      <div v-else class="table-wrap">
        <table class="data-table">
          <thead><tr><th>型号</th><th>状态</th><th>标签</th><th>更新</th></tr></thead>
          <tbody>
            <tr v-for="entry in drafts" :key="`${entry.version.model_code}@${entry.version.revision}`">
              <td>
                <button
                  class="link-btn mono"
                  @click="router.push(`/models/${entry.version.model_code}/versions/${entry.version.revision}`)"
                >
                  {{ entry.version.model_code }}@{{ entry.version.revision }}
                </button>
                <div class="muted small">{{ entry.model?.name ?? '—' }}</div>
              </td>
              <td><StatusBadge :status="entry.version.status" /></td>
              <td class="muted">{{ entry.version.label ?? '—' }}</td>
              <td class="muted nowrap">{{ formatTime(entry.version.updated_at) }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>
  </div>
</template>
