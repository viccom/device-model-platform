<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import BaseModal from '@/components/BaseModal.vue'
import { useFormSubmit } from '@/composables/useFormSubmit'
import EmptyState from '@/components/EmptyState.vue'
import PageHeader from '@/components/PageHeader.vue'
import { api } from '@/api'
import type { CreateCategoryPayload, PatchCategoryPayload } from '@/api'
import type { Category, CategoryNode, SemanticTag } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import { useCatalogStore } from '@/stores/catalog'
import { useToastStore } from '@/stores/toast'
import { apiErrorText } from '@/utils/errors'
import { prettyJson, formatTime } from '@/utils/format'

const auth = useAuthStore()
const catalog = useCatalogStore()
const toast = useToastStore()

const loading = ref(true)
const error = ref<string | null>(null)
const query = ref('')
const modalOpen = ref(false)
const editing = ref<Category | null>(null)
const etag = ref<string | null>(null)
const { submitting, error: formError, errors: formErrors, reset: resetFormErrors, run } = useFormSubmit()
const form = reactive({
  category_id: '',
  parent_id: '',
  name: '',
  desc: '',
  semanticTagsText: '[]',
  extensionsText: '{}',
})

const canWrite = computed(() => auth.can('editor'))
const modalTitle = computed(() => (editing.value ? `编辑品类 · ${editing.value.category_id}` : '新建品类'))
const filtered = computed(() => {
  const text = query.value.trim().toLowerCase()
  if (!text) return catalog.categoryOptions
  return catalog.categoryOptions.filter((category) =>
    `${category.category_id} ${category.name} ${category.desc ?? ''}`.toLowerCase().includes(text),
  )
})
const parentOptions = computed(() =>
  catalog.categoryOptions.filter((option) => {
    if (!editing.value) return true
    if (option.category_id === editing.value.category_id) return false
    let current: CategoryNode | undefined = findNode(catalog.categoryTree, option.category_id)
    while (current?.parent_id) {
      if (current.parent_id === editing.value.category_id) return false
      current = findNode(catalog.categoryTree, current.parent_id)
    }
    return true
  }),
)

function findNode(nodes: CategoryNode[], id: string): CategoryNode | undefined {
  for (const node of nodes) {
    if (node.category_id === id) return node
    const nested = findNode(node.children, id)
    if (nested) return nested
  }
  return undefined
}

function modelCount(categoryId: string): number {
  return catalog.models.filter((model) => model.category_id === categoryId).length
}

async function load() {
  loading.value = true
  error.value = null
  try {
    await Promise.all([catalog.loadCategories(true), catalog.loadModels()])
  } catch (err) {
    error.value = apiErrorText(err)
  } finally {
    loading.value = false
  }
}

function resetForm() {
  form.category_id = ''
  form.parent_id = ''
  form.name = ''
  form.desc = ''
  form.semanticTagsText = '[]'
  form.extensionsText = '{}'
  resetFormErrors()
}

function openCreate(parentId = '') {
  editing.value = null
  etag.value = null
  resetForm()
  form.parent_id = parentId
  modalOpen.value = true
}

async function openEdit(category: Category) {
  try {
    const response = await api.categories.get(category.category_id)
    editing.value = response.data
    etag.value = response.etag
    form.category_id = response.data.category_id
    form.parent_id = response.data.parent_id ?? ''
    form.name = response.data.name
    form.desc = response.data.desc ?? ''
    form.semanticTagsText = prettyJson(response.data.semantic_tags)
    form.extensionsText = prettyJson(response.data.extensions)
    resetFormErrors()
    modalOpen.value = true
  } catch (err) {
    toast.error(apiErrorText(err))
  }
}

function parseSemanticTags(): SemanticTag[] | null {
  try {
    const parsed: unknown = JSON.parse(form.semanticTagsText.trim() || '[]')
    if (!Array.isArray(parsed)) {
      formError.value = 'semantic_tags 必须是 JSON 数组'
      return null
    }
    return parsed as SemanticTag[]
  } catch (err) {
    formError.value = `semantic_tags JSON 解析失败：${err instanceof Error ? err.message : String(err)}`
    return null
  }
}

function parseExtensions(): Record<string, unknown> | null {
  try {
    const parsed: unknown = JSON.parse(form.extensionsText.trim() || '{}')
    if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
      formError.value = 'extensions 必须是 JSON 对象'
      return null
    }
    return parsed as Record<string, unknown>
  } catch (err) {
    formError.value = `extensions JSON 解析失败：${err instanceof Error ? err.message : String(err)}`
    return null
  }
}

async function submit() {
  const semanticTags = parseSemanticTags()
  if (!semanticTags) return
  const extensions = parseExtensions()
  if (!extensions) return
  await run(async () => {
    if (editing.value) {
      const payload: PatchCategoryPayload = {
        parent_id: form.parent_id || null,
        name: form.name.trim(),
        desc: form.desc.trim() || null,
        semantic_tags: semanticTags,
        extensions,
      }
      await api.categories.patch(editing.value.category_id, payload, etag.value)
    } else {
      const payload: CreateCategoryPayload = {
        category_id: form.category_id.trim(),
        name: form.name.trim(),
        parent_id: form.parent_id || undefined,
        desc: form.desc.trim() || undefined,
        semantic_tags: semanticTags,
        extensions,
      }
      await api.categories.create(payload)
    }
    toast.success(editing.value ? '品类已保存' : '品类已创建')
    modalOpen.value = false
    await catalog.loadCategories(true)
  })
}

onMounted(() => void load())
</script>

