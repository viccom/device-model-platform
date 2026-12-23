<script setup lang="ts">
import { computed, onMounted, onUnmounted } from 'vue'
import { useRoute } from 'vue-router'
import AppSidebar from '@/components/AppSidebar.vue'
import AppTopbar from '@/components/AppTopbar.vue'
import CommandPalette from '@/components/CommandPalette.vue'
import ConfirmDialog from '@/components/ConfirmDialog.vue'
import ToastHost from '@/components/ToastHost.vue'
import { useAuthStore } from '@/stores/auth'
import { useUiStore } from '@/stores/ui'

const route = useRoute()
const auth = useAuthStore()
const ui = useUiStore()

const isPublic = computed(() => Boolean(route.meta.public))
const title = computed(() => {
  if (route.name === 'model') return String(route.params.code ?? '型号详情')
  if (route.name === 'version') return `${String(route.params.code ?? '')}@${String(route.params.rev ?? '')}`
  return String(route.meta.title ?? '管理台')
})

function onKeydown(event: KeyboardEvent) {
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
    event.preventDefault()
    if (!auth.isAuthenticated || isPublic.value) return
    if (ui.paletteOpen) ui.closePalette()
    else ui.openPalette()
  }
}

onMounted(() => {
  ui.applyTheme()
  window.addEventListener('keydown', onKeydown)
})
onUnmounted(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <router-view v-if="isPublic" />
  <div v-else class="app-shell">
    <AppSidebar />
    <div class="main">
      <AppTopbar :title="title" />
      <main class="view">
        <div class="view-inner">
          <router-view />
        </div>
      </main>
    </div>
  </div>
  <CommandPalette v-if="!isPublic" />
  <ToastHost />
  <ConfirmDialog />
</template>
