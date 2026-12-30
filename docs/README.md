# device-model-platform 文档索引

> 本文件是 `docs/` 的唯一索引。新增/移动/改名/归档文档必须同步更新本表（规范见 [conventions/documentation.md](conventions/documentation.md)）。
>
> 状态标记：**已实施** = implemented；**部分实施** = partially-implemented；**待实施** = accepted；**讨论中** = draft。单篇文档的实施详情（commit/代码/测试/遗留）以其头部块为准。

## 主题链路视图（决策 → 设计 → 代码 → 测试）

| 主题 | 决策（why） | 设计（build） | 代码 | 测试 |
|---|---|---|---|---|
| 设备模型目录与同步契约 | [平台范围/身份/版本](decisions/2026-12-22-platform-scope-identity-versioning.md)（**部分实施**）→ [BusinessProfile/Document V1](decisions/2026-12-23-business-profile-document-v1.md)（**部分实施**）→ [同步消费契约](decisions/2026-12-23-sync-consumer-contract.md)（**部分实施**：rs-iot P0–P3 契约级联调与 `dmp-sync` CLI 已完成） | [架构与路线 M0–M3](designs/2026-12-22-platform-architecture.md)（**部分实施**）→ [详细架构设计 v1.1](designs/2026-12-23-platform-architecture-design.md)（**部分实施**） | `src/domain/`、`src/store/`、`src/projection/`、`src/api/`（M1–M3 第一切片）、`crates/dmp-sync/`（同步器 CLI） | `tests/api_e2e.rs`、`tests/m1_regressions.rs`、`tests/m2_versions.rs`、`tests/m3_profiles_documents.rs`、`tests/sync_cli_contract.rs`、`crates/dmp-sync/tests/sync_e2e.rs`、`tests/pg_smoke.rs`；跨仓 rs-iot 投影 golden/status e2e |

## conventions/ — 规范约束（必须遵守）

| 文档 | 说明 | 状态 |
|---|---|---|
| [documentation.md](conventions/documentation.md) | 文档管理规范：沿用 rs-iot 六域/命名/状态块/索引纪律 + 本仓差异与校验项 | 有效 |

## ops/ — 运维手册

| 文档 | 说明 | 状态 |
|---|---|---|
| [deployment.md](ops/deployment.md) | 构建、配置、systemd/反向代理、`dmp-sync`、升级与回滚 | 有效 |
| [backup-restore.md](ops/backup-restore.md) | SQLite/PostgreSQL 备份恢复、完整性校验、保留策略 | 有效 |

## decisions/ — 决策记录（为什么选 X，ADR）

| 文档 | 说明 | 状态 |
|---|---|---|
| [2026-12-22-platform-scope-identity-versioning.md](decisions/2026-12-22-platform-scope-identity-versioning.md) | 平台定位（型号库非资产库）、身份（`model_code` + 候选键 + OEM 等价，条码不进平台）、版本（发布不可变 + revision 单调 + 硬件 rev 触发）、投影（命名投影 + 确定性编译）、同步契约（权威源）、与 rs-iot 的边界 | **部分实施** |
| [2026-12-23-business-profile-document-v1.md](decisions/2026-12-23-business-profile-document-v1.md) | BusinessProfile V1 选择语义（模型级、`*`/`tag:`/`semantic:`、未命中严格报错）、`extend` 不覆盖基础语义、投影 `business_profile`/`business_profiles`/`docs` 开关、Document 外链/owner/checksum/ID 规则 | **部分实施** |
| [2026-12-23-sync-consumer-contract.md](decisions/2026-12-23-sync-consumer-contract.md) | 同步消费契约：hash 校验位置（原始 JSON，rs-iot 不重算）、rs-iot 模型新增 `provenance`/`comm_profiles`/`business_fields`/`semantic`、`sync/adopt` 替换式收编、旧版本回滚行为、`dmp-sync` 无状态 CLI 与重试语义；P3 已以平台真实 bundle 快照锁定跨仓 golden | **部分实施**（rs-iot 消费侧 P0–P3 契约级、`dmp-sync` CLI、RBAC 与管理 UI 已完成；OIDC/密码登录与真实部署验收待） |
| [2026-12-23-rbac-v1.md](decisions/2026-12-23-rbac-v1.md) | RBAC V1：三角色权限矩阵（viewer/editor/admin）、`users` 表与一次性 API Token、保留 `auth.token` 作为 bootstrap admin、审计 actor 身份；OIDC/密码登录未实施 | **部分实施** |
| [2026-12-24-cross-repo-integration-adr.md](decisions/2026-12-24-cross-repo-integration-adr.md) | 跨仓集成（DMP + iot-script-hub）：保留双服务双库；D1/D5/D6/D7 定稿（request-id/指标统一、交叉引用不透明、集成不变量），**D3/D4 已被 iot-fleet 门户决策取代**（一个 SPA + 单登录 + 网关前缀反代 + 只读 token；不做 OIDC/JWKS），D2 改由网关映射实现 | **待实施** |
| [2026-12-30-sync-anonymous-read.md](decisions/2026-12-30-sync-anonymous-read.md) | sync 消费面（catalog/bundle）改匿名只读：便携包免 token；红线=只允许两个 GET、写面与上传永远 protected+绑定用户；路由分层实现与兼容性（token 配置保留） | **已实施**（px 部署待放行） |
| [2026-12-30-bundle-ed25519-signing-plan.md](decisions/2026-12-30-bundle-ed25519-signing-plan.md) | bundle ed25519 分离签名计划：目录分发面统一为 Hub 优选机制（签名域=canonical(models[])、独立 .sig GET 端点、编译期公钥验签、wire 字节零变更）；触发条件与实施前验证点已列 | **待实施** |

## designs/ — 设计定稿（怎么做，日期命名）

| 文档 | 说明 | 状态 |
|---|---|---|
| [2026-12-23-platform-architecture-design.md](designs/2026-12-23-platform-architecture-design.md) | 详细架构设计 v1.1：数据流（建档发布/bundle 编译/同步/检索/升级退役/数据所有权）、设备模型字段级定义（Vendor/Category/DeviceModel/ModelVersion/TagTemplate/CommProfile/BusinessProfile/Projection/Document + 校验矩阵 + 数据类型与 OPC UA 映射 + 地址模板）、版本状态机与 content_hash、投影编译、**SQLite + PostgreSQL 双后端（自测以 SQLite 为主）**、技术选型（依赖/配置/错误模型/可观测/测试工具）、同步与检索、REST API、平台单 crate + `dmp-sync` workspace crate、非功能、测试策略、M1–M3 分期、R1–R8 风险 | **部分实施** |
| [2026-12-22-platform-architecture.md](designs/2026-12-22-platform-architecture.md) | 架构与路线：领域模型（Vendor/Category/DeviceModel/ModelVersion/TagTemplate/CommProfile/BusinessProfile/Projection/Document）、版本状态机、投影编译、同步契约（bundle/apply/错误码/`dmp-sync`）、多候选键检索、存储选型（SQLite + PostgreSQL）、API 草案、M0–M3 分期与风险 | **部分实施** |
| [2026-12-23-management-ui-design.md](designs/2026-12-23-management-ui-design.md) | 管理 UI 设计与实施记录：信息架构、关键流程、视觉令牌、页面与状态、组件/交互、可访问性、Vue 3 + Vite 实现与真实 API 联调；配套静态 HTML 原型 `docs/prototypes/management-ui/index.html` | **部分实施**（Vue 3 管理台与 RBAC 已落地；OIDC/真实部署验收待） |

