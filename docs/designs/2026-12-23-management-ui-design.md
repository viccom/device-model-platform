# 管理 UI 原型设计（UI/UX）

> **状态**：partially-implemented（Vue 3 管理台已落地并接入真实 REST；OIDC/密码登录与真实部署人工验收待实施）
> **日期**：2026-12-23
> **实施**：2026-12-24 完成 `frontend/`：Token 登录、总览、定位、型号/版本/资料/业务子集/标识/Bundle、厂商、品类、投影、资料、用户与审计；RBAC 全页面门控；Vitest 85 项 + Playwright 4 条主流程；与真实 SQLite 后端完成联调走查。2026-12-24 P3d 跨仓深链：型号页「适用脚本」入口（基址来自 `GET /api/v1/meta`，未配置则隐藏；与 iot-script-hub 真实双服务往返走查通过）
> **代码**：`frontend/src/`、`frontend/e2e/`、`docs/prototypes/management-ui/index.html`
> **测试**：`frontend/src/api/client.test.ts`、`frontend/src/views/LocateView.test.ts`、`frontend/src/views/VersionDetailView.test.ts`、`frontend/src/views/UsersView.test.ts`、`frontend/src/views/ModelDetailView.test.ts`（含跨仓入口显隐/降级）、`frontend/src/utils/hub.test.ts`、`frontend/src/stores/meta.test.ts`、`frontend/e2e/management-ui.spec.ts`
> **遗留**：OIDC/密码登录、真实部署人工验收、批量导入导出
> **关联**：[平台范围/身份/版本](../decisions/2026-12-22-platform-scope-identity-versioning.md)、[RBAC V1](../decisions/2026-12-23-rbac-v1.md)、[详细架构设计 v1.1](2026-12-23-platform-architecture-design.md)

## 1. 目标与非目标

**目标**：让建模人员、审核管理员和只读消费方能在一个界面里完成「定位设备型号 → 查看/编辑版本 → 审核发布 → 校验投影产物 → 管理资料与用户」。

**非目标**：设备资产台账（序列号/位置/维修）、实时采集监控、历史时序查询、HMI 画面编辑。这些归 rs-iot / 现场。

## 2. 用户与权限

对应后端 RBAC V1：

| 角色 | 典型用户 | 界面能力 |
|---|---|---|
| `viewer` | 现场/看板/同步器维护者 | 浏览、搜索、查看版本/投影/bundle；所有写按钮禁用并显示原因 |
| `editor` | 型号工程师 | 新建/编辑厂商、品类、型号、草稿版本、业务子集、资料；不能发布/退役/管理用户 |
| `admin` | 平台管理员 | 全部能力 + 发布/退役 + 用户/Token 管理 + 审计查询 |

原型右上角提供角色切换器（仅演示用），用于检查三种角色的按钮可用性。

## 3. 信息架构

```text
总览 Overview
定位 Locate（多候选键检索）
型号 Models
  └─ 型号详情
       ├─ 版本 Versions
       │    └─ 版本详情（点表 / 参数 / 通讯档案 / JSON）
       ├─ 资料 Documents
       ├─ 业务子集 Business Profiles
       └─ 投影产物 Bundle
厂商 Vendors
品类 Categories
投影 Projections
资料 Documents
用户与权限 Users
审计 Audit
```

侧栏固定（≥1024px），窄屏折叠为顶部抽屉；主区最大宽度 1440px，表格可横向滚动。

## 4. 关键流程

### 4.1 快速定位型号

1. 顶栏搜索或「定位」页输入 `DTZ341` / `6951234567890` / 别名。
2. 结果三态：唯一命中直接进型号详情；多候选展示 `matched_on`、分数、最新已发布版本；未命中给出下一步（换候选键/联系管理员建档）。
3. 型号详情顶部始终展示厂商、型号、品类、最新发布版本与状态。

### 4.2 编辑草稿并发布

1. 型号详情 →「新建草稿版本」或点击某版本「查看」。
2. 草稿页可编辑参数/点表/通讯档案；保存前仅做草稿校验，发布前做完整校验。
3. 发布按钮仅 `admin` 可见可用；点击后二次确认，展示 `content_hash` 与影响提示（设备仍 pin 旧版本，不自动升级）。

### 4.3 投影与 bundle 预览

1. 「投影」页查看命名投影规则（tags / tag_fields / extensions / comm_profiles / 业务子集 / 资料开关）。
2. 选中投影 + 型号集，实时预览确定性 JSON 与 `content_hash`；支持复制/下载，便于与 `dmp-sync` 联调。

## 5. 视觉语言

