<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import AppIcon from '@/components/AppIcon.vue'
import EmptyState from '@/components/EmptyState.vue'
import ModelFormModal from '@/components/ModelFormModal.vue'
import PageHeader from '@/components/PageHeader.vue'
import StatusBadge from '@/components/StatusBadge.vue'
import { api } from '@/api'
import type { DeviceModel, ModelVersion } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import { useCatalogStore } from '@/stores/catalog'
import { apiErrorText } from '@/utils/errors'
import { formatTime } from '@/utils/format'
import { fetchPageWithBackoff } from '@/utils/pagination'

const router = useRouter()
const auth = useAuthStore()
const catalog = useCatalogStore()

const models = ref<DeviceModel[]>([])
const versionMap = ref<Record<string, ModelVersion[]>>({})
const versionFailures = ref(0)
const loading = ref(true)
const error = ref<string | null>(null)
const limit = ref(50)
const offset = ref(0)
const modalOpen = ref(false)
const filters = reactive({ q: '', vendor_id: '', category_id: '', status: 'all' })
let listSeq = 0
let debounceTimer: number | undefined

const canWrite = computed(() => auth.can('editor'))
const pageNumber = computed(() => Math.floor(offset.value / limit.value) + 1)
const hasNext = computed(() => models.value.length === limit.value)

function latestPublished(code: string): ModelVersion | null {
  const candidates = (versionMap.value[code] ?? [])
    .filter((version) => version.status === 'published')
    .sort((left, right) => right.revision - left.revision)
  return candidates[0] ?? null
}

async function loadVersions(items: DeviceModel[], seq: number) {
  const next: Record<string, ModelVersion[]> = {}
  let failed = 0
  let cursor = 0
  const workers = Array.from({ length: Math.min(6, items.length) }, async () => {
    while (cursor < items.length) {
      const model = items[cursor]
      cursor += 1
      try {
        const response = await api.versions.list(model.model_code)
        next[model.model_code] = response.data.items
      } catch {
        next[model.model_code] = []
        failed += 1
      }
    }
  })
  await Promise.all(workers)
  if (seq === listSeq) {
    versionMap.value = next
    versionFailures.value = failed
  }
}

async function load() {
  const seq = ++listSeq
  loading.value = true
  error.value = null
  versionFailures.value = 0
  versionMap.value = {}
  try {
    const page = await fetchPageWithBackoff(
      async (offset) =>
        (
          await api.models.list({
            q: filters.q.trim() || undefined,
            vendor_id: filters.vendor_id || undefined,
            category_id: filters.category_id || undefined,
            status: filters.status === 'all' ? undefined : filters.status,
            limit: limit.value,
            offset,
          })
        ).data,
      offset.value,
      limit.value,
    )
    if (seq !== listSeq) return
    models.value = page.items
    limit.value = page.limit
    offset.value = page.offset
    loading.value = false
    void loadVersions(page.items, seq)
  } catch (err) {
    if (seq !== listSeq) return
    error.value = apiErrorText(err)
  } finally {
    if (seq === listSeq) loading.value = false
  }
}

function resetFilters() {
  filters.q = ''
  filters.vendor_id = ''
  filters.category_id = ''
  filters.status = 'all'
  offset.value = 0
}

function changePage(delta: number) {
  const next = offset.value + delta * limit.value
  if (next < 0) return
  offset.value = next
  void load()
}

function onSaved(model: DeviceModel) {
  void catalog.loadModels(true)
  void router.push(`/models/${encodeURIComponent(model.model_code)}`)
}

watch(
  () => [filters.q, filters.vendor_id, filters.category_id, filters.status],
  () => {
    window.clearTimeout(debounceTimer)
    debounceTimer = window.setTimeout(() => {
      offset.value = 0
      void load()
    }, 250)
  },
)

onMounted(() => {
  void Promise.all([catalog.loadVendors(), catalog.loadCategories()])
  void load()
})
onUnmounted(() => window.clearTimeout(debounceTimer))
</script>

