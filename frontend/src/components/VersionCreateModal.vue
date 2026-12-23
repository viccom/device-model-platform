<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import BaseModal from './BaseModal.vue'
import { api } from '@/api'
import type { CreateVersionPayload } from '@/api'
import type { ModelVersion } from '@/api/types'
import { useToastStore } from '@/stores/toast'
import { apiErrorText, fieldErrorMap } from '@/utils/errors'

const props = defineProps<{ open: boolean; modelCode: string; versions: ModelVersion[] }>()
const emit = defineEmits<{ close: []; created: [version: ModelVersion] }>()

const toast = useToastStore()
const form = reactive({
  label: '',
  hardware_rev: '',
  firmware_range: '',
  from_revision: '',
  breaking: false,
  compatNotes: '',
})
const submitting = ref(false)
const error = ref<string | null>(null)
const errors = ref<Record<string, string>>({})

const sourceOptions = computed(() =>
  [...props.versions].sort((left, right) => right.revision - left.revision),
)

function reset() {
  form.label = ''
  form.hardware_rev = ''
  form.firmware_range = ''
  form.from_revision = ''
  form.breaking = false
  form.compatNotes = ''
  error.value = null
  errors.value = {}
}

async function submit() {
  if (submitting.value) return
  submitting.value = true
  error.value = null
  errors.value = {}
  try {
    const payload: CreateVersionPayload = {}
    if (form.label.trim()) payload.label = form.label.trim()
    if (form.hardware_rev.trim()) payload.hardware_rev = form.hardware_rev.trim()
    if (form.firmware_range.trim()) payload.firmware_range = form.firmware_range.trim()
    if (form.from_revision) payload.from_revision = Number(form.from_revision)
    if (form.breaking || form.compatNotes.trim()) {
      payload.compat = { breaking: form.breaking, notes: form.compatNotes.trim() }
    }
    const response = await api.versions.create(props.modelCode, payload)
    toast.success(`已创建草稿 @${response.data.revision}`)
    emit('created', response.data)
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
    if (open) reset()
  },
)
</script>

<template>
  <BaseModal :open="open" title="新建草稿版本" size="md" @close="emit('close')">
    <div v-if="error" class="banner error" role="alert">{{ error }}</div>
    <form class="form-grid" @submit.prevent="submit">
      <div class="field">
        <label class="field-label" for="version-label">标签</label>
        <input id="version-label" v-model="form.label" class="input" placeholder="如 2027 年款 / HW rev C" />
      </div>
      <div class="field">
        <label class="field-label" for="version-copy">复制来源</label>
        <select id="version-copy" v-model="form.from_revision" class="select">
          <option value="">空白草稿</option>
          <option v-for="version in sourceOptions" :key="version.revision" :value="String(version.revision)">
            @{{ version.revision }} · {{ version.label ?? '未命名' }}（{{ version.status }}）
          </option>
        </select>
        <div class="field-hint">从已有 revision 复制点表、参数与通讯档案。</div>
      </div>
      <div class="field">
        <label class="field-label" for="version-hw">硬件 rev</label>
        <input id="version-hw" v-model="form.hardware_rev" class="input mono" placeholder="如 B（非强约束）" />
      </div>
      <div class="field">
        <label class="field-label" for="version-fw">固件范围</label>
        <input id="version-fw" v-model="form.firmware_range" class="input mono" placeholder="如 >=2.1" />
      </div>
      <div class="field span-2 checkbox-row">
        <input id="version-breaking" v-model="form.breaking" type="checkbox" />
        <label for="version-breaking">本版本包含破坏性变更（compat.breaking）</label>
      </div>
      <div class="field span-2">
        <label class="field-label" for="version-notes">兼容说明</label>
        <input id="version-notes" v-model="form.compatNotes" class="input" placeholder="升级注意事项（可选）" />
      </div>
    </form>
    <template #footer>
      <button class="btn" type="button" :disabled="submitting" @click="emit('close')">取消</button>
      <button class="btn btn-primary" type="button" :disabled="submitting" @click="submit">
        {{ submitting ? '创建中…' : '创建草稿' }}
      </button>
    </template>
  </BaseModal>
</template>
