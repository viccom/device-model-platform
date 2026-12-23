<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref, watch } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import BaseModal from '@/components/BaseModal.vue'
import { useFormSubmit } from '@/composables/useFormSubmit'
import EmptyState from '@/components/EmptyState.vue'
import PageHeader from '@/components/PageHeader.vue'
import { api } from '@/api'
import type { CreateVendorPayload, PatchVendorPayload } from '@/api'
import type { Vendor } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import { useCatalogStore } from '@/stores/catalog'
import { useToastStore } from '@/stores/toast'
import { apiErrorText } from '@/utils/errors'
import { formatTime, prettyJson, splitList } from '@/utils/format'

const auth = useAuthStore()
const catalog = useCatalogStore()
const toast = useToastStore()

const vendors = ref<Vendor[]>([])
const loading = ref(true)
const error = ref<string | null>(null)
const query = ref('')
const modalOpen = ref(false)
const editing = ref<Vendor | null>(null)
const etag = ref<string | null>(null)
const { submitting, error: formError, errors: formErrors, reset: resetFormErrors, run } = useFormSubmit()
const form = reactive({ vendor_id: '', name: '', desc: '', aliases: '', extensionsText: '{}' })
let requestSeq = 0
let debounceTimer: number | undefined

const canWrite = computed(() => auth.can('editor'))
const modalTitle = computed(() => (editing.value ? `编辑厂商 · ${editing.value.vendor_id}` : '新建厂商'))

function modelCount(vendorId: string): number {
  return catalog.models.filter((model) => model.vendor_id === vendorId).length
}

async function load() {
  const seq = ++requestSeq
  loading.value = true
  error.value = null
  try {
    const response = await api.vendors.list({ q: query.value.trim() || undefined, limit: 200 })
    if (seq !== requestSeq) return
    vendors.value = response.data.items
  } catch (err) {
    if (seq !== requestSeq) return
    error.value = apiErrorText(err)
  } finally {
    if (seq === requestSeq) loading.value = false
  }
}

function openCreate() {
  editing.value = null
  etag.value = null
  form.vendor_id = ''
  form.name = ''
  form.desc = ''
  form.aliases = ''
  form.extensionsText = '{}'
  resetFormErrors()
  modalOpen.value = true
}

