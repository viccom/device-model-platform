<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import BaseModal from './BaseModal.vue'
import IdentifierRows from './IdentifierRows.vue'
import { useFormSubmit } from '@/composables/useFormSubmit'
import { api } from '@/api'
import type { CreateModelPayload, PatchModelPayload } from '@/api'
import type { DeviceModel, ModelIdentifier } from '@/api/types'
import { useCatalogStore } from '@/stores/catalog'
import { useToastStore } from '@/stores/toast'
import { prettyJson, splitList } from '@/utils/format'
import { apiErrorText } from '@/utils/errors'

const props = defineProps<{ open: boolean; model?: DeviceModel | null }>()
const emit = defineEmits<{ close: []; saved: [model: DeviceModel] }>()

const catalog = useCatalogStore()
const toast = useToastStore()

const form = reactive({
  model_code: '',
  vendor_id: '',
  category_id: '',
  model_no: '',
  name: '',
  desc: '',
  aliases: '',
  oem_equivalents: '',
  extensionsText: '{}',
  status: 'active' as 'active' | 'deprecated',
})
const identifiers = ref<ModelIdentifier[]>([])
const etag = ref<string | null>(null)
const loading = ref(false)
const { submitting, error, errors, reset: resetFormErrors, run } = useFormSubmit()

const editing = computed(() => Boolean(props.model))
const title = computed(() => (editing.value ? `编辑型号 · ${props.model?.model_code}` : '新建型号'))

function fill(model: DeviceModel) {
  form.model_code = model.model_code
  form.vendor_id = model.vendor_id
  form.category_id = model.category_id
  form.model_no = model.model_no
  form.name = model.name ?? ''
  form.desc = model.desc ?? ''
  form.aliases = model.aliases.join(', ')
  form.oem_equivalents = model.oem_equivalents.join(', ')
  form.extensionsText = prettyJson(model.extensions)
  form.status = model.status
  identifiers.value = model.identifiers.map((item) => ({ ...item }))
}

function reset() {
  form.model_code = ''
  form.vendor_id = ''
  form.category_id = ''
  form.model_no = ''
  form.name = ''
  form.desc = ''
  form.aliases = ''
  form.oem_equivalents = ''
  form.extensionsText = '{}'
  form.status = 'active'
  identifiers.value = []
  etag.value = null
  resetFormErrors()
  if (props.model) fill(props.model)
}

async function init() {
  reset()
  loading.value = true
  try {
    await Promise.all([catalog.loadVendors(), catalog.loadCategories()])
    if (props.model) {
      const response = await api.models.get(props.model.model_code)
      fill(response.data)
      etag.value = response.etag
    } else {
      form.vendor_id = catalog.vendors[0]?.vendor_id ?? ''
      form.category_id = catalog.categoryOptions[0]?.category_id ?? ''
    }
  } catch (err) {
    error.value = apiErrorText(err)
  } finally {
    loading.value = false
  }
}

function cleanedIdentifiers(): ModelIdentifier[] {
  return identifiers.value
    .filter((item) => item.issuer.trim() || item.value.trim())
    .map((item) => ({
      scheme: item.scheme,
      issuer: item.issuer.trim(),
      value: item.value.trim(),
      note: item.note?.trim() || null,
    }))
}

function parseExtensions(): Record<string, unknown> | null {
  try {
    const parsed: unknown = JSON.parse(form.extensionsText.trim() || '{}')
    if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
      error.value = 'extensions 必须是 JSON 对象'
      return null
    }
    return parsed as Record<string, unknown>
  } catch (err) {
    error.value = `extensions JSON 解析失败：${err instanceof Error ? err.message : String(err)}`
    return null
  }
}

async function submit() {
  if (loading.value) return
  const extensions = parseExtensions()
  if (!extensions) return
  await run(async () => {
    let saved: DeviceModel
    if (props.model) {
      const payload: PatchModelPayload = {
        vendor_id: form.vendor_id,
        category_id: form.category_id,
        model_no: form.model_no.trim(),
        name: form.name.trim() || null,
        desc: form.desc.trim() || null,
        identifiers: cleanedIdentifiers(),
        aliases: splitList(form.aliases),
        oem_equivalents: splitList(form.oem_equivalents),
        status: form.status,
        extensions,
      }
      const response = await api.models.patch(props.model.model_code, payload, etag.value)
      saved = response.data
    } else {
      const payload: CreateModelPayload = {
        model_code: form.model_code.trim(),
        vendor_id: form.vendor_id,
        category_id: form.category_id,
        model_no: form.model_no.trim(),
        name: form.name.trim() || undefined,
        desc: form.desc.trim() || undefined,
        identifiers: cleanedIdentifiers(),
        aliases: splitList(form.aliases),
        oem_equivalents: splitList(form.oem_equivalents),
        extensions,
      }
      const response = await api.models.create(payload)
      saved = response.data
    }
    await catalog.loadModels(true)
    toast.success(editing.value ? '型号已保存' : '型号已创建')
    emit('saved', saved)
    emit('close')
  })
}

