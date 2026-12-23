<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref, watch } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import BaseModal from '@/components/BaseModal.vue'
import EmptyState from '@/components/EmptyState.vue'
import JsonViewer from '@/components/JsonViewer.vue'
import PageHeader from '@/components/PageHeader.vue'
import { api } from '@/api'
import type { AuditRecord } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import { apiErrorText } from '@/utils/errors'
import { formatTime } from '@/utils/format'
import { fetchPageWithBackoff } from '@/utils/pagination'

const auth = useAuthStore()

const records = ref<AuditRecord[]>([])
const loading = ref(true)
const error = ref<string | null>(null)
const limit = ref(50)
const offset = ref(0)
const detailRecord = ref<AuditRecord | null>(null)
const filters = reactive({ entity_type: '', entity_id: '', action: '' })
let requestSeq = 0
let debounceTimer: number | undefined

const isAdmin = computed(() => auth.can('admin'))
const pageNumber = computed(() => Math.floor(offset.value / limit.value) + 1)
const hasNext = computed(() => records.value.length === limit.value)
const commonActions = ['version.publish', 'version.retire', 'projection.publish', 'user.create']

function detailSummary(detail: unknown): string {
  try {
    const text = JSON.stringify(detail)
    return text.length > 96 ? `${text.slice(0, 96)}…` : text
  } catch {
    return String(detail)
  }
}

async function load() {
  if (!isAdmin.value) {
    loading.value = false
    return
  }
  const seq = ++requestSeq
  loading.value = true
  error.value = null
  try {
    const page = await fetchPageWithBackoff(
      async (offset) =>
        (
          await api.audit.list({
            entity_type: filters.entity_type.trim() || undefined,
            entity_id: filters.entity_id.trim() || undefined,
            action: filters.action.trim() || undefined,
            limit: limit.value,
            offset,
          })
        ).data,
      offset.value,
      limit.value,
    )
    if (seq !== requestSeq) return
    records.value = page.items
    limit.value = page.limit
    offset.value = page.offset
  } catch (err) {
    if (seq !== requestSeq) return
    error.value = apiErrorText(err)
  } finally {
    if (seq === requestSeq) loading.value = false
  }
}

function setAction(action: string) {
  filters.action = action
  offset.value = 0
}

function resetFilters() {
  filters.entity_type = ''
  filters.entity_id = ''
  filters.action = ''
  offset.value = 0
}

function changePage(delta: number) {
  const next = offset.value + delta * limit.value
  if (next < 0) return
  offset.value = next
  void load()
}

watch(
  () => [filters.entity_type, filters.entity_id, filters.action],
  () => {
    window.clearTimeout(debounceTimer)
    debounceTimer = window.setTimeout(() => {
      offset.value = 0
      void load()
    }, 250)
  },
)

onMounted(() => void load())
onUnmounted(() => window.clearTimeout(debounceTimer))
</script>

<template>
  <PageHeader title="审计" sub="所有写操作的不可变记录；按 entity_type / entity_id / action 精确过滤，倒序分页。">
    <template #actions>
      <button v-if="isAdmin" class="btn" :disabled="loading" @click="load"><AppIcon name="refresh" :size="14" />刷新</button>
    </template>
  </PageHeader>

  <div v-if="!isAdmin" class="banner warning" role="alert">
    <AppIcon name="shield" :size="16" />审计查询需要 admin 角色；当前角色为 {{ auth.role }}。
  </div>
  <div v-if="!isAdmin" class="card">
    <EmptyState icon="shield" title="无权查看审计" sub="如需审计记录，请联系平台管理员。" />
  </div>

  <template v-else>
    <div class="filter-bar">
      <input v-model="filters.entity_type" class="input" placeholder="entity_type，如 model_version / document" aria-label="实体类型过滤" />
      <input v-model="filters.entity_id" class="input mono" placeholder="entity_id，如 acme-dtz341@3" aria-label="实体 ID 过滤" />
      <input v-model="filters.action" class="input mono" placeholder="action，如 version.publish" aria-label="动作过滤" />
      <button class="btn" type="button" @click="resetFilters">重置</button>
      <span class="muted">本页 {{ records.length }} 条</span>
    </div>
    <div class="search-row" style="margin-bottom: 12px">
      <span class="muted">常用动作：</span>
      <button v-for="action in commonActions" :key="action" class="chip mono" type="button" @click="setAction(action)">{{ action }}</button>
    </div>

    <div v-if="error" class="banner error" role="alert">
      <AppIcon name="alert" :size="16" />{{ error }}
      <button class="btn btn-sm banner-action" @click="load">重试</button>
    </div>

    <div class="card">
      <div v-if="loading" class="loading-block"><div class="skeleton" style="width: 100%" /><div class="skeleton" style="width: 100%" /><div class="skeleton" style="width: 100%" /></div>
      <EmptyState v-else-if="!records.length" icon="activity" title="没有匹配的审计记录" sub="调整过滤条件或等待新的写操作。" />
      <div v-else class="table-wrap">
        <table class="data-table">
          <thead><tr><th>时间</th><th>Actor</th><th>动作</th><th>实体类型</th><th>实体 ID</th><th>详情</th><th /></tr></thead>
          <tbody>
            <tr v-for="record in records" :key="record.id">
              <td class="muted nowrap">{{ formatTime(record.ts) }}</td>
              <td>{{ record.actor }}</td>
              <td class="mono">{{ record.action }}</td>
              <td class="mono">{{ record.entity_type }}</td>
              <td class="mono">{{ record.entity_id }}</td>
              <td class="muted detail-cell">{{ detailSummary(record.detail) }}</td>
              <td class="actions"><button class="btn btn-sm" @click="detailRecord = record">详情</button></td>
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

    <BaseModal :open="Boolean(detailRecord)" :title="detailRecord ? `审计详情 #${detailRecord.id}` : '审计详情'" size="md" @close="detailRecord = null">
      <template v-if="detailRecord">
        <div class="meta-grid" style="margin-bottom: 12px">
          <div class="meta-item"><div class="meta-label">时间</div><div class="meta-value">{{ formatTime(detailRecord.ts) }}</div></div>
          <div class="meta-item"><div class="meta-label">Actor</div><div class="meta-value">{{ detailRecord.actor }}</div></div>
          <div class="meta-item"><div class="meta-label">动作</div><div class="meta-value mono">{{ detailRecord.action }}</div></div>
          <div class="meta-item"><div class="meta-label">实体类型</div><div class="meta-value mono">{{ detailRecord.entity_type }}</div></div>
          <div class="meta-item"><div class="meta-label">实体 ID</div><div class="meta-value mono">{{ detailRecord.entity_id }}</div></div>
        </div>
        <JsonViewer :value="detailRecord.detail" label="detail JSON" max-height="360px" />
      </template>
    </BaseModal>
  </template>
</template>
