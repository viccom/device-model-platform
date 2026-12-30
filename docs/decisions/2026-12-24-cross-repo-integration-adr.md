# ADR：device-model-platform 与 iot-script-hub 的跨仓集成（统一门户 / OIDC / 网关聚合）

> **状态**：accepted（2026-12-30 评审：D1/D5/D6/D7 定稿并已回写两仓；**D3/D4 被 iot-fleet 门户决策取代**，见下方回写）
> **日期**：2026-12-24
> **实施**：未开始（按 §7 分期；D3/D4 由 iot-fleet 门户 ADR 接管）
> **代码**：无（本仓不落地；门户与集成层由 iot-fleet 实现）
> **测试**：无
> **遗留**：Hub 补 `x-request-id`（D5）；D2 由网关映射实现（不改本仓内部路由）
> **回写（2026-12-30）**：统一门户决策由 **iot-fleet 仓库** `docs/decisions/2026-12-30-portal-integration.md` 定稿——
> **一个前端（统一 SPA）+ 一个登录（只登 iot-fleet）+ 一个网关（前缀反代，只读 viewer token）**；
> **不做 OIDC、不做 `platform_jwt`、不做 RS256/JWKS**。故本 ADR **D3（OIDC 统一身份）与 D4（门户拓扑二选一）被取代**；
> **D2** 目标不变但改由网关前缀映射实现（**不改本仓内部路由**）；**D1/D5/D6/D7 继续有效**。
> 门户对 DMP 一期**只读**，DMP 侧只需建一个 `viewer` 用户 + 一次性 token 给网关，**后端不改**。
> **关联**：[平台范围/身份/版本](2026-12-22-platform-scope-identity-versioning.md)、[同步消费契约](2026-12-23-sync-consumer-contract.md)、[详细架构设计 v1.1](../designs/2026-12-23-platform-architecture-design.md)、iot-script-hub 仓库 `docs/decisions/2026-12-24-script-hub-service-boundary.md`、rs-iot 仓库 `docs/decisions/2026-12-22-device-model-platform-sync.md`

## 1. 问题

`device-model-platform`（下称 DMP，设备型号库）与 `iot-script-hub`（下称 Hub，Lua 脚本目录/分发）目前是**两个独立服务、两个独立库、两套认证**，各自可独立部署。二者都已被 rs-iot 消费：DMP 输出设备模型投影 bundle，Hub 输出签名脚本索引。

后续要“集成到一个平台”。在动手之前必须钉死：

1. **集成到什么程度**：合并领域模型与数据库，还是保留独立服务、只做对外聚合？
2. **如何共用一套对外入口与登录**，同时不破坏各自“发布后不可变”的治理模型与安全边界？
3. **哪些是集成前必须补齐的接口约定**（前缀、身份、可观测），哪些可以后置？

本 ADR 只回答“如何集成”，**不改变**任一服务的领域模型、同步契约与不可变语义——那些分别以 DMP §四同步契约与 Hub ADR-0001 为准。

## 2. 现状事实（集成摩擦点）

以下为两仓当前真实形态（已核对代码/配置，非推断）：

| 维度 | device-model-platform | iot-script-hub |
|---|---|---|
| 技术栈 | Rust + axum 0.8 + sqlx（SQLite/PG）+ tower-http + tracing | 同左 |
| 路由 | `.nest("/api/v1", …)`，资源在 `/models`、`/versions`、`/vendors`、`/categories`、`/projections`、`/sync/bundle`、`/search`、`/users`、`/audit` | `/api/v1/…` **硬编码**在各 router（`/api/v1/packages/…`、`/api/v1/audit`）+ 只读面 `/catalog/*` |
| 认证 | bootstrap token（`auth.token`）+ `users` 表一次性 Token（hash 存储）；角色 `viewer/editor/admin` | bootstrap token（`auth.token`）+ 配置内 `[[auth.tokens]]`；角色 `viewer/editor/admin`，editor 带 `publisher` 作用域 |
| 错误体 | `{"error":{"code","message","details"}}` | 同形 |
| request-id | 有 `x-request-id` 中间件 | **无** |
| 指标前缀 | `device_model_platform_*` | `ish_*` |
| 监听 | `127.0.0.1:20020` | `127.0.0.1:20030` |
| 数据/库 | 独立 DB，型号/点表/通讯档案 | 独立 DB，发布者/包/版本/artifact |
| 交叉引用 | 型号/品类/厂商为主键 | `applicability.{model,category,vendor}` 为不透明字符串，无跨库外键、无实时校验 |
| 不可变模型 | 版本发布不可变 + `content_hash` 双血缘 | 版本发布不可变 + `manifest_sha256`/`artifact_sha256` + ed25519 索引 |