async function openEdit(vendor: Vendor) {
  try {
    const response = await api.vendors.get(vendor.vendor_id)
    editing.value = response.data
    etag.value = response.etag
    form.vendor_id = response.data.vendor_id
    form.name = response.data.name
    form.desc = response.data.desc ?? ''
    form.aliases = response.data.aliases.join(', ')
    form.extensionsText = prettyJson(response.data.extensions)
    resetFormErrors()
    modalOpen.value = true
  } catch (err) {
    toast.error(apiErrorText(err))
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
  const extensions = parseExtensions()
  if (!extensions) return
  await run(async () => {
    if (editing.value) {
      const payload: PatchVendorPayload = {
        name: form.name.trim(),
        aliases: splitList(form.aliases),
        desc: form.desc.trim() || null,
        extensions,
      }
      await api.vendors.patch(editing.value.vendor_id, payload, etag.value)
    } else {
      const payload: CreateVendorPayload = {
        vendor_id: form.vendor_id.trim(),
        name: form.name.trim(),
        aliases: splitList(form.aliases),
        desc: form.desc.trim() || undefined,
        extensions,
      }
      await api.vendors.create(payload)
    }
    toast.success(editing.value ? '厂商已保存' : '厂商已创建')
    modalOpen.value = false
    await Promise.all([load(), catalog.loadVendors(true)])
  })
}

watch(query, () => {
  window.clearTimeout(debounceTimer)
  debounceTimer = window.setTimeout(() => void load(), 250)
})

onMounted(() => {
  void catalog.loadModels()
  void load()
})
onUnmounted(() => window.clearTimeout(debounceTimer))
</script>

<template>
  <PageHeader title="厂商" sub="厂商主数据与别名；型号库引用的厂商必须已登记。">
    <template #actions>
      <button class="btn btn-primary" :disabled="!canWrite" :title="canWrite ? undefined : '需要 editor 或 admin 角色'" @click="openCreate">
        <AppIcon name="plus" :size="15" />新建厂商
      </button>
    </template>
  </PageHeader>

  <div v-if="!canWrite" class="banner info">
    <AppIcon name="lock" :size="16" />当前角色为 viewer：厂商主数据只读。
  </div>

  <div class="filter-bar">
    <input v-model="query" class="input" style="min-width: 260px" placeholder="搜索 vendor_id / 名称 / 别名…" aria-label="搜索厂商" />
    <span class="muted">{{ vendors.length }} 家厂商</span>
  </div>

  <div v-if="error" class="banner error" role="alert">
    <AppIcon name="alert" :size="16" />{{ error }}
    <button class="btn btn-sm banner-action" @click="load">重试</button>
  </div>

  <div class="card">
    <div v-if="loading" class="loading-block"><div class="skeleton" style="width: 100%" /><div class="skeleton" style="width: 100%" /><div class="skeleton" style="width: 100%" /></div>
    <EmptyState v-else-if="!vendors.length" icon="vendor" title="暂无厂商" :sub="canWrite ? '新建第一个厂商后即可创建型号。' : '等待编辑人员创建厂商。'" />
    <div v-else class="table-wrap">
      <table class="data-table">
        <thead><tr><th>vendor_id</th><th>名称</th><th>描述</th><th>别名</th><th class="num">型号数</th><th>更新时间</th><th /></tr></thead>
        <tbody>
          <tr v-for="vendor in vendors" :key="vendor.vendor_id">
            <td class="mono">{{ vendor.vendor_id }}</td>
            <td><strong>{{ vendor.name }}</strong></td>
            <td class="muted">{{ vendor.desc ?? '—' }}</td>
            <td class="muted">{{ vendor.aliases.join(', ') || '—' }}</td>
            <td class="num">{{ modelCount(vendor.vendor_id) }}</td>
            <td class="muted nowrap">{{ formatTime(vendor.updated_at) }}</td>
            <td class="actions">
              <button class="btn btn-sm" :disabled="!canWrite" @click="openEdit(vendor)">编辑</button>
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
        <label class="field-label" for="vendor-id">vendor_id *</label>
        <input id="vendor-id" v-model="form.vendor_id" class="input mono" :disabled="Boolean(editing)" placeholder="如 acme" :aria-invalid="formErrors.vendor_id ? 'true' : undefined" />
        <div v-if="formErrors.vendor_id" class="field-error">{{ formErrors.vendor_id }}</div>
        <div v-else class="field-hint">小写 slug，创建后不可修改</div>
      </div>
      <div class="field">
        <label class="field-label" for="vendor-name">名称 *</label>
        <input id="vendor-name" v-model="form.name" class="input" placeholder="如 ACME Electric" :aria-invalid="formErrors.name ? 'true' : undefined" />
        <div v-if="formErrors.name" class="field-error">{{ formErrors.name }}</div>
      </div>
      <div class="field span-2">
        <label class="field-label" for="vendor-desc">描述</label>
        <input id="vendor-desc" v-model="form.desc" class="input" placeholder="主营业务、产品范围等（可选）" />
      </div>
      <div class="field span-2">
        <label class="field-label" for="vendor-aliases">别名</label>
        <input id="vendor-aliases" v-model="form.aliases" class="input" placeholder="逗号分隔，如 ACME, ACME 电气" />
      </div>
      <div class="field span-2">
        <label class="field-label" for="vendor-extensions">extensions（x_* JSON 对象）</label>
        <textarea id="vendor-extensions" v-model="form.extensionsText" class="textarea" style="min-height: 90px" spellcheck="false" />
        <div class="field-hint">键必须以 x_ 开头，例如 {"x_region":"cn"}。</div>
      </div>
    </form>
    <template #footer>
      <button class="btn" type="button" :disabled="submitting" @click="modalOpen = false">取消</button>
      <button class="btn btn-primary" type="button" :disabled="submitting" @click="submit">{{ submitting ? '保存中…' : editing ? '保存' : '创建' }}</button>
    </template>
  </BaseModal>
</template>
