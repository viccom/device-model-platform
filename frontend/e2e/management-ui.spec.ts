import { expect, test } from '@playwright/test'
import { installMockApi } from './mock-api'

test.describe('management UI', () => {
  test('logs in, locates a model, previews bundle and publishes a draft', async ({ page }) => {
    await installMockApi(page, 'admin')
    await page.goto('/overview')
    await expect(page).toHaveURL(/\/login/)

    await page.fill('#login-token', 'dmp_admin_token')
    await page.getByRole('button', { name: '登录' }).click()
    await expect(page).toHaveURL(/\/overview$/)
    await expect(page.getByText('快速定位')).toBeVisible()
    await expect(page.getByRole('button', { name: '资料' })).toBeVisible()

    await page.goto('/locate')
    await page.getByTestId('locate-input').fill('dtz341')
    await page.getByRole('button', { name: '检索' }).click()
    await expect(page.getByText('唯一命中')).toBeVisible()
    await page.getByRole('button', { name: /打开型号/ }).click()
    await expect(page).toHaveURL(/\/models\/acme-dtz341$/)
    await expect(page.getByText('三相多功能电表').first()).toBeVisible()

    // 跨仓深链：型号页 → iot-script-hub 的适用脚本检索（基址来自 /api/v1/meta）
    const hubLink = page.getByRole('link', { name: '适用脚本' })
    await expect(hubLink).toHaveAttribute(
      'href',
      'https://hub.example/?applicability_type=model&applicability_id=acme-dtz341',
    )
    await expect(hubLink).toHaveAttribute('target', '_blank')
    await expect(hubLink).toHaveAttribute('rel', 'noreferrer')

    await page.getByRole('tab', { name: 'Bundle' }).click()
    await expect(page.getByText('投影产物预览')).toBeVisible()
    await expect(page.locator('pre.json-viewer')).toContainText('acme-dtz341@1')

    await page.getByRole('tab', { name: /版本 2/ }).click()
    const draftRow = page.getByTestId('version-row').filter({ hasText: '@2' })
    await draftRow.getByRole('button', { name: /查看/ }).click()
    await expect(page).toHaveURL(/\/models\/acme-dtz341\/versions\/2$/)

    await page.getByRole('button', { name: '发布版本' }).click()
    const dialog = page.getByRole('dialog', { name: '发布版本' })
    await expect(dialog).toBeVisible()
    await dialog.getByRole('button', { name: '发布', exact: true }).click()
    await expect(page.getByText('版本已发布，content_hash')).toBeVisible()
    await expect(page.locator('.badge-published').first()).toBeVisible()
  })

  test('viewer is read-only and admin pages make no privileged API calls', async ({ page }) => {
    const mock = await installMockApi(page, 'viewer')
    await page.addInitScript(() => window.localStorage.setItem('dmp_token', 'dmp_viewer_token'))

    await page.goto('/models/acme-dtz341/versions/2')
    await expect(page.getByRole('button', { name: '发布版本' })).toBeDisabled()
    await expect(page.getByRole('button', { name: '编辑草稿' })).toBeDisabled()
    await expect(page.getByText('当前角色为 viewer')).toBeVisible()

    await page.goto('/users')
    await expect(page.getByText('无权访问用户管理')).toBeVisible()
    await page.goto('/audit')
    await expect(page.getByText('无权查看审计')).toBeVisible()

    expect(mock.calls.some((call) => call.startsWith('GET /api/v1/users'))).toBe(false)
    expect(mock.calls.some((call) => call.startsWith('GET /api/v1/audit'))).toBe(false)
  })

  test('command palette navigates by keyboard and theme toggle persists', async ({ page }) => {
    await installMockApi(page, 'admin')
    await page.addInitScript(() => window.localStorage.setItem('dmp_token', 'dmp_admin_token'))
    await page.goto('/overview')
    await expect(page.getByRole('heading', { name: '总览' })).toBeVisible()

    await page.keyboard.press(process.platform === 'darwin' ? 'Meta+K' : 'Control+K')
    const palette = page.getByRole('dialog', { name: '命令面板' })
    await expect(palette).toBeVisible()
    await page.keyboard.type('acme-dtz341')
    await expect(palette.getByText('acme-dtz341').first()).toBeVisible()
    await page.keyboard.press('Enter')
    await expect(page).toHaveURL(/\/models\/acme-dtz341$/)

    await page.getByRole('button', { name: '切换深色主题' }).click()
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  })

  test('creates a vendor and registers a document through modals', async ({ page }) => {
    const mock = await installMockApi(page, 'admin')
    await page.addInitScript(() => window.localStorage.setItem('dmp_token', 'dmp_admin_token'))

    await page.goto('/vendors')
    await page.getByRole('button', { name: /新建厂商/ }).click()
    await page.fill('#vendor-id', 'siemens')
    await page.fill('#vendor-name', 'Siemens')
    await page.fill('#vendor-extensions', '{"x_region":"de"}')
    await page.getByRole('dialog', { name: '新建厂商' }).getByRole('button', { name: '创建' }).click()
    await expect(page.getByText('厂商已创建')).toBeVisible()
    expect(mock.calls).toContain('POST /api/v1/vendors')

    await page.goto('/documents')
    await page.getByRole('button', { name: /登记资料/ }).click()
    await page.fill('#doc-title', '现场手册')
    await page.fill('#doc-owner-id', 'acme-dtz341')
    await page.fill('#doc-uri', 'https://example.com/field-manual.pdf')
    await page.getByRole('dialog', { name: '登记资料引用' }).getByRole('button', { name: '登记' }).click()
    await expect(page.getByText('资料引用已登记')).toBeVisible()
    expect(mock.calls).toContain('POST /api/v1/documents')
  })
})