- **风格**：工业管理后台的克制高密度风格；不用大面积高饱和色，状态色只用于徽标/提示。
- **色彩令牌**：`background / surface / surface-2 / border / text / muted / primary / success / warning / danger / info`，浅色与深色共用语义变量。
- **字体**：UI 用系统无衬线；型号编码、地址、hash、JSON 用等宽字体。
- **密度**：8px 基线；表格行高 40px；输入/按钮 32–36px；圆角 6–8px；阴影仅用于浮层/卡片。
- **状态徽标**：`draft` 琥珀、`published` 绿、`retired` 灰、`deprecated` 灰、`error` 红。
- **动效**：仅 120–160ms 的 hover/focus/视图切换；尊重 `prefers-reduced-motion`。

## 6. 页面清单

| 页面 | 核心内容 | 关键状态 |
|---|---|---|
| 总览 | 型号/版本/草稿/投影统计、快捷定位、最近审计、待发布列表 | 加载骨架、空目录、服务异常条 |
| 定位 | 搜索框、候选键说明、三态结果（unique/ambiguous/none） | 输入中、无结果、多候选 |
| 型号列表 | 筛选（厂商/品类/状态）、表格、分页 | 空结果、加载、错误 |
| 型号详情 | 头部身份、版本时间线、资料、业务子集、bundle 预览 | 无版本、无资料、权限禁用 |
| 版本详情 | 状态/哈希摘要、点表/参数/通讯档案/JSON 标签页、发布/退役 | 草稿未校验、已发布只读、已退役 |
| 投影 | 投影列表与规则摘要、bundle 构建 | draft/published、编译错误 |
| 资料 | 外链列表、owner 归属、checksum | 失效外链提示 |
| 用户 | 用户列表、角色、禁用、Token 轮换 | admin-only、一次性 token 弹窗 |
| 审计 | 按实体/动作/actor 过滤的审计表 | 空审计、分页 |

## 7. 组件与交互

- **App Shell**：侧栏 + 顶栏 + 内容区；顶栏含全局搜索（`⌘/Ctrl+K`）、主题切换、角色切换、用户菜单。
- **命令面板**：搜索型号/页面/操作；键盘上下选择、Enter 进入、Esc 关闭。
- **数据表**：粘性表头、行 hover、编码等宽、行操作收束；空态与加载骨架。
- **状态徽标**：语义色 + 文本，不仅靠颜色。
- **Tabs**：版本详情与型号详情使用；键盘左右切换。
- **JSON 查看器**：等宽、可折叠、复制按钮；长 hash 截断可复制。
- **Toast**：保存/发布/复制/权限拒绝反馈，3 秒自动消失。
- **确认对话框**：发布、退役、禁用用户、轮换 token 必须二次确认。

## 8. 可访问性与响应式

- 文本对比度 ≥ WCAG AA；焦点环 2px primary；所有图标按钮有 `aria-label`。
- 表单 label 与错误 `aria-invalid` 关联；模态框焦点陷阱、Esc 关闭。
- 键盘可达：侧栏、Tabs、表格行、命令面板、对话框。
- 窄屏（<900px）：侧栏收起，表格横向滚动，详情摘要卡单列。

## 9. 前端实现建议（Vue 3 + Vite）

- 目录：`frontend/`，Vue 3 + Vite + TypeScript + Vue Router + Pinia；样式用语义 CSS 变量（可迁移到 UnoCSS），不引入重型 UI 框架。
- 路由：`/overview`、`/locate`、`/models`、`/models/:code`、`/models/:code/versions/:rev`、`/projections`、`/documents`、`/users`、`/audit`。
- 状态：`auth` store 保存 token/role/me；`catalog` store 缓存列表与详情；所有写操作成功后刷新对应资源并显示 toast。
- API 复用现有 REST：`/api/v1/*`；`401` 跳登录/提示，`403` 禁用态与 toast，`412` 提示刷新后重试。
- 测试：组件用 Vitest；关键流程（定位→详情→发布、角色矩阵、命令面板）用 Playwright。

## 10. 原型说明

打开 `docs/prototypes/management-ui/index.html` 即可（无需构建/联网）：

- 左侧导航切换 9 个页面；右上角切换 Admin / Editor / Viewer 检查权限态。
- 「定位」页输入 `dtz`（多候选）、`dtz341`（唯一）、`6951234567890`（GTIN）、`xyz`（无结果）。
- 点击型号行进入型号详情，再点版本行进入版本详情；草稿版本在 Admin 下可发布。
- 顶栏搜索按钮或 `⌘/Ctrl+K` 打开命令面板；右上角可切换深浅色。

原型为静态演示数据，不调用真实 API；后端契约以本仓 REST 文档与实现为准。