**直接冲突点**：两边都有 `/api/v1/audit`；Hub 的 `/api/v1/packages` 与 DMP 资源段处于同一 `/api/v1` 命名空间。若在同一域名/网关下直接合并路由，必然撞车。

**方向已有共识**：DMP §D8 与 Hub ADR-0001 §D8 均已写明“未来若需统一入口，采用统一门户 / OIDC / 导航聚合，**不合并领域模型与数据库**”。本 ADR 把该方向落成可执行的集成约定。

## 3. 决策

### D1 保留双服务双库，新增“集成层”；不合并领域模型与数据库

- **不合并**：DMP 与 Hub 继续各自拥有 schema、迁移、发布模型与生命周期。
- 集成方式是新增一个**聚合/门户层**（网关 + 可选 BFF + 统一前端外壳）；两个后端进程、两个 DB 不变。
- 理由：两仓的不可变/哈希/签名/审核模型不同质（声明式型号数据 vs 可执行代码供应链），合并 DB 会强制统一事务与发布节奏，直接侵蚀各自 ADR 的治理承诺。

### D2 路由命名空间化（集成前置项，必须先做）

- 网关按**服务命名空间**分流，各服务 API 收敛到统一前缀段：
  - DMP：`/api/v1/models/*`（含 `versions`/`sync`/`search`/`vendors`/`categories`/`projections`/`users`）
  - Hub：`/api/v1/scripts/*`（`packages`/`audit`）+ 只读面 `/api/v1/scripts/catalog/*` 或保留 `/catalog/*`（见 D2.3）
- Hub 需把当前**硬编码**的 `/api/v1/...` 改为与 DMP 同构的 `.nest(...)` 写法（见 Hub 仓库 src/api/mod.rs、src/api/packages.rs、src/api/audit.rs），使前缀成为部署期可配置项而非散落在各 router。
- `/api/v1/audit` 冲突消解：各自归入命名空间（DMP `/api/v1/models/audit` 或保留 `/api/v1/audit` 而 Hub 走 `/api/v1/scripts/audit`），二选一由评审定，**不得两边都占用根 /api/v1/audit**。
- D2.3 只读分发面：Hub 的 `/catalog/index.json(.sig)` 被 rs-iot 直接消费，**路径稳定性优先**；默认保留独立 `/catalog/*`（可与主 API 不同域名/不同访问策略），不强行并入 `/api/v1`。若并入，需同步改 rs-iot 消费端并更新 Hub API 草案。
- **回写（2026-12-30）**：D2 的**目标保留**（消除 `/api/v1/audit` 冲突、统一入口），但**实现方式改为网关前缀映射**
  （iot-fleet 网关把 `/api/models/*` 映射到 DMP `/api/v1/*`、`/api/scripts/*` 映射到 Hub `/api/v1/*`），
  **不要求改 DMP/Hub 内部路由、不要求 Hub 改 `.nest`**。理由：改内部路由要同步改两仓代码 + 前端 base + 测试，
  收益只是「网关少一层映射」。前面「Hub 需把 `...` 改为 `.nest(...)`」一条**不再要求**。

### D3 统一身份：OIDC 为唯一人类登录，token 仅留机器用途 —— **已被取代（2026-12-30）**