watch(
  () => props.open,
  (open) => {
    if (open) void init()
  },
  { immediate: true },
)
</script>

<template>
  <BaseModal :open="open" :title="title" size="lg" @close="emit('close')">
    <div v-if="error" class="banner error" role="alert">{{ error }}</div>
    <div v-if="loading" class="loading-block">
      <div class="skeleton" style="width: 36%" />
      <div class="skeleton" style="width: 76%" />
      <div class="skeleton" style="width: 58%" />
    </div>
    <form v-else class="form-grid" @submit.prevent="submit">
      <div class="field">
        <label class="field-label" for="model-code">model_code *</label>
        <input
          id="model-code"
          v-model="form.model_code"
          class="input mono"
          :disabled="editing"
          placeholder="如 acme-dtz341"
          :aria-invalid="errors.model_code ? 'true' : undefined"
        />
        <div v-if="errors.model_code" class="field-error">{{ errors.model_code }}</div>
        <div v-else class="field-hint">全局唯一、不可变；小写 slug，仅字母数字与连字符</div>
      </div>
      <div class="field">
        <label class="field-label" for="model-no">model_no *</label>
        <input
          id="model-no"
          v-model="form.model_no"
          class="input mono"
          placeholder="如 DTZ341"
          :aria-invalid="errors.model_no ? 'true' : undefined"
        />
        <div v-if="errors.model_no" class="field-error">{{ errors.model_no }}</div>
      </div>
      <div class="field">
        <label class="field-label" for="model-vendor">厂商 *</label>
        <select id="model-vendor" v-model="form.vendor_id" class="select" :aria-invalid="errors.vendor_id ? 'true' : undefined">
          <option value="" disabled>请选择厂商</option>
          <option v-for="vendor in catalog.vendors" :key="vendor.vendor_id" :value="vendor.vendor_id">
            {{ vendor.name }} ({{ vendor.vendor_id }})
          </option>
        </select>
        <div v-if="errors.vendor_id" class="field-error">{{ errors.vendor_id }}</div>
      </div>
      <div class="field">
        <label class="field-label" for="model-category">品类 *</label>
        <select id="model-category" v-model="form.category_id" class="select" :aria-invalid="errors.category_id ? 'true' : undefined">
          <option value="" disabled>请选择品类</option>
          <option v-for="category in catalog.categoryOptions" :key="category.category_id" :value="category.category_id">
            {{ '— '.repeat(category.depth) }}{{ category.name }} ({{ category.category_id }})
          </option>
        </select>
        <div v-if="errors.category_id" class="field-error">{{ errors.category_id }}</div>
      </div>
      <div class="field">
        <label class="field-label" for="model-name">名称</label>
        <input id="model-name" v-model="form.name" class="input" placeholder="展示名，如 三相多功能电表" />
      </div>
      <div v-if="editing" class="field">
        <label class="field-label" for="model-status">状态</label>
        <select id="model-status" v-model="form.status" class="select">
          <option value="active">启用</option>
          <option value="deprecated">弃用</option>
        </select>
      </div>
      <div class="field span-2">
        <label class="field-label" for="model-desc">描述</label>
        <input id="model-desc" v-model="form.desc" class="input" placeholder="用途、关键规格等（可选）" />
      </div>
      <div class="field">
        <label class="field-label" for="model-aliases">别名</label>
        <input id="model-aliases" v-model="form.aliases" class="input" placeholder="逗号分隔，如 DTZ-341, DTZ341" />
      </div>
      <div class="field">
        <label class="field-label" for="model-oem">OEM 等价</label>
        <input id="model-oem" v-model="form.oem_equivalents" class="input mono" placeholder="逗号分隔的 model_code" />
      </div>
      <div class="field span-2">
        <label class="field-label" for="model-extensions">extensions（x_* JSON 对象）</label>
        <textarea id="model-extensions" v-model="form.extensionsText" class="textarea" style="min-height: 90px" spellcheck="false" />
        <div class="field-hint">键必须以 x_ 开头，例如 {"x_scale":0.1}。</div>
      </div>
      <div class="field span-2">
        <div class="field-label">候选键（identifiers）</div>
        <IdentifierRows v-model="identifiers" :disabled="submitting" />
        <div v-if="errors.identifiers" class="field-error">{{ errors.identifiers }}</div>
      </div>
    </form>
    <template #footer>
      <button class="btn" type="button" :disabled="submitting" @click="emit('close')">取消</button>
      <button class="btn btn-primary" type="button" :disabled="loading || submitting" @click="submit">
        {{ submitting ? '保存中…' : editing ? '保存' : '创建' }}
      </button>
    </template>
  </BaseModal>
</template>
