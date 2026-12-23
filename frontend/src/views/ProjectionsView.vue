<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import BaseModal from '@/components/BaseModal.vue'
import BundlePreview from '@/components/BundlePreview.vue'
import EmptyState from '@/components/EmptyState.vue'
import PageHeader from '@/components/PageHeader.vue'
import StatusBadge from '@/components/StatusBadge.vue'
import { api } from '@/api'
import type { CreateProjectionPayload, PatchProjectionPayload } from '@/api'
import type { Projection } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import { projectionKey, useCatalogStore } from '@/stores/catalog'
import { useToastStore } from '@/stores/toast'
import { useUiStore } from '@/stores/ui'
import { apiErrorText, fieldErrorMap } from '@/utils/errors'
import { formatTime, prettyJson } from '@/utils/format'
import { defaultProjectionRules, summarizeProjectionRules } from '@/utils/rules'

const auth = useAuthStore()
const catalog = useCatalogStore()
const toast = useToastStore()
const ui = useUiStore()

const loading = ref(true)
const error = ref<string | null>(null)
const selectedKey = ref('')
const previewProjection = ref('')
const previewModel = ref('')
const modalOpen = ref(false)
const editing = ref<Projection | null>(null)
const etag = ref<string | null>(null)
const submitting = ref(false)
const formError = ref<string | null>(null)
const formErrors = ref<Record<string, string>>({})
const form = reactive({ name: '', version: 1, output_schema: 1, rulesText: '' })

const canWrite = computed(() => auth.can('editor'))
const canPublish = computed(() => auth.can('admin'))
const projections = computed(() => catalog.projections)
const publishedProjections = computed(() => catalog.publishedProjections)
const previewModels = computed(() => previewModel.value || undefined)
const modalTitle = computed(() =>
  editing.value ? `编辑投影 · ${editing.value.name}@${editing.value.version}` : '新建投影',
)

function resetForm() {
  form.name = ''
  form.version = 1
  form.output_schema = 1
  form.rulesText = prettyJson(defaultProjectionRules())
  formError.value = null
  formErrors.value = {}
}

function syncSelections() {
  if (!projections.value.some((projection) => projectionKey(projection) === selectedKey.value)) {
    const first = projections.value[0]
    selectedKey.value = first ? projectionKey(first) : ''
  }
  if (!publishedProjections.value.some((projection) => projectionKey(projection) === previewProjection.value)) {
    const firstPublished = publishedProjections.value[0]
    previewProjection.value = firstPublished ? projectionKey(firstPublished) : ''
  }
}

async function load() {
  loading.value = true
  error.value = null
  try {
    await Promise.all([catalog.loadProjections(true), catalog.loadModels()])
    syncSelections()
  } catch (err) {
    error.value = apiErrorText(err)
  } finally {
    loading.value = false
  }
}

function selectProjection(projection: Projection) {
  selectedKey.value = projectionKey(projection)
  if (projection.status === 'published') previewProjection.value = projectionKey(projection)
}

function openCreate() {
  editing.value = null
  etag.value = null
  resetForm()
  modalOpen.value = true
}

async function openEdit(projection: Projection) {
  try {
    const response = await api.projections.get(projection.name, projection.version)
    editing.value = response.data
    etag.value = response.etag
    form.name = response.data.name
    form.version = response.data.version
    form.output_schema = response.data.output_schema
    form.rulesText = prettyJson(response.data.rules)
    formError.value = null
    formErrors.value = {}
    modalOpen.value = true
  } catch (err) {
    toast.error(apiErrorText(err))
  }
}

function parseRules(): unknown | null {
  try {
    const parsed: unknown = JSON.parse(form.rulesText)
    if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
      formError.value = 'rules 必须是 JSON 对象'
      return null
    }
    return parsed
  } catch (err) {
    formError.value = `rules JSON 解析失败：${err instanceof Error ? err.message : String(err)}`
    return null
  }
}