<template>
  <PageHeader title="品类" sub="树形品类与语义点目录；型号必须归属一个品类。">
    <template #actions>
      <button class="btn btn-primary" :disabled="!canWrite" :title="canWrite ? undefined : '需要 editor 或 admin 角色'" @click="openCreate()">
        <AppIcon name="plus" :size="15" />新建品类
      </button>
    </template>
  </PageHeader>

  <div v-if="!canWrite" class="banner info">
    <AppIcon name="lock" :size="16" />当前角色为 viewer：品类目录只读。
  </div>

  <div class="filter-bar">
    <input v-model="query" class="input" style="min-width: 260px" placeholder="搜索 category_id / 名称…" aria-label="搜索品类" />
    <span class="muted">{{ filtered.length }} 个品类</span>
  </div>

  <div v-if="error" class="banner error" role="alert">
    <AppIcon name="alert" :size="16" />{{ error }}
    <button class="btn btn-sm banner-action" @click="load">重试</button>
  </div>

  <div class="card">
    <div v-if="loading" class="loading-block"><div class="skeleton" style="width: 100%" /><div class="skeleton" style="width: 100%" /><div class="skeleton" style="width: 100%" /></div>
    <EmptyState v-else-if="!filtered.length" icon="tag" title="暂无品类" :sub="canWrite ? '新建根品类，或从已有品类继续扩展树。' : '等待编辑人员创建品类。'" />
    <div v-else class="table-wrap">
      <table class="data-table">
        <thead><tr><th>category_id</th><th>名称</th><th>上级</th><th>语义点</th><th class="num">型号数</th><th>更新时间</th><th /></tr></thead>
        <tbody>
          <tr v-for="category in filtered" :key="category.category_id">
            <td class="mono">{{ category.category_id }}</td>
            <td :style="{ paddingLeft: `${12 + category.depth * 18}px` }">
              <span v-if="category.depth" class="muted">└ </span><strong>{{ category.name }}</strong>
              <div v-if="category.desc" class="muted small">{{ category.desc }}</div>
            </td>
            <td class="mono muted">{{ category.parent_id ?? '—' }}</td>
            <td>
              <div v-if="category.semantic_tags.length" class="tag-list">
                <span v-for="tag in category.semantic_tags" :key="tag.semantic_id" class="badge badge-info badge-plain mono">{{ tag.semantic_id }}</span>
              </div>
              <span v-else class="muted">—</span>
            </td>
            <td class="num">{{ modelCount(category.category_id) }}</td>
            <td class="muted nowrap">{{ formatTime(category.updated_at) }}</td>
            <td class="actions">
              <button class="btn btn-sm" :disabled="!canWrite" @click="openCreate(category.category_id)">子品类</button>
              <button class="btn btn-sm" :disabled="!canWrite" @click="openEdit(category)">编辑</button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>

  <BaseModal :open="modalOpen" :title="modalTitle" size="md" @close="modalOpen = false">
    <div v-if="formError" class="banner error" role="alert">{{ formError }}</div>
    <form class="form-grid" @submit.prevent="submit">
      <div class="field">
        <label class="field-label" for="category-id">category_id *</label>
        <input id="category-id" v-model="form.category_id" class="input mono" :disabled="Boolean(editing)" placeholder="如 meter" :aria-invalid="formErrors.category_id ? 'true' : undefined" />
        <div v-if="formErrors.category_id" class="field-error">{{ formErrors.category_id }}</div>
      </div>
      <div class="field">
        <label class="field-label" for="category-parent">上级品类</label>
        <select id="category-parent" v-model="form.parent_id" class="select">
          <option value="">无（根品类）</option>
          <option v-for="option in parentOptions" :key="option.category_id" :value="option.category_id">
            {{ '— '.repeat(option.depth) }}{{ option.name }} ({{ option.category_id }})
          </option>
        </select>
      </div>
      <div class="field span-2">
        <label class="field-label" for="category-name">名称 *</label>
        <input id="category-name" v-model="form.name" class="input" placeholder="如 电表" :aria-invalid="formErrors.name ? 'true' : undefined" />
        <div v-if="formErrors.name" class="field-error">{{ formErrors.name }}</div>
      </div>
      <div class="field span-2">
        <label class="field-label" for="category-desc">描述</label>
        <input id="category-desc" v-model="form.desc" class="input" placeholder="品类范围（可选）" />
      </div>
      <div class="field span-2">
        <label class="field-label" for="category-tags">semantic_tags（JSON 数组）</label>
        <textarea id="category-tags" v-model="form.semanticTagsText" class="textarea" spellcheck="false" />
        <div v-if="formErrors.semantic_tags" class="field-error">{{ formErrors.semantic_tags }}</div>
        <div v-else class="field-hint">每项形如 {"semantic_id":"meter.voltage_a","name":"A 相电压"}。</div>
      </div>
      <div class="field span-2">
        <label class="field-label" for="category-extensions">extensions（x_* JSON 对象）</label>
        <textarea id="category-extensions" v-model="form.extensionsText" class="textarea" style="min-height: 90px" spellcheck="false" />
        <div class="field-hint">键必须以 x_ 开头，例如 {"x_icon":"meter"}。</div>
      </div>
    </form>
    <template #footer>
      <button class="btn" type="button" :disabled="submitting" @click="modalOpen = false">取消</button>
      <button class="btn btn-primary" type="button" :disabled="submitting" @click="submit">{{ submitting ? '保存中…' : editing ? '保存' : '创建' }}</button>
    </template>
  </BaseModal>
</template>
