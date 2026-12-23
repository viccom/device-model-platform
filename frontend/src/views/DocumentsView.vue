<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref, watch } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import DocumentLink from '@/components/DocumentLink.vue'
import DocumentFormModal from '@/components/DocumentFormModal.vue'
import EmptyState from '@/components/EmptyState.vue'
import PageHeader from '@/components/PageHeader.vue'
import { api } from '@/api'
import type { Document, DocumentOwnerType, DocumentType } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import { useToastStore } from '@/stores/toast'
import { useUiStore } from '@/stores/ui'
import { apiErrorText } from '@/utils/errors'
import { documentTypeLabel, ownerTypeLabel, shortHash } from '@/utils/format'
import { fetchPageWithBackoff } from '@/utils/pagination'

const auth = useAuthStore()
const toast = useToastStore()
const ui = useUiStore()

const documents = ref<Document[]>([])
const loading = ref(true)
const error = ref<string | null>(null)
const limit = ref(50)
const offset = ref(0)
const modalOpen = ref(false)
const editingDocument = ref<Document | null>(null)
const filters = reactive({ owner_type: '', owner_id: '', doc_type: '' })
let requestSeq = 0
let debounceTimer: number | undefined

const canWrite = computed(() => auth.can('editor'))
const pageNumber = computed(() => Math.floor(offset.value / limit.value) + 1)
const hasNext = computed(() => documents.value.length === limit.value)

async function load() {
  const seq = ++requestSeq
  loading.value = true
  error.value = null
  try {
    const page = await fetchPageWithBackoff(
      async (offset) =>
        (
          await api.documents.list({
            owner_type: (filters.owner_type || undefined) as DocumentOwnerType | undefined,
            owner_id: filters.owner_id.trim() || undefined,
            doc_type: (filters.doc_type || undefined) as DocumentType | undefined,
            limit: limit.value,
            offset,
          })
        ).data,
      offset.value,
      limit.value,
    )
    if (seq !== requestSeq) return
    documents.value = page.items
    limit.value = page.limit
    offset.value = page.offset
  } catch (err) {
    if (seq !== requestSeq) return
    error.value = apiErrorText(err)
  } finally {
    if (seq === requestSeq) loading.value = false
  }
}

function openCreate() {
  editingDocument.value = null
  modalOpen.value = true
}

function openEdit(document: Document) {
  editingDocument.value = document
  modalOpen.value = true
}

async function onSaved() {
  await load()
}

async function remove(document: Document) {
  const confirmed = await ui.confirm({
    title: '删除资料引用',
    message: `确定删除「${document.title}」（${document.doc_id}）？平台只删除这条外链记录，不删除外部文件。`,
    confirmText: '删除',
    danger: true,
  })
  if (!confirmed) return
  try {
    const latest = await api.documents.get(document.doc_id)
    await api.documents.delete(document.doc_id, latest.etag)
    toast.success('资料引用已删除')
    await load()
  } catch (err) {
    toast.error(apiErrorText(err))
  }
}

function resetFilters() {
  filters.owner_type = ''
  filters.owner_id = ''
  filters.doc_type = ''
  offset.value = 0
}

function changePage(delta: number) {
  const next = offset.value + delta * limit.value
  if (next < 0) return
  offset.value = next
  void load()
}

watch(
  () => [filters.owner_type, filters.owner_id, filters.doc_type],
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
  <PageHeader title="资料" sub="外部资料引用：说明书、接线图、协议文档、认证；平台不托管文件本体。">
    <template #actions>
      <button class="btn btn-primary" :disabled="!canWrite" :title="canWrite ? undefined : '需要 editor 或 admin 角色'" @click="openCreate">
        <AppIcon name="plus" :size="15" />登记资料
      </button>
    </template>
  </PageHeader>

  <div v-if="!canWrite" class="banner info">
    <AppIcon name="lock" :size="16" />当前角色为 viewer：资料引用只读。
  </div>

  <div class="filter-bar">
    <select v-model="filters.owner_type" class="select" aria-label="归属类型筛选">
      <option value="">全部归属</option>
      <option value="vendor">厂商</option>
      <option value="model">型号</option>
      <option value="version">版本</option>
    </select>
    <input v-model="filters.owner_id" class="input" placeholder="owner_id（如 acme-dtz341）" aria-label="归属对象筛选" />
    <select v-model="filters.doc_type" class="select" aria-label="资料类型筛选">
      <option value="">全部类型</option>
      <option value="datasheet">数据手册</option>
      <option value="manual">用户手册</option>
      <option value="wiring">接线图</option>
      <option value="protocol">协议文档</option>
      <option value="certificate">认证证书</option>
      <option value="other">其他</option>
    </select>
    <button class="btn" type="button" @click="resetFilters">重置</button>
    <span class="muted">本页 {{ documents.length }} 条</span>
  </div>

  <div v-if="error" class="banner error" role="alert">
    <AppIcon name="alert" :size="16" />{{ error }}
    <button class="btn btn-sm banner-action" @click="load">重试</button>
  </div>

  <div class="card">
    <div v-if="loading" class="loading-block"><div class="skeleton" style="width: 100%" /><div class="skeleton" style="width: 100%" /><div class="skeleton" style="width: 100%" /></div>
    <EmptyState v-else-if="!documents.length" icon="file" title="暂无资料引用" :sub="canWrite ? '登记说明书、接线图或协议文档外链。' : '调整筛选条件后重试。'" />
    <div v-else class="table-wrap">
      <table class="data-table">
        <thead><tr><th>doc_id</th><th>标题</th><th>类型</th><th>owner</th><th>版本</th><th>语言</th><th>URI</th><th>checksum</th><th /></tr></thead>
        <tbody>
          <tr v-for="document in documents" :key="document.doc_id">
            <td class="mono">{{ document.doc_id }}</td>
            <td><strong>{{ document.title }}</strong></td>
            <td>{{ documentTypeLabel(document.doc_type) }}</td>
            <td class="mono">{{ ownerTypeLabel(document.owner_type) }}:{{ document.owner_id }}</td>
            <td class="mono">{{ document.version ?? '—' }}</td>
            <td>{{ document.lang ?? '—' }}</td>
            <td class="url-cell"><DocumentLink :uri="document.uri" /></td>
            <td class="mono muted" :title="document.checksum ?? ''">{{ shortHash(document.checksum) }}</td>
            <td class="actions">
              <button class="btn btn-sm" :disabled="!canWrite" @click="openEdit(document)">编辑</button>
              <button class="btn btn-sm btn-danger" :disabled="!canWrite" @click="remove(document)">删除</button>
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

  <DocumentFormModal
    :open="modalOpen"
    :editing="editingDocument"
    @close="modalOpen = false"
    @saved="onSaved"
  />
</template>
