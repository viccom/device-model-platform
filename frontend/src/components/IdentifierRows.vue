<script setup lang="ts">
import type { ModelIdentifier } from '@/api/types'
import AppIcon from './AppIcon.vue'

const props = withDefaults(defineProps<{ modelValue: ModelIdentifier[]; disabled?: boolean }>(), {
  disabled: false,
})
const emit = defineEmits<{ 'update:modelValue': [value: ModelIdentifier[]] }>()

const schemes: Array<{ value: ModelIdentifier['scheme']; label: string }> = [
  { value: 'vendor_model', label: '厂商型号' },
  { value: 'gtin', label: 'GTIN' },
  { value: 'industry', label: '行业标准' },
  { value: 'legacy', label: '历史编码' },
]

function replace(index: number, next: ModelIdentifier) {
  const rows = props.modelValue.map((row, idx) => (idx === index ? next : row))
  emit('update:modelValue', rows)
}

function add() {
  emit('update:modelValue', [
    ...props.modelValue,
    { scheme: 'vendor_model', issuer: '', value: '', note: null },
  ])
}

function remove(index: number) {
  emit('update:modelValue', props.modelValue.filter((_, idx) => idx !== index))
}
</script>

<template>
  <div class="identifier-editor">
    <div v-if="modelValue.length" class="identifier-grid header-row">
      <span>scheme</span><span>issuer</span><span>value</span><span>note</span><span />
    </div>
    <div v-for="(row, index) in modelValue" :key="index" class="identifier-grid">
      <select
        class="select"
        :value="row.scheme"
        :disabled="disabled"
        :aria-label="`第 ${index + 1} 个候选键类型`"
        @change="replace(index, { ...row, scheme: ($event.target as HTMLSelectElement).value as ModelIdentifier['scheme'] })"
      >
        <option v-for="scheme in schemes" :key="scheme.value" :value="scheme.value">{{ scheme.label }}</option>
      </select>
      <input
        class="input"
        :value="row.issuer"
        :disabled="disabled"
        placeholder="如 GS1 / acme"
        :aria-label="`第 ${index + 1} 个候选键签发方`"
        @input="replace(index, { ...row, issuer: ($event.target as HTMLInputElement).value })"
      />
      <input
        class="input"
        :value="row.value"
        :disabled="disabled"
        placeholder="如 6951234567890"
        :aria-label="`第 ${index + 1} 个候选键值`"
        @input="replace(index, { ...row, value: ($event.target as HTMLInputElement).value })"
      />
      <input
        class="input"
        :value="row.note ?? ''"
        :disabled="disabled"
        placeholder="备注（可选）"
        :aria-label="`第 ${index + 1} 个候选键备注`"
        @input="replace(index, { ...row, note: ($event.target as HTMLInputElement).value.trim() || null })"
      />
      <button
        type="button"
        class="icon-btn"
        :disabled="disabled"
        :aria-label="`删除第 ${index + 1} 个候选键`"
        @click="remove(index)"
      >
        <AppIcon name="trash" :size="15" />
      </button>
    </div>
    <div v-if="!modelValue.length" class="field-hint">暂无候选键；可添加 GTIN、厂商型号或行业标准码。</div>
    <button type="button" class="btn btn-sm" :disabled="disabled" @click="add">
      <AppIcon name="plus" :size="14" />添加候选键
    </button>
  </div>
</template>
