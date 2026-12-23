<script setup lang="ts">
import { computed } from 'vue'
import { useRouter } from 'vue-router'
import AppIcon from './AppIcon.vue'
import { useAuthStore } from '@/stores/auth'
import { useToastStore } from '@/stores/toast'
import { useUiStore } from '@/stores/ui'

defineProps<{ title: string }>()

const router = useRouter()
const auth = useAuthStore()
const ui = useUiStore()
const toast = useToastStore()

const initials = computed(() => {
  const name = auth.displayName || auth.me?.user_id || '?'
  return name.slice(0, 2).toUpperCase()
})

function logout() {
  auth.logout()
  toast.info('已退出登录')
  void router.replace('/login')
}
</script>

<template>
  <header class="topbar">
    <div class="topbar-title">{{ title }}</div>
    <div class="topbar-spacer" />
    <button class="search-trigger" aria-label="打开全局搜索" @click="ui.openPalette()">
      <AppIcon name="search" :size="15" />
      <span>搜索型号、页面或操作…</span>
      <kbd>⌘K</kbd>
    </button>
    <button class="icon-btn" :aria-label="ui.theme === 'light' ? '切换深色主题' : '切换浅色主题'" @click="ui.toggleTheme()">
      <AppIcon :name="ui.theme === 'light' ? 'moon' : 'sun'" :size="16" />
    </button>
    <div class="user-chip">
      <div class="avatar" :title="`${auth.displayName} (${auth.me?.user_id ?? ''})`">{{ initials }}</div>
      <div class="user-name">{{ auth.displayName || auth.me?.user_id }}</div>
      <span class="role-chip">{{ auth.role }}</span>
    </div>
    <button class="icon-btn" aria-label="退出登录" title="退出登录" @click="logout">
      <AppIcon name="logout" :size="16" />
    </button>
  </header>
</template>