- 引入 OIDC（授权码 + PKCE）作为**人类用户**统一登录；网关完成登录并向下游传递标准化身份。
- **身份映射**：OIDC `sub`（或稳定 claim）作为两库的用户锚点；DMP `users.user_id`、Hub 令牌 `name`/`publisher` 与之对应；审计 `actor` 统一写 `sub`/显示名。
- **角色映射**（两仓已是同名三角色，直接对齐）：OIDC claim/组 → `viewer`/`editor`/`admin`。Hub 的 editor `publisher` 作用域由 OIDC claim（如 `publisher`）承载。
- **token 保留**：DMP `auth.token` 与 Hub `[[auth].tokens]]` 继续作为 **bootstrap/机器** 凭据（`dmp-sync` 同步器、CI、cron）。生产必须走 `DMP_TOKEN`/`ISH_TOKEN` 环境注入，不入库不入仓。
- OIDC 未落地前，集成只做 D2/D5 等无状态项，**不做**“一套登录”承诺。

> **取代（2026-12-30）**：统一登录简化为 **只登 iot-fleet 一处**（iat-fleet 仓库门户 ADR）；
> **不引入 OIDC、不做 `platform_jwt`、不做跨服务角色映射矩阵**。门户网关用 DMP/Hub 的**只读 viewer token** 调用下游。
> 本节其余内容作历史记录保留，不再实施。

### D4 网关与门户拓扑 —— **已被取代（2026-12-30）**

- 一个对外域名 + TLS 终结 + 反向代理（沿用现有 1Panel/OpenResty 模式），按 D2 前缀分流到两个回源进程。
- 统一前端二选一（评审定）：
  - **A. 外壳聚合**：一个门户 SPA 只做导航/鉴权/深链，DMP 管理台与 Hub 商店 UI（P3）各自作为子应用嵌入（微前端或 iframe 隔离）。
  - **B. 合并 SPA**：一个前端工程、两条路由区（`/models/*` 与 `/scripts/*`），后端仍两进程。
- 导航互链：DMP 型号页 ↔ Hub 适用脚本页（`applicability` 深链），符合两仓既有互链设想。
- 门户层**只做展示与转发**：不聚合写事务、不复制领域数据。

> **取代（2026-12-30）**：门户拓扑**定为方案 B（合并 SPA）**，且**由 iot-fleet 承载**（iot-fleet 仓库门户 ADR）：
> 一个 SPA（`/fleet` `/models` `/scripts` 三路由区，DMP/Hub 的 Vue 视图迁入）+ 网关前缀反代 + 单登录。
> **不选** A（iframe 外壳）、**不选**两阶段。本节其余内容作历史记录保留，不再实施。

### D5 可观测与运维统一（低成本、可先做）

- **request-id 统一**：Hub 补齐 `x-request-id` 生成/透传（对齐 DMP 仓库 `src/api/request_id.rs` 的口径），网关保证下游都带同一 id。
- **指标前缀保留**：DMP `device_model_platform_*`、Hub `ish_*` 不变（已不重叠）；若同一 Prometheus 抓取，按 job 区分，**不改名**避免历史断点。
- **日志/追踪**：统一 `request_id`、`actor`、`service` 字段；两服务均为 tracing JSON 可选。
- **审计视图**：门户层可做跨服务审计聚合**只读**视图，但审计事实仍各自落库，合并库外不建立联合事务。

### D6 交叉引用保持不透明字符串

- Hub `applicability.{model,category,vendor}.id` 继续是 DMP 的 `model_code`/`category_id`/`vendor_id` 的**不透明字符串引用**；V1 集成层**不**建跨库外键、**不**做实时校验。
- 门户层可做“引用完整性提示”（软链接/悬空提示），但**不是**写入门禁；真正的强校验（若需要）另立 ADR。

### D7 集成层不变量

- 不得跨服务事务；不得让 Hub 直读 DMP 库或反之；不得因集成改变任一服务的不可变/哈希/签名语义。
- 网关不得改写请求体语义；鉴权只做“验证 + 注入标准身份头”，业务授权仍由各服务按自身角色矩阵裁决。

### D8 演进边界

