<script setup lang="ts">
import type { TagTemplate } from '@/api/types'

defineProps<{ tags: TagTemplate[] }>()

function propsLabel(tag: TagTemplate): string {
  const parts: string[] = []
  if (tag.props.history) parts.push('history')
  if (tag.props.deadband != null) parts.push(`deadband ${tag.props.deadband}`)
  return parts.length ? parts.join(' / ') : '—'
}

function tagExtensions(tag: TagTemplate): string {
  const entries = Object.entries(tag).filter(([key]) => key.startsWith('x_'))
  if (!entries.length) return '—'
  return entries
    .map(([key, value]) => `${key}=${typeof value === 'string' ? value : JSON.stringify(value)}`)
    .join('; ')
}
</script>

<template>
  <div class="card">
    <div class="table-wrap">
      <table class="data-table">
        <thead>
          <tr>
            <th>点位</th><th>semantic</th><th>类型</th><th>单位</th><th>读写</th>
            <th>地址模板</th><th>props</th><th>描述</th><th>扩展</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="tag in tags" :key="tag.name">
            <td class="mono">{{ tag.name }}</td>
            <td class="mono">{{ tag.semantic ?? '—' }}</td>
            <td>{{ tag.data_type }}</td>
            <td>{{ tag.unit ?? '—' }}</td>
            <td>{{ tag.rw }}</td>
            <td class="mono">{{ tag.addr_template ?? '—' }}</td>
            <td class="muted">{{ propsLabel(tag) }}</td>
            <td class="muted">{{ tag.desc ?? '—' }}</td>
            <td class="mono muted">{{ tagExtensions(tag) }}</td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
</template>