<template>
  <PageHeader title="型号" sub="设备型号档案（型号库，不是设备资产库）。">
    <template #actions>
      <button
        class="btn btn-primary"
        :disabled="!canWrite"
        :title="canWrite ? undefined : '需要 editor 或 admin 角色'"
        @click="modalOpen = true"
      >
        <AppIcon name="plus" :size="15" />新建型号
      </button>
    </template>
  </PageHeader>

  <div v-if="!canWrite" class="banner info">
    <AppIcon name="lock" :size="16" />当前角色为 viewer：可浏览和检索，写操作已禁用。
  </div>

  <div class="filter-bar">
    <input
      v-model="filters.q"
      class="input"
      style="min-width: 260px"
      placeholder="搜索型号编码 / 名称 / 厂商…"
      aria-label="搜索型号"
    />
    <select v-model="filters.vendor_id" class="select" aria-label="厂商筛选">
      <option value="">全部厂商</option>
      <option v-for="vendor in catalog.vendors" :key="vendor.vendor_id" :value="vendor.vendor_id">
        {{ vendor.name }}
      </option>
    </select>
    <select v-model="filters.category_id" class="select" aria-label="品类筛选">
      <option value="">全部品类</option>
      <option v-for="category in catalog.categoryOptions" :key="category.category_id" :value="category.category_id">
        {{ '— '.repeat(category.depth) }}{{ category.name }}
      </option>
    </select>
    <select v-model="filters.status" class="select" aria-label="状态筛选">
      <option value="all">全部状态</option>
      <option value="active">启用</option>
      <option value="deprecated">弃用</option>
    </select>
    <button class="btn" type="button" @click="resetFilters">重置</button>
    <span class="muted">本页 {{ models.length }} 个型号</span>
  </div>

  <div v-if="error" class="banner error" role="alert">
    <AppIcon name="alert" :size="16" />{{ error }}
    <button class="btn btn-sm banner-action" @click="load">重试</button>
  </div>
  <div v-if="versionFailures" class="banner warning" role="status">
    <AppIcon name="alert" :size="16" />部分型号版本读取失败（{{ versionFailures }} 个），「最新发布」列可能不完整。
  </div>

  <div class="card">
    <div v-if="loading" class="loading-block" aria-label="正在加载型号">
      <div class="skeleton" style="width: 100%" />
      <div class="skeleton" style="width: 100%" />
      <div class="skeleton" style="width: 100%" />
    </div>
    <EmptyState
      v-else-if="!models.length"
      icon="box"
      title="没有匹配的型号"
      :sub="canWrite ? '调整筛选条件，或新建一个型号档案。' : '调整筛选条件后重试。'"
    />
    <div v-else class="table-wrap">
      <table class="data-table">
        <thead>
          <tr>
            <th>型号编码</th>
            <th>名称 / 厂商</th>
            <th>品类</th>
            <th>最新发布</th>
            <th>状态</th>
            <th>更新时间</th>
            <th />
          </tr>
        </thead>
        <tbody>
          <tr v-for="model in models" :key="model.model_code" class="clickable" @click="router.push(`/models/${encodeURIComponent(model.model_code)}`)">
            <td class="mono">{{ model.model_code }}</td>
            <td>
              <div>{{ model.name ?? '—' }}</div>
              <div class="muted small">{{ catalog.vendorName(model.vendor_id) }} · {{ model.model_no }}</div>
            </td>
            <td>{{ catalog.categoryName(model.category_id) }}</td>
            <td>
              <span v-if="latestPublished(model.model_code)" class="mono">@{{ latestPublished(model.model_code)?.revision }}</span>
              <span v-else class="muted">—</span>
            </td>
            <td><StatusBadge :status="model.status" /></td>
            <td class="muted nowrap">{{ formatTime(model.updated_at) }}</td>
            <td class="actions">
              <button class="btn btn-sm btn-ghost" @click.stop="router.push(`/models/${encodeURIComponent(model.model_code)}`)">
                查看<AppIcon name="chevron" :size="14" />
              </button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>

  <div v-if="offset > 0 || hasNext" class="pager">
    <span class="muted">第 {{ pageNumber }} 页</span>
    <button class="btn btn-sm" :disabled="offset === 0" @click="changePage(-1)">上一页</button>
    <button class="btn btn-sm" :disabled="!hasNext" @click="changePage(1)">下一页</button>
  </div>

  <ModelFormModal :open="modalOpen" @close="modalOpen = false" @saved="onSaved" />
</template>
