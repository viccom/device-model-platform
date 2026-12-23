<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import BaseModal from './BaseModal.vue'
import { api } from '@/api'
import type { CreateDocumentPayload, PatchDocumentPayload } from '@/api'
import type { Document, DocumentOwnerType, DocumentType } from '@/api/types'
import { useToastStore } from '@/stores/toast'
import { apiErrorText, fieldErrorMap } from '@/utils/errors'

const props = defineProps<{
  open: boolean
  editing?: Document | null
  defaultOwner?: { owner_type: DocumentOwnerType; owner_id: string } | null
}>()
const emit = defineEmits<{ close: []; saved: [document: Document] }>()

const toast = useToastStore()
const form = reactive({
  doc_id: '',
  owner_type: 'model' as DocumentOwnerType,
  owner_id: '',
  doc_type: 'manual' as DocumentType,
  title: '',
  version: '',
  lang: 'zh-CN',
  uri: '',
  checksum: '',
  notes: '',
})
const etag = ref<string | null>(null)
const loading = ref(false)
const submitting = ref(false)
const error = ref<string | null>(null)
const errors = ref<Record<string, string>>({})

const editingMode = computed(() => Boolean(props.editing))
const title = computed(() => (editingMode.value ? '编辑资料引用' : '登记资料引用'))

const ownerTypes: Array<{ value: DocumentOwnerType; label: string }> = [
  { value: 'vendor', label: '厂商' },
  { value: 'model', label: '型号' },
  { value: 'version', label: '版本（model@revision）' },
]
const docTypes: Array<{ value: DocumentType; label: string }> = [
  { value: 'datasheet', label: '数据手册' },
  { value: 'manual', label: '用户手册' },
  { value: 'wiring', label: '接线图' },
  { value: 'protocol', label: '协议文档' },
  { value: 'certificate', label: '认证证书' },
  { value: 'other', label: '其他' },
]

function fill(document: Document) {
  form.doc_id = document.doc_id
  form.owner_type = document.owner_type
  form.owner_id = document.owner_id
  form.doc_type = document.doc_type
  form.title = document.title
  form.version = document.version ?? ''
  form.lang = document.lang ?? ''
  form.uri = document.uri
  form.checksum = document.checksum ?? ''
  form.notes = document.notes ?? ''
}

function reset() {
  form.doc_id = ''
  form.owner_type = props.defaultOwner?.owner_type ?? 'model'
  form.owner_id = props.defaultOwner?.owner_id ?? ''
  form.doc_type = 'manual'
  form.title = ''
  form.version = ''
  form.lang = 'zh-CN'
  form.uri = ''
  form.checksum = ''
  form.notes = ''
  etag.value = null
  error.value = null
  errors.value = {}
  if (props.editing) fill(props.editing)
}

async function init() {
  reset()
  if (!props.editing) return
  loading.value = true
  try {
    const response = await api.documents.get(props.editing.doc_id)
    fill(response.data)
    etag.value = response.etag
  } catch (err) {
    error.value = apiErrorText(err)
  } finally {
    loading.value = false
  }
}

async function submit() {
  if (submitting.value || loading.value) return
  submitting.value = true
  error.value = null
  errors.value = {}
  try {
    let saved: Document
    if (props.editing) {
      const payload: PatchDocumentPayload = {
        owner_type: form.owner_type,
        owner_id: form.owner_id.trim(),
        doc_type: form.doc_type,
        title: form.title.trim(),
        version: form.version.trim() || null,
        lang: form.lang.trim() || null,
        uri: form.uri.trim(),
        checksum: form.checksum.trim() || null,
        notes: form.notes.trim() || null,
      }
      const response = await api.documents.patch(props.editing.doc_id, payload, etag.value)
      saved = response.data
    } else {
      const payload: CreateDocumentPayload = {
        owner_type: form.owner_type,
        owner_id: form.owner_id.trim(),
        doc_type: form.doc_type,
        title: form.title.trim(),
        uri: form.uri.trim(),
      }
      if (form.doc_id.trim()) payload.doc_id = form.doc_id.trim()
      if (form.version.trim()) payload.version = form.version.trim()
      if (form.lang.trim()) payload.lang = form.lang.trim()
      if (form.checksum.trim()) payload.checksum = form.checksum.trim()
      if (form.notes.trim()) payload.notes = form.notes.trim()
      const response = await api.documents.create(payload)
      saved = response.data
    }
    toast.success(editingMode.value ? '资料引用已保存' : '资料引用已登记')
    emit('saved', saved)
    emit('close')
  } catch (err) {
    errors.value = fieldErrorMap(err)
    error.value = apiErrorText(err)
  } finally {
    submitting.value = false
  }
}