- V1 集成 = **同一入口 + 统一登录 + 统一导航 + 统一可观测**，后端双进程双库。
- 何时考虑更深度合并：只有当出现**跨服务的强一致事务**或**共享领域实体**需求时才重新评估；即便如此，首选也是“新服务 + 各自 API”，而不是把两个领域塞进一个 schema。

## 4. 备选与否决

| 备选 | 做法 | 否决理由 |
|---|---|---|
| A. 合并为单进程单库 | 一个 Rust 服务承载设备模型 + 脚本目录 | 强行统一两套不可变/签名/审核与发布节奏；安全面（私钥、供应链）与声明式数据耦合；回滚粒度变粗 |
| B. 同仓多 crate（不合并 DB） | 两域放同一 git 仓库、共享工程设施 | 仓内边界易腐化；部署仍可分开但工程耦合上升；收益主要是“少一套 CI”，不足以抵消 |
| C. 双服务 + 聚合门户（本 ADR） | 独立进程/DB，新增网关/BFF/OIDC 与统一前端 | ——（推荐） |

## 5. 风险与缓解

| 风险 | 影响 | 缓解 |
|---|---|---|
| 路由命名空间未先定，网关撞车 | 集成后 4xx/串路由 | 先做 D2，Hub 前缀改可配置；加网关级路由契约测试 |
| OIDC 引入后角色/作用域错配 | 越权或误拒 | 角色映射表 + 两仓权限矩阵 e2e；先只读演练再放开写 |
| 双服务审计/身份不一致 | 溯源困难 | 统一 `sub`/`actor`/`request_id`；审计只读聚合视图 |
| 门户层被要求做写事务 | 引入分布式事务 | D7 明确禁止；写操作仍直达原服务 |
| Hub `/catalog/*` 路径被动 | 断掉 rs-iot 消费端 | 只读面路径稳定性优先；如需变更走契约变更流程并改 rs-iot |
| 集成导致发布耦合 | 一改全停 | 两服务独立发布/回滚；门户层无状态可随时弃用 |

## 6. 触发重新评估的条件

- 出现跨服务的强一致事务或共享领域实体 → 新 ADR。
- 需要脚本包与设备模型强绑定（平台侧校验 `applicability`）→ 新 ADR，评估实时调用或离线校验。
- 出现第二个独立消费方 → 扩展投影与聚合，不改本 ADR。
- 单点登录无法用 OIDC 覆盖（如需 LDAP/SAML 直连）→ 扩展身份适配层，不改 D2/D7。

## 7. 分期（评审通过后）

| 阶段 | 内容 | 验收 |
|---|---|---|
| P0 命名空间与可观测 | Hub 前缀改 `.nest` 可配置；消解 `/audit` 冲突；Hub 补 `x-request-id` | 网关路由契约测试；两服务 `/metrics` 同抓取 | 
| P1 统一登录 | 引入 OIDC；两库身份/角色映射；token 退为机器用途 | 两仓权限矩阵 e2e 在 OIDC 下复跑 | 
| P2 门户聚合 | 统一入口与导航；DMP↔Hub 深链；前端外壳或合并 SPA | 主流程 e2e（找型号→找脚本→复制命令） | 
| P3 统一运维视图 | 跨服务审计只读聚合、统一仪表盘 | 审计 actor/request-id 可跨服务关联 | 

评审通过后，本 ADR 状态转 `accepted` 并按上表拆分到两仓的实施计划；契约级别的改动（如 Hub 前缀/`/catalog` 变更）需同步更新 Hub API 草案与 rs-iot 消费端文档。

## 8. 关联文档

- [平台范围/身份/版本](2026-12-22-platform-scope-identity-versioning.md)
- [同步消费契约](2026-12-23-sync-consumer-contract.md)
- [详细架构设计 v1.1](../designs/2026-12-23-platform-architecture-design.md)
- iot-script-hub 仓库 `docs/decisions/2026-12-24-script-hub-service-boundary.md`
- iot-script-hub 仓库 `docs/designs/2026-12-24-script-hub-api-draft.md`
- rs-iot 仓库 `docs/decisions/2026-12-22-device-model-platform-sync.md`
