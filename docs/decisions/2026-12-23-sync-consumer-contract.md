# 同步消费契约：hash 校验位置、rs-iot 模型字段与替换式 adopt

> **状态**：partially-implemented（契约已定稿；rs-iot 消费侧 P0–P3 契约级已落地；平台同步器 CLI/RBAC/UI 与真实部署联调待实施）
> **日期**：2026-12-23
> **实施**：2026-12-23 完成契约定稿；同日 rs-iot 消费侧 P0/P1 落地（`provenance`/`semantic`/`comm_profiles`/`business_fields`、`set_models_batch`、`model/sync.rs`、`routes_sync` 五端点、只读闸、`model_sync_e2e`），随后完成 P2（前端只读态/升级向导 + `devreg/retarget`）、平台 `server.public_url` → `provenance.source_url`，以及 P3 契约级联调（平台 TestApp 实际 `rs-iot-edge@3` bundle 快照 → rs-iot apply/status golden；MCP 平台元数据原样透传）
> **代码**：`src/projection/mod.rs`（bundle 编译）；消费侧在 rs-iot 仓库（跨仓）：`model/types.rs`、`model/store.rs`、`model/sync.rs`、`api/routes_sync.rs`、`api/routes_model.rs`、`api/routes_discovery.rs`
> **测试**：rs-iot 仓库（跨仓）的 model_sync_e2e.rs、model_sync_projection_e2e.rs、sync_projection.json 与 model/sync.rs 内单测；本仓 `src/projection/mod.rs` 内 bundle golden 测试、`tests/m2_versions.rs` 的 source_url/content_hash 断言
> **遗留**：平台同步器 CLI、RBAC/OIDC、管理 UI、真实部署人工联调（现场 bundle 下发 + rs-iot sync/status 核对）
> **关联**：[平台范围/身份/版本](2026-12-22-platform-scope-identity-versioning.md)、[BusinessProfile/Document V1](2026-12-23-business-profile-document-v1.md)、[架构与路线](../designs/2026-12-22-platform-architecture.md)、[详细架构设计 v1.1](../designs/2026-12-23-platform-architecture-design.md)
> **消费方**：rs-iot 仓库 `docs/decisions/2026-12-22-device-model-platform-sync.md` 与 `docs/designs/2026-12-22-device-model-platform-sync-plan.md`

## 1. 问题

把平台 bundle 交给 rs-iot 消费前，必须钉死三件会影响不可变性与兼容性的事：

1. `content_hash` 在哪一端、对哪份 JSON 计算与复核；
2. 平台编译模型里的 `comm_profiles` / `business_fields` 与 rs-iot `DeviceModel` 的关系；
3. `sync/adopt` 如何与 `model_id = <model_code>@<revision>`、`content_hash` 不可变性共存。

## 2. 决策

### D1 `content_hash` 口径与校验位置

- 平台 `content_hash = sha256(canonical_json(model_json_without_provenance))`，其中 `canonical_json` 为对象键字典序、数组保序、无多余空白。
- **校验位置**：同步器对平台返回的**原始 bundle JSON** 复核 `content_hash`；rs-iot 在 `sync/apply` 与 `sync/adopt` 入口对请求中的**原始模型 JSON** 再复核一次。
- **rs-iot 不基于本地序列化重算**：rs-iot 的 `DeviceModel` 序列化会给缺省可选字段补 `null`、`TagProps` 含 `desc/unit/owner_inst`，与平台编译 wire 不同；`provenance.content_hash` 按平台 hash 原样保存，仅用于同 revision 幂等/冲突比较。
- 同一 `(model_code, revision, projection)` 的 hash 不因 `attachments`（资料/profile 定义）变化而变化（见 BusinessProfile/Document ADR）。

### D2 rs-iot 消费模型字段

rs-iot `DeviceModel` 增加以下可选字段（`serde(default, skip_serializing_if = "Option::is_none")`，存量本地模型序列化逐字节不变）：

| 字段 | 用途 |
|---|---|
| `provenance` | 平台来源与治理信息（`source/source_id/source_version/source_revision/projection/synced_at/content_hash/source_url?`）；配置 `server.public_url` 时平台写入 `/api/v1/models/<model_code>` |
| `comm_profiles` | 平台通讯档案数组，rs-iot 只保存/透传，不参与运行时装配 |
| `business_fields` | 平台业务扩展字段数组，rs-iot 只保存/透传，不参与运行时装配 |

`TagTemplate` 增加可选 `semantic`（品类级语义点 id，rs-iot 只透传不解释）。

- `DeviceModel.extra` 仍只允许 `x_*` 键；平台 wire 的已知字段必须全部落到具名字段，不能落入 `extra`。
- envelope 的 `attachments`（documents / business profiles 定义）在 V1 **不进入 rs-iot**，rs-iot 只消费 `models[]`。

### D3 `sync/adopt` = 显式替换式收编

- `adopt` 只针对**已存在的本地记录**，且要求 `model_id == <source_id>@<source_revision>`（平台形态 id）。
- 请求携带平台 bundle 中该模型的完整 JSON（含 provenance）；rs-iot 按 D1 复核原始 JSON hash、做结构校验、校验引用设备在新模型下仍合法（params 齐套、overrides ∈ tags），全部通过后用平台模型**替换**本地记录并挂 provenance。
- 替换后本地内容 = 平台编译模型；后续 `apply` 看到同 hash → `skipped`，不会出现 adopt 后立即 `immutability_violation`。
- 旧本地模型若 id 不是 `code@revision`（如 `vx_dtz341`）：不原地改名；保留为本地模型。迁移路径 = 平台建对应 `code@rev` 模型 → 同步 → 显式 `devreg/retarget` 指向新 id（P2）。
- 已托管记录再次 `adopt` → 409 `platform_managed`；不存在的本地记录 → 404。

### D4 `detach` / `retire` / `status`

- `detach`：摘掉 provenance，保留 `model_id` 与内容，转为本地可编辑副本。
- `retire`：仅平台托管记录；有设备引用 → 409（附引用设备列表）；无引用 → 删除并刷新 effective 缓存。
- `status`：回读托管记录的 `model_id/source_id/source_revision/source_version/projection/synced_at/content_hash`。

### D5 旧版本兼容与回滚

- 新增字段全部可选 + 空不序列化；旧本地模型读入/写回逐字节不变，无 lux 迁移。
- `model_id` 含 `@` 合法（rs-iot `valid_id` 允许，且无代码按 `@` 解析 model_id）。
- 旧二进制读新数据：`provenance`/`comm_profiles`/`business_fields`/`semantic` 落入 `extra`；运行期读/展开不校验模型，可继续采集；对平台托管记录的写入会被旧 `validate_model` 的 `x_` 键检查安全拒绝。旧二进制没有只读闸——平台同步启用期间不要回滚旧二进制做写入。

## 3. 兼容性结论

- **旧数据**：零迁移；本地模型行为、wire 字节不变。
- **架构/插件**：`provenance`/`semantic`/`comm_profiles`/`business_fields` 只在模型元数据面；`expand` 仍输出 `DeviceSpec`/`ChildSpec`，插件契约不变。
- **不可变**：apply 仅增不改；adopt 是显式替换；同 revision 不同 hash 一律 409 `immutability_violation`。

## 4. 关联文档

- 同步契约权威源：[2026-12-22-platform-architecture.md](../designs/2026-12-22-platform-architecture.md) §四
- 业务子集与资料：[2026-12-23-business-profile-document-v1.md](2026-12-23-business-profile-document-v1.md)
- 详细设计：[2026-12-23-platform-architecture-design.md](../designs/2026-12-23-platform-architecture-design.md)
