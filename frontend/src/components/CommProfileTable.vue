<script setup lang="ts">
import type { CommProfile } from '@/api/types'

defineProps<{ profiles: CommProfile[] }>()

function serialSummary(serial: CommProfile['serial']): string {
  if (!serial) return '—'
  const parity =
    serial.parity === 'none' ? 'N' : serial.parity === 'even' ? 'E' : serial.parity === 'odd' ? 'O' : serial.parity
  return `${serial.baud} ${serial.data_bits}${parity}${serial.stop_bits}`
}

function mapSummary(values: Record<string, string>): string {
  const entries = Object.entries(values)
  return entries.length ? entries.map(([key, value]) => `${key}=${value}`).join(', ') : '—'
}
</script>

<template>
  <div class="card">
    <div class="table-wrap">
      <table class="data-table">
        <thead>
          <tr>
            <th>profile_id</th><th>协议</th><th>传输</th><th>串口</th><th>寻址</th>
            <th>默认参数</th><th>能力</th><th>说明</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="profile in profiles" :key="profile.profile_id">
            <td class="mono">{{ profile.profile_id }}</td>
            <td>{{ profile.protocol }}</td>
            <td>{{ profile.transport }}</td>
            <td class="mono">{{ serialSummary(profile.serial) }}</td>
            <td class="mono">{{ mapSummary(profile.addressing) }}</td>
            <td class="mono">{{ mapSummary(profile.defaults) }}</td>
            <td>{{ profile.capabilities.join(', ') || '—' }}</td>
            <td class="muted">{{ profile.desc ?? '—' }}</td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
</template>
