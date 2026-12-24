<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import BaseModal from '@/components/BaseModal.vue'
import EmptyState from '@/components/EmptyState.vue'
import PageHeader from '@/components/PageHeader.vue'
import { api } from '@/api'
import type { Role, User } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import { useToastStore } from '@/stores/toast'
import { useUiStore } from '@/stores/ui'
import { copyText } from '@/utils/clipboard'
import { apiErrorText, fieldErrorMap } from '@/utils/errors'
import { formatTime, roleLabel } from '@/utils/format'

const auth = useAuthStore()
const toast = useToastStore()
const ui = useUiStore()

const users = ref<User[]>([])
const loading = ref(true)
const error = ref<string | null>(null)
const userModalOpen = ref(false)
const editingUser = ref<User | null>(null)
const submitting = ref(false)
const formError = ref<string | null>(null)
const formErrors = ref<Record<string, string>>({})
const form = reactive({ user_id: '', display_name: '', role: 'viewer' as Role })
const tokenModalOpen = ref(false)
const tokenValue = ref('')
const tokenOwner = ref('')

const isAdmin = computed(() => auth.can('admin'))
const currentUserId = computed(() => auth.me?.user_id ?? '')
const modalTitle = computed(() => (editingUser.value ? `编辑用户 · ${editingUser.value.user_id}` : '新建用户'))

async function load() {
  if (!isAdmin.value) {
    loading.value = false
    return
  }
  loading.value = true
  error.value = null
  try {
    const response = await api.users.list()
    users.value = response.data.items
  } catch (err) {
    error.value = apiErrorText(err)
  } finally {
    loading.value = false
  }
}

function resetForm() {
  form.user_id = ''
  form.display_name = ''
  form.role = 'viewer'
  formError.value = null
  formErrors.value = {}
}

function openCreate() {
  editingUser.value = null
  resetForm()
  userModalOpen.value = true
}

function openEdit(user: User) {
  editingUser.value = user
  form.user_id = user.user_id
  form.display_name = user.display_name
  form.role = user.role
  formError.value = null
  formErrors.value = {}
  userModalOpen.value = true
}

function showToken(userId: string, token: string) {
  tokenOwner.value = userId
  tokenValue.value = token
  tokenModalOpen.value = true
}

async function submitUser() {
  if (submitting.value) return
  submitting.value = true
  formError.value = null
  formErrors.value = {}
  try {
    if (editingUser.value) {
      await api.users.patch(editingUser.value.user_id, {
        display_name: form.display_name.trim(),
        role: form.role,
      }, `"${editingUser.value.edit_version}"`)
      toast.success('用户已保存')
      userModalOpen.value = false
      await load()
    } else {
      const response = await api.users.create({
        user_id: form.user_id.trim(),
        display_name: form.display_name.trim(),
        role: form.role,
      })
      userModalOpen.value = false
      await load()
      showToken(response.data.user_id, response.data.token)
    }
  } catch (err) {
    formErrors.value = fieldErrorMap(err)
    formError.value = apiErrorText(err)
  } finally {
    submitting.value = false
  }
}

async function rotateToken(user: User) {
  const confirmed = await ui.confirm({
    title: '轮换 API Token',
    message: `为「${user.display_name}」（${user.user_id}）轮换 Token 后，旧 Token 立即失效。`,
    confirmText: '轮换',
    danger: true,
  })
  if (!confirmed) return
  try {
    const response = await api.users.rotateToken(user.user_id)
    showToken(response.data.user_id, response.data.token)
  } catch (err) {
    toast.error(apiErrorText(err))
  }
}

async function toggleDisabled(user: User) {
  if (user.user_id === currentUserId.value) {
    toast.error('不能禁用当前登录用户')
    return
  }
  const disabling = !user.disabled
  const confirmed = await ui.confirm({
    title: disabling ? '禁用用户' : '启用用户',
    message: disabling
      ? `禁用「${user.display_name}」（${user.user_id}）后，其 Token 将无法继续调用 API。`
      : `启用「${user.display_name}」（${user.user_id}）后，其已有 Token 恢复可用。`,
    confirmText: disabling ? '禁用' : '启用',
    danger: disabling,
  })
  if (!confirmed) return
  try {
    await api.users.patch(user.user_id, { disabled: disabling }, `"${user.edit_version}"`)
    toast.success(disabling ? '用户已禁用' : '用户已启用')
    await load()
  } catch (err) {
    toast.error(apiErrorText(err))
  }
}

async function copyToken() {
  const ok = await copyText(tokenValue.value)
  if (ok) toast.success('Token 已复制')
  else toast.error('复制失败，请手动选择')
}

function closeTokenModal() {
  tokenModalOpen.value = false
  tokenValue.value = ''
  tokenOwner.value = ''
}

onMounted(() => void load())
</script>

