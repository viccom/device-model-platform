import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('@/api', () => ({
  api: {
    users: {
      list: vi.fn(),
      create: vi.fn(),
      patch: vi.fn(),
      rotateToken: vi.fn(),
    },
  },
}))

import { api } from '@/api'
import type { Role, User } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import UsersView from './UsersView.vue'

const selfUser: User = {
  user_id: 'admin1',
  display_name: '管理员',
  role: 'admin',
  disabled: false,
  edit_version: 1,
  created_at: 1,
  updated_at: 1,
}

async function mountView(role: Role, userId = 'admin1') {
  const pinia = createPinia()
  setActivePinia(pinia)
  const auth = useAuthStore(pinia)
  auth.token = 'dmp_test'
  auth.me = { user_id: userId, display_name: userId, role }
  const wrapper = mount(UsersView, { global: { plugins: [pinia] } })
  await flushPromises()
  return wrapper
}

describe('UsersView', () => {
  beforeEach(() => {
    vi.clearAllMocks()
    vi.mocked(api.users.list).mockResolvedValue({ data: { items: [] }, etag: null })
  })

  it('does not call admin APIs for non-admin roles', async () => {
    const wrapper = await mountView('viewer', 'viewer1')

    expect(api.users.list).not.toHaveBeenCalled()
    expect(wrapper.text()).toContain('无权访问用户管理')
  })

  it('shows a one-time token after creating a user', async () => {
    vi.mocked(api.users.create).mockResolvedValue({
      data: {
        user_id: 'ops-viewer',
        display_name: '看板账号',
        role: 'viewer',
        disabled: false,
        edit_version: 1,
        created_at: 1,
        updated_at: 1,
        token: 'dmp_one_time_secret',
      },
      etag: null,
    })
    const wrapper = await mountView('admin')

    const newButton = wrapper.findAll('button').find((button) => button.text().includes('新建用户'))
    await newButton!.trigger('click')
    await wrapper.find('#user-id').setValue('ops-viewer')
    await wrapper.find('#user-display').setValue('看板账号')
    await wrapper.find('#user-role').setValue('viewer')
    const createButton = wrapper.findAll('button').find((button) => button.text().trim() === '创建')
    await createButton!.trigger('click')
    await flushPromises()

    expect(api.users.create).toHaveBeenCalledWith({
      user_id: 'ops-viewer',
      display_name: '看板账号',
      role: 'viewer',
    })
    expect(wrapper.find('[data-testid="one-time-token"]').text()).toBe('dmp_one_time_secret')
    expect(wrapper.text()).toContain('明文 Token 只显示一次')
  })

  it('prevents an admin from disabling the current user', async () => {
    vi.mocked(api.users.list).mockResolvedValue({ data: { items: [selfUser] }, etag: null })
    const wrapper = await mountView('admin', 'admin1')

    const disable = wrapper.findAll('button').find((button) => button.text().trim() === '禁用')
    expect(disable).toBeDefined()
    expect(disable!.attributes('disabled')).toBeDefined()
    expect(disable!.attributes('title')).toBe('不能禁用当前登录用户')
  })

  it('does not allow an admin to change their own role', async () => {
    vi.mocked(api.users.list).mockResolvedValue({ data: { items: [selfUser] }, etag: null })
    const wrapper = await mountView('admin', 'admin1')

    await wrapper.findAll('button').find((button) => button.text().trim() === '编辑')!.trigger('click')
    await flushPromises()

    expect(wrapper.find('#user-role').attributes('disabled')).toBeDefined()
    expect(wrapper.text()).toContain('不能修改当前登录用户的角色')
    expect(api.users.patch).not.toHaveBeenCalled()
  })
})