async function submit() {
  if (submitting.value) return
  formError.value = null
  formErrors.value = {}
  const rules = parseRules()
  if (rules == null) return
  submitting.value = true
  try {
    let saved: Projection
    if (editing.value) {
      const payload: PatchProjectionPayload = {
        output_schema: Number(form.output_schema),
        rules,
      }
      const response = await api.projections.patch(
        editing.value.name,
        editing.value.version,
        payload,
        etag.value,
      )
      saved = response.data
    } else {
      const payload: CreateProjectionPayload = {
        name: form.name.trim(),
        version: Number(form.version),
        output_schema: Number(form.output_schema),
        rules,
      }
      const response = await api.projections.create(payload)
      saved = response.data
    }
    toast.success(editing.value ? '投影已保存' : '投影已创建')
    modalOpen.value = false
    await catalog.loadProjections(true)
    syncSelections()
    selectedKey.value = projectionKey(saved)
    if (saved.status === 'published') previewProjection.value = projectionKey(saved)
  } catch (err) {
    formErrors.value = fieldErrorMap(err)
    formError.value = apiErrorText(err)
  } finally {
    submitting.value = false
  }
}

async function publishProjection(projection: Projection) {
  const confirmed = await ui.confirm({
    title: '发布投影',
    message: `发布 ${projectionKey(projection)} 后规则冻结并生成 content_hash，供消费方编译 bundle。`,
    confirmText: '发布',
  })
  if (!confirmed) return
  try {
    await api.projections.publish(projection.name, projection.version)
    toast.success('投影已发布')
    await catalog.loadProjections(true)
    syncSelections()
    previewProjection.value = projectionKey(projection)
  } catch (err) {
    toast.error(apiErrorText(err))
  }
}

async function deleteProjection(projection: Projection) {
  const confirmed = await ui.confirm({
    title: '删除草稿投影',
    message: `确定删除 ${projectionKey(projection)}？此操作不可撤销。`,
    confirmText: '删除',
    danger: true,
  })
  if (!confirmed) return
  try {
    const latest = await api.projections.get(projection.name, projection.version)
    await api.projections.delete(projection.name, projection.version, latest.etag)
    toast.success('投影已删除')
    await catalog.loadProjections(true)
    syncSelections()
  } catch (err) {
    toast.error(apiErrorText(err))
  }
}

onMounted(() => void load())
</script>