## 11. 实施记录（2026-12-24）

- **工程**：`frontend/` 使用 Vue 3.5 + Vite 6 + TypeScript + Pinia + Vue Router；不引入重型 UI 框架，沿用原型的语义 CSS 变量与高密度工业后台风格。
- **API 接入**：登录调用 `GET /api/v1/me` 验证 Token 与角色；Bearer Token 保存于 `localStorage`；401 自动清理会话并回到登录页；草稿/资料/业务子集/投影写入使用 `If-Match` 与 `ETag`，412 提示刷新后重试；403 统一提示权限不足。
- **页面覆盖**：总览（健康状态、快捷定位、最近审计、待发布草稿）、定位（unique/ambiguous/none 三态）、型号列表/详情、版本详情（点表/参数/通讯档案/JSON、草稿编辑、发布、退役、删除草稿）、厂商、品类、投影与真实 Bundle 预览、资料、用户与一次性 Token、审计。
- **RBAC**：viewer 所有写按钮禁用并给出原因；editor 可写草稿/资料/业务子集但不能发布/退役；admin 才能发布/退役、管理用户与查看审计；非 admin 打开用户/审计页时不发送特权 API 请求。
- **门禁**：`just frontend-check`（ESLint + typecheck + Vitest + build）、`just frontend-e2e`（Playwright）；CI 增加独立 `frontend` job。Playwright 使用确定性 route mock，不依赖后端进程；真实后端联调另行以临时 SQLite 环境验证。
- **真实联调**：2026-12-24 使用临时 SQLite 平台 + Vite 完成登录、总览、定位、型号详情、业务子集、资料、Bundle、草稿编辑/发布、投影、用户一次性 Token、审计、editor/viewer 与移动端走查；浏览器与 HTTP 4xx/5xx 均为 0。
- **已知边界**：`/api/v1/audit` 目前只支持 `entity_type` / `entity_id` / `action` 精确过滤，UI 未虚构 actor 过滤；总览的版本聚合尚无全局统计端点，采用最多 200 型号、并发 6 的逐型号版本读取，后续可增加汇总 API；外链有效性受浏览器 CORS 限制无法在前端可靠探测，`DocumentLink` 只对非 HTTPS 链接给出提示并拒绝 `javascript:` 等非 http(s) scheme，真正失效外链仍需人工确认；OIDC/密码登录待后续里程碑。
- **审查修复（2026-12-24）**：Bundle 复制/下载改为服务端原始字节；深色主题按钮与 Toast 对比度按 WCAG AA 修正；侧栏补「资料」入口；bootstrap 失败不再静默降级为 viewer；确认框/命令面板补焦点陷阱与焦点归还；`x_*` extensions 可在厂商/品类/型号表单编辑；分页越界自动回退；版本编辑展示后端校验明细；破坏性确认默认聚焦「取消」；新增 ESLint 门禁。

### 11.1 跨仓深链（2026-12-24，P3d）

- 入口：型号详情页头部动作区「适用脚本」（`external` 图标，`<a class="btn" target="_blank" rel="noreferrer">`，与本仓 `DocumentLink` 的外链约定一致）。基址未配置、旧后端无 `/api/v1/meta`、或请求失败时不渲染，型号页主流程不受影响。
- 目标：`${hub_base_url}/?applicability_type=model&applicability_id=<model_code>`（iot-script-hub 店面深链；`applicability.id` 是跨仓不透明字符串，本仓只做 URL 编码，不校验 Hub 侧是否存在——不建跨库外键、不做实时调用）。
- 基址唯一来源：`GET /api/v1/meta` → `integrations.hub_base_url`，对应配置 `[integrations].hub_base_url` / 环境变量 `DMP_HUB_URL`；前端 `frontend/src/utils/hub.ts` 再过一遍 `safeExternalUrl`（只接受 http(s)），伪协议进不了 `href`。
- 反向（Hub → 本仓）：Hub 侧对 `model` 生成 `/models/<model_code>`；品类/厂商因本仓无详情路由而走 `/locate?q=`（见 iot-script-hub 仓库 P3 设计文档 §4.5）。
- 走查（真实双服务：本仓 `:20035` + dev 前端 `:5275`，Hub `:20033`）：登录 → 型号页出现入口 → href 为 `http://127.0.0.1:20033/?applicability_type=model&applicability_id=acme-dtz341`（配置里的末尾 `/` 已裁）→ Hub 店面筛出 2 个适用包且回链本仓型号 → 回到本仓型号页入口仍在；浏览器控制台零异常。headless 下 `target=_blank` 的新标签会被拦截，落地页改用直接导航验证。