<template>
  <PageHeader title="用户与权限" sub="Token-based RBAC：viewer 只读、editor 写草稿、admin 发布/退役/管理用户。">
    <template #actions>
      <button v-if="isAdmin" class="btn btn-primary" @click="openCreate">
        <AppIcon name="plus" :size="15" />新建用户
      </button>
    </template>
  </PageHeader>

  <div v-if="!isAdmin" class="banner warning" role="alert">
    <AppIcon name="shield" :size="16" />当前角色为 {{ auth.role }}：用户与权限管理需要 admin。
  </div>
  <div v-if="!isAdmin" class="card">
    <EmptyState icon="shield" title="无权访问用户管理" sub="如需账号或 Token，请联系平台管理员。" />
  </div>

  <template v-else>
    <div v-if="error" class="banner error" role="alert">
      <AppIcon name="alert" :size="16" />{{ error }}
      <button class="btn btn-sm banner-action" @click="load">重试</button>
    </div>

    <div class="grid-2">
      <div class="card">
        <div class="card-header">
          <div class="card-title">平台用户</div>
          <div class="card-sub">{{ users.length }} 个用户</div>
        </div>
        <div v-if="loading" class="loading-block"><div class="skeleton" style="width: 100%" /><div class="skeleton" style="width: 100%" /></div>
        <EmptyState v-else-if="!users.length" icon="users" title="暂无用户" sub="创建用户后，一次性 Token 只显示一次。" />
        <div v-else class="table-wrap">
          <table class="data-table">
            <thead><tr><th>user_id</th><th>显示名</th><th>角色</th><th>状态</th><th>创建</th><th /></tr></thead>
            <tbody>
              <tr v-for="user in users" :key="user.user_id">
                <td class="mono">{{ user.user_id }}</td>
                <td>{{ user.display_name }}</td>
                <td><span class="role-chip">{{ roleLabel(user.role) }} · {{ user.role }}</span></td>
                <td>
                  <span class="badge" :class="user.disabled ? 'badge-retired' : 'badge-active'">{{ user.disabled ? '已禁用' : '正常' }}</span>
                </td>
                <td class="muted nowrap">{{ formatTime(user.created_at) }}</td>
                <td class="actions">
                  <button class="btn btn-sm" @click="openEdit(user)">编辑</button>
                  <button class="btn btn-sm" @click="rotateToken(user)">轮换 Token</button>
                  <button
                    class="btn btn-sm"
                    :class="{ 'btn-danger': !user.disabled }"
                    :disabled="user.user_id === currentUserId && !user.disabled"
                    :title="user.user_id === currentUserId && !user.disabled ? '不能禁用当前登录用户' : undefined"
                    @click="toggleDisabled(user)"
                  >{{ user.disabled ? '启用' : '禁用' }}</button>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>

      <div class="card">
        <div class="card-header"><div class="card-title">权限矩阵</div></div>
        <div class="table-wrap">
          <table class="data-table">
            <thead><tr><th>角色</th><th>读</th><th>写草稿</th><th>发布/退役</th><th>用户/审计</th></tr></thead>
            <tbody>
              <tr><td><span class="role-chip">只读 · viewer</span></td><td>✓</td><td>—</td><td>—</td><td>—</td></tr>
              <tr><td><span class="role-chip">编辑 · editor</span></td><td>✓</td><td>✓</td><td>—</td><td>—</td></tr>
              <tr><td><span class="role-chip">管理员 · admin</span></td><td>✓</td><td>✓</td><td>✓</td><td>✓</td></tr>
            </tbody>
          </table>
        </div>
        <div class="card-body">
          <div class="card-sub">bootstrap admin 由 `[auth].token` 提供，不在此列表中；其它用户 Token 仅创建或轮换时显示一次。</div>
        </div>
      </div>
    </div>

    <BaseModal :open="userModalOpen" :title="modalTitle" size="md" @close="userModalOpen = false">
      <div v-if="formError" class="banner error" role="alert">{{ formError }}</div>
      <form class="form-grid" @submit.prevent="submitUser">
        <div class="field">
          <label class="field-label" for="user-id">user_id *</label>
          <input id="user-id" v-model="form.user_id" class="input mono" :disabled="Boolean(editingUser)" placeholder="如 zhang-wei" :aria-invalid="formErrors.user_id ? 'true' : undefined" />
          <div v-if="formErrors.user_id" class="field-error">{{ formErrors.user_id }}</div>
          <div v-else class="field-hint">允许小写字母、数字与连字符（slug）</div>
        </div>
        <div class="field">
          <label class="field-label" for="user-display">显示名 *</label>
          <input id="user-display" v-model="form.display_name" class="input" placeholder="如 张伟" :aria-invalid="formErrors.display_name ? 'true' : undefined" />
          <div v-if="formErrors.display_name" class="field-error">{{ formErrors.display_name }}</div>
        </div>
        <div class="field span-2">
          <label class="field-label" for="user-role">角色 *</label>
          <select
            id="user-role"
            v-model="form.role"
            class="select"
            :disabled="editingUser?.user_id === currentUserId"
          >
            <option value="viewer">viewer · 只读</option>
            <option value="editor">editor · 写草稿</option>
            <option value="admin">admin · 管理员</option>
          </select>
          <div v-if="editingUser?.user_id === currentUserId" class="field-hint">
            不能修改当前登录用户的角色；如需变更请使用另一个管理员账号。
          </div>
        </div>
      </form>
      <template #footer>
        <button class="btn" type="button" :disabled="submitting" @click="userModalOpen = false">取消</button>
        <button class="btn btn-primary" type="button" :disabled="submitting" @click="submitUser">{{ submitting ? '保存中…' : editingUser ? '保存' : '创建' }}</button>
      </template>
    </BaseModal>

    <BaseModal
      :open="tokenModalOpen"
      title="一次性 API Token"
      size="md"
      :close-on-backdrop="false"
      :dismissible="false"
    >
      <div class="banner warning">
        <AppIcon name="shield" :size="16" />明文 Token 只显示一次，关闭后将无法再次查看。
      </div>
      <div class="field" style="margin-bottom: 12px">
        <div class="field-label">用户</div>
        <div class="mono">{{ tokenOwner }}</div>
      </div>
      <div class="field">
        <div class="field-label">API Token</div>
        <div class="token-box" data-testid="one-time-token">{{ tokenValue }}</div>
      </div>
      <div class="form-actions">
        <button class="btn" type="button" @click="copyToken"><AppIcon name="copy" :size="14" />复制 Token</button>
      </div>
      <template #footer>
        <button class="btn btn-primary" type="button" @click="closeTokenModal">我已保存，关闭</button>
      </template>
    </BaseModal>
  </template>
</template>