<template>
  <PageHeader title="投影" sub="命名投影决定消费方拿到哪些字段；同一模型版本 + 投影必须逐字节确定。">
    <template #actions>
      <button class="btn btn-primary" :disabled="!canWrite" :title="canWrite ? undefined : '需要 editor 或 admin 角色'" @click="openCreate">
        <AppIcon name="plus" :size="15" />新建投影
      </button>
    </template>
  </PageHeader>

  <div v-if="!canWrite" class="banner info">
    <AppIcon name="lock" :size="16" />当前角色为 viewer：投影列表与 Bundle 预览只读。
  </div>
  <div v-if="error" class="banner error" role="alert">
    <AppIcon name="alert" :size="16" />{{ error }}
    <button class="btn btn-sm banner-action" @click="load">重试</button>
  </div>

  <div v-if="loading" class="grid-2">
    <div class="stack"><div v-for="index in 3" :key="index" class="card card-body"><div class="skeleton" style="width: 40%" /><div class="skeleton" style="width: 86%; margin-top: 12px" /></div></div>
    <div class="card card-body"><div class="skeleton" style="width: 36%" /><div class="skeleton" style="width: 100%; height: 220px; margin-top: 12px" /></div>
  </div>
  <div v-else class="grid-2">
    <div class="stack">
      <div v-if="!projections.length" class="card">
        <EmptyState icon="layers" title="暂无投影" :sub="canWrite ? '新建命名投影并发布后，即可编译 bundle。' : '等待编辑人员创建投影。'" />
      </div>
      <div
        v-for="projection in projections"
        :key="projectionKey(projection)"
        class="card projection-card"
        :class="{ selected: selectedKey === projectionKey(projection) }"
        @click="selectProjection(projection)"
      >
        <div class="card-header">
          <div>
            <div class="card-title mono">{{ projectionKey(projection) }}</div>
            <div class="card-sub">output_schema {{ projection.output_schema }} · 更新 {{ formatTime(projection.updated_at) }}</div>
          </div>
          <div class="card-actions">
            <StatusBadge :status="projection.status" />
            <button
              v-if="projection.status === 'draft'"
              class="btn btn-sm"
              :disabled="!canWrite"
              @click.stop="openEdit(projection)"
            >编辑</button>
            <button
              v-if="projection.status === 'draft'"
              class="btn btn-sm btn-primary"
              :disabled="!canPublish"
              :title="canPublish ? undefined : '需要 admin 角色'"
              @click.stop="publishProjection(projection)"
            >发布</button>
            <button
              v-if="projection.status === 'draft'"
              class="btn btn-sm btn-danger"
              :disabled="!canWrite"
              @click.stop="deleteProjection(projection)"
            >删除</button>
          </div>
        </div>
        <div class="card-body">
          <div class="mono muted small">{{ summarizeProjectionRules(projection.rules) }}</div>
          <div v-if="projection.content_hash" class="muted small" style="margin-top: 8px">
            content_hash <span class="mono">{{ projection.content_hash.slice(0, 23) }}…</span>
          </div>
        </div>
      </div>
    </div>

    <div>
      <div v-if="!publishedProjections.length" class="card">
        <EmptyState icon="layers" title="没有已发布投影" sub="发布投影后可在此按真实 API 预览 bundle。" />
      </div>
      <BundlePreview v-else :projection="previewProjection" :models="previewModels" title="Bundle 预览">
        <template #controls>
          <select v-model="previewProjection" class="select" aria-label="预览投影">
            <option v-for="projection in publishedProjections" :key="projectionKey(projection)" :value="projectionKey(projection)">
              {{ projectionKey(projection) }}
            </option>
          </select>
          <select v-model="previewModel" class="select" aria-label="预览型号">
            <option value="">全部启用型号</option>
            <option v-for="model in catalog.models" :key="model.model_code" :value="model.model_code">
              {{ model.model_code }}
            </option>
          </select>
        </template>
      </BundlePreview>
    </div>
  </div>

  <BaseModal :open="modalOpen" :title="modalTitle" size="lg" @close="modalOpen = false">
    <div v-if="formError" class="banner error" role="alert">{{ formError }}</div>
    <form class="form-grid" @submit.prevent="submit">
      <div class="field">
        <label class="field-label" for="projection-name">name *</label>
        <input id="projection-name" v-model="form.name" class="input mono" :disabled="Boolean(editing)" placeholder="如 rs-iot-edge" :aria-invalid="formErrors.name ? 'true' : undefined" />
        <div v-if="formErrors.name" class="field-error">{{ formErrors.name }}</div>
      </div>
      <div class="field">
        <label class="field-label" for="projection-version">version *</label>
        <input id="projection-version" v-model.number="form.version" class="input mono" type="number" min="1" :disabled="Boolean(editing)" />
      </div>
      <div class="field">
        <label class="field-label" for="projection-schema">output_schema *</label>
        <input id="projection-schema" v-model.number="form.output_schema" class="input mono" type="number" min="1" />
        <div v-if="formErrors.output_schema" class="field-error">{{ formErrors.output_schema }}</div>
      </div>
      <div class="field span-2">
        <label class="field-label" for="projection-rules">rules（JSON 对象）</label>
        <textarea id="projection-rules" v-model="form.rulesText" class="textarea" style="min-height: 280px" spellcheck="false" />
        <div v-if="formErrors.rules" class="field-error">{{ formErrors.rules }}</div>
        <div v-else class="field-hint">支持 {"include":{...}} 包装或平铺形式；tags / comm_profiles 可为 "all" 或选择器数组。</div>
      </div>
    </form>
    <template #footer>
      <button class="btn" type="button" :disabled="submitting" @click="modalOpen = false">取消</button>
      <button class="btn btn-primary" type="button" :disabled="submitting" @click="submit">{{ submitting ? '保存中…' : editing ? '保存' : '创建' }}</button>
    </template>
  </BaseModal>
</template>
