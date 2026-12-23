<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import AppIcon from '@/components/AppIcon.vue'
import { useAuthStore } from '@/stores/auth'
import { useToastStore } from '@/stores/toast'
import { safeRedirect } from '@/utils/url'

const auth = useAuthStore()
const toast = useToastStore()
const route = useRoute()
const router = useRouter()

const token = ref('')
const submitting = ref(false)
const localError = ref<string | null>(null)

onMounted(() => {
  if (auth.error) {
    localError.value = auth.error
  } else if (route.query.reason === 'bootstrap') {
    localError.value = '无法加载用户身份，请检查网络后重新登录'
  }
})

async function submit() {
  if (submitting.value) return
  localError.value = null
  submitting.value = true
  try {
    await auth.login(token.value)
    toast.success(`欢迎，${auth.displayName}`)
    const redirect = safeRedirect(route.query.redirect) ?? '/overview'
    await router.replace(redirect)
  } catch (error) {
    localError.value = auth.error ?? (error instanceof Error ? error.message : String(error))
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <div class="login-page">
    <form class="card login-card" @submit.prevent="submit">
      <div class="login-brand">
        <div class="brand-mark">DMP</div>
        <div>
          <div class="login-title">Device Model Platform</div>
          <div class="login-sub">工业设备型号库 · 管理台</div>
        </div>
      </div>
      <div v-if="localError" class="login-error" role="alert">{{ localError }}</div>
      <div class="field">
        <label class="field-label" for="login-token">API Token</label>
        <input
          id="login-token"
          v-model="token"
          class="input input-lg"
          type="password"
          autocomplete="current-password"
          spellcheck="false"
          placeholder="粘贴平台 API Token"
          :aria-invalid="localError ? 'true' : undefined"
          :disabled="submitting"
        />
        <div class="field-hint">bootstrap admin token 或由管理员在「用户与权限」创建的 token</div>
      </div>
      <div class="form-actions">
        <button class="btn btn-primary" type="submit" :disabled="submitting || !token.trim()">
          <AppIcon name="shield" :size="15" />{{ submitting ? '验证中…' : '登录' }}
        </button>
      </div>
      <div class="login-hint">
        Token 仅保存在当前浏览器 localStorage，用于发送 Authorization: Bearer 请求；不会上传到其他位置。
      </div>
    </form>
  </div>
</template>