watch(
  () => props.open,
  (open) => {
    if (open) void init()
  },
)
</script>

<template>
  <BaseModal :open="open" :title="title" size="lg" @close="emit('close')">
    <div v-if="error" class="banner error" role="alert">{{ error }}</div>
    <div v-if="loading" class="loading-block">
      <div class="skeleton" style="width: 50%" />
      <div class="skeleton" style="width: 82%" />
    </div>
    <form v-else class="form-grid" @submit.prevent="submit">
      <div class="field">
        <label class="field-label" for="doc-id">doc_id</label>
        <input
          id="doc-id"
          v-model="form.doc_id"
          class="input mono"
          :disabled="editingMode"
          placeholder="留空由平台生成"
          :aria-invalid="errors.doc_id ? 'true' : undefined"
        />
        <div v-if="errors.doc_id" class="field-error">{{ errors.doc_id }}</div>
      </div>
      <div class="field">
        <label class="field-label" for="doc-type">资料类型 *</label>
        <select id="doc-type" v-model="form.doc_type" class="select">
          <option v-for="item in docTypes" :key="item.value" :value="item.value">{{ item.label }}</option>
        </select>
      </div>
      <div class="field">
        <label class="field-label" for="doc-owner-type">归属类型 *</label>
        <select id="doc-owner-type" v-model="form.owner_type" class="select" :disabled="editingMode">
          <option v-for="item in ownerTypes" :key="item.value" :value="item.value">{{ item.label }}</option>
        </select>
      </div>
      <div class="field">
        <label class="field-label" for="doc-owner-id">归属对象 *</label>
        <input
          id="doc-owner-id"
          v-model="form.owner_id"
          class="input mono"
          :disabled="editingMode"
          :placeholder="form.owner_type === 'version' ? 'model_code@revision' : form.owner_type === 'vendor' ? 'vendor_id' : 'model_code'"
          :aria-invalid="errors.owner_id ? 'true' : undefined"
        />
        <div v-if="errors.owner_id" class="field-error">{{ errors.owner_id }}</div>
      </div>
      <div class="field span-2">
        <label class="field-label" for="doc-title">标题 *</label>
        <input id="doc-title" v-model="form.title" class="input" placeholder="如 DTZ341 用户手册" :aria-invalid="errors.title ? 'true' : undefined" />
        <div v-if="errors.title" class="field-error">{{ errors.title }}</div>
      </div>
      <div class="field span-2">
        <label class="field-label" for="doc-uri">URI *</label>
        <input id="doc-uri" v-model="form.uri" class="input mono" placeholder="https://example.com/manual.pdf" :aria-invalid="errors.uri ? 'true' : undefined" />
        <div v-if="errors.uri" class="field-error">{{ errors.uri }}</div>
        <div v-else class="field-hint">平台只保存外链与校验和，不托管文件本体；仅支持 http/https。</div>
      </div>
      <div class="field">
        <label class="field-label" for="doc-version">文档版本</label>
        <input id="doc-version" v-model="form.version" class="input" placeholder="如 1.2" />
      </div>
      <div class="field">
        <label class="field-label" for="doc-lang">语言</label>
        <input id="doc-lang" v-model="form.lang" class="input" placeholder="如 zh-CN" />
      </div>
      <div class="field span-2">
        <label class="field-label" for="doc-checksum">checksum</label>
        <input id="doc-checksum" v-model="form.checksum" class="input mono" placeholder="sha256:<64 hex>（可选）" :aria-invalid="errors.checksum ? 'true' : undefined" />
        <div v-if="errors.checksum" class="field-error">{{ errors.checksum }}</div>
      </div>
      <div class="field span-2">
        <label class="field-label" for="doc-notes">备注</label>
        <input id="doc-notes" v-model="form.notes" class="input" placeholder="来源、适用范围等（可选）" />
      </div>
    </form>
    <template #footer>
      <button class="btn" type="button" :disabled="submitting" @click="emit('close')">取消</button>
      <button class="btn btn-primary" type="button" :disabled="loading || submitting" @click="submit">
        {{ submitting ? '保存中…' : editingMode ? '保存' : '登记' }}
      </button>
    </template>
  </BaseModal>
</template>
