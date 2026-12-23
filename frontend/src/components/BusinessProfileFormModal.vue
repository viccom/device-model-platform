<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import BaseModal from './BaseModal.vue'
import { api } from '@/api'
import type { CreateBusinessProfilePayload, PatchBusinessProfilePayload } from '@/api'
import type { BusinessField, BusinessProfile } from '@/api/types'
import { useToastStore } from '@/stores/toast'
import { apiErrorText, fieldErrorMap } from '@/utils/errors'
import { prettyJson, splitList } from '@/utils/format'

const props = defineProps<{
  open: boolean
  modelCode: string
  profile?: BusinessProfile | null
}>()
const emit = defineEmits<{ close: []; saved: [profile: BusinessProfile] }>()

const toast = useToastStore()
const form = reactive({
  profile_id: '',
  name: '',
  desc: '',
  select: '',
  extendText: '[]',
})
const etag = ref<string | null>(null)
const loading = ref(false)
const submitting = ref(false)
const error = ref<string | null>(null)
const errors = ref<Record<string, string>>({})

const editing = computed(() => Boolean(props.profile))
const title = computed(() => (editing.value ? `编辑业务子集 · ${props.profile?.profile_id}` : '新建业务子集'))

function fill(profile: BusinessProfile) {
  form.profile_id = profile.profile_id
  form.name = profile.name
  form.desc = profile.desc ?? ''
  form.select = profile.select.join(', ')
  form.extendText = prettyJson(profile.extend)
}

function reset() {
  form.profile_id = ''
  form.name = ''
  form.desc = ''
  form.select = '*'
  form.extendText = '[]'
  etag.value = null
  error.value = null
  errors.value = {}
}

async function init() {
  reset()
  if (!props.profile) return
  fill(props.profile)
  loading.value = true
  try {
    const response = await api.profiles.get(props.modelCode, props.profile.profile_id)
    fill(response.data)
    etag.value = response.etag
  } catch (err) {
    error.value = apiErrorText(err)
  } finally {
    loading.value = false
  }
}

function parseExtend(): BusinessField[] | null {
  try {
    const parsed: unknown = JSON.parse(form.extendText.trim() || '[]')
    if (!Array.isArray(parsed)) {
      error.value = 'extend 必须是 JSON 数组'
      return null
    }
    return parsed as BusinessField[]
  } catch (err) {
    error.value = `extend JSON 解析失败：${err instanceof Error ? err.message : String(err)}`
    return null
  }
}

async function submit() {
  if (submitting.value || loading.value) return
  error.value = null
  errors.value = {}
  const extend = parseExtend()
  if (!extend) return
  submitting.value = true
  try {
    let saved: BusinessProfile
    if (props.profile) {
      const payload: PatchBusinessProfilePayload = {
        name: form.name.trim(),
        select: splitList(form.select),
        extend,
        desc: form.desc.trim() || null,
      }
      const response = await api.profiles.patch(
        props.modelCode,
        props.profile.profile_id,
        payload,
        etag.value,
      )
      saved = response.data
    } else {
      const payload: CreateBusinessProfilePayload = {
        profile_id: form.profile_id.trim(),
        name: form.name.trim(),
        select: splitList(form.select),
        extend,
        desc: form.desc.trim() || undefined,
      }
      const response = await api.profiles.create(props.modelCode, payload)
      saved = response.data
    }
    toast.success(editing.value ? '业务子集已保存' : '业务子集已创建')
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
  <BaseModal :open="open" :title="title" size="md" @close="emit('close')">
    <div v-if="error" class="banner error" role="alert">{{ error }}</div>
    <div v-if="loading" class="loading-block">
      <div class="skeleton" style="width: 48%" />
      <div class="skeleton" style="width: 80%" />
    </div>
    <form v-else class="form-grid" @submit.prevent="submit">
      <div class="field">
        <label class="field-label" for="profile-id">profile_id *</label>
        <input
          id="profile-id"
          v-model="form.profile_id"
          class="input mono"
          :disabled="editing"
          placeholder="如 billing"
          :aria-invalid="errors.profile_id ? 'true' : undefined"
        />
        <div v-if="errors.profile_id" class="field-error">{{ errors.profile_id }}</div>
      </div>
      <div class="field">
        <label class="field-label" for="profile-name">名称 *</label>
        <input id="profile-name" v-model="form.name" class="input" placeholder="如 计费子集" :aria-invalid="errors.name ? 'true' : undefined" />
        <div v-if="errors.name" class="field-error">{{ errors.name }}</div>
      </div>
      <div class="field span-2">
        <label class="field-label" for="profile-select">select</label>
        <input id="profile-select" v-model="form.select" class="input mono" placeholder="* 或 tag:ua, semantic:meter.voltage_a" />
        <div v-if="errors.select" class="field-error">{{ errors.select }}</div>
        <div v-else class="field-hint">支持 *、tag:&lt;name&gt;、semantic:&lt;id&gt;；通配符 * 必须单独使用。</div>
      </div>
      <div class="field span-2">
        <label class="field-label" for="profile-extend">extend（JSON 数组）</label>
        <textarea id="profile-extend" v-model="form.extendText" class="textarea" spellcheck="false" />
        <div v-if="errors.extend" class="field-error">{{ errors.extend }}</div>
        <div v-else class="field-hint">每项形如 {"name":"tariff","data_type":"string","required":false}；仅附加，不覆盖基础语义。</div>
      </div>
      <div class="field span-2">
        <label class="field-label" for="profile-desc">描述</label>
        <input id="profile-desc" v-model="form.desc" class="input" placeholder="适用项目/行业（可选）" />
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
