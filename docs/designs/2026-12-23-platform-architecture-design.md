# 设备模型平台架构设计 v1.1

> **状态**：partially-implemented（M1–M2 已落地；M3 第一切片、`dmp-sync` CLI、RBAC、request_id、审计查询、`/metrics` 与管理 UI 已落地；OIDC/密码登录与真实部署验收待实施）
> **日期**：2026-12-23
> **实施**：2026-12-23 完成 M1–M2：目录 CRUD、候选键检索、ETag 乐观锁、ModelVersion 生命周期（draft/publish/retire）、content 快照与 sha256、Projection 编译、bundle 端点、Modbus/OPC UA 地址校验器；M3 第一切片完成 BusinessProfile/Document CRUD、发布冻结与投影可选应用；同日完成 `dmp-sync`（workspace 独立 crate：bundle 拉取、schema/hash 预校验、原样 apply、重试与 JSON 摘要）；2026-12-24 完成 Vue 3 管理 UI 与真实 SQLite 联调；SQLite 自动化门禁全绿，PostgreSQL 冒烟测试已提供但因本机未配置 PG 尚未实跑
> **代码**：`src/config.rs`、`src/error.rs`、`src/domain/`、`src/store/`、`src/projection/`、`src/api/`、`src/main.rs`、`crates/dmp-sync/src/lib.rs`、`crates/dmp-sync/src/main.rs`
> **测试**：`tests/api_e2e.rs`、`tests/m1_regressions.rs`、`tests/m2_versions.rs`（版本生命周期/发布校验/投影 golden/规则筛选/退役过滤）、`tests/m3_profiles_documents.rs`（业务子集/资料/投影开关）、`tests/sync_cli_contract.rs`（双实现 hash 锁定）、`crates/dmp-sync/tests/sync_e2e.rs`（同步器全链路/失败/重试）、`tests/pg_smoke.rs`（`DMP_TEST_PG_URL` 门控）
> **遗留**：OIDC/密码登录、真实部署人工联调与现场验收
> **决策**：[2026-12-22-platform-scope-identity-versioning.md](../decisions/2026-12-22-platform-scope-identity-versioning.md)（D1–D6）、[2026-12-23-business-profile-document-v1.md](../decisions/2026-12-23-business-profile-document-v1.md)（M3 第一切片）
> **总览与契约**：[2026-12-22-platform-architecture.md](2026-12-22-platform-architecture.md)（同步契约 §四 的权威源）
> **消费方**：rs-iot 仓库 `docs/decisions/2026-12-22-device-model-platform-sync.md`
> **说明**：本文是详细架构设计；方向与契约以决策文档和 2026-12-22 总览为准。本版按 2026-12-23 审核意见细化：数据流、设备模型字段与校验、技术选型；存储定为**初版同时支持 SQLite 与 PostgreSQL，自动化测试以 SQLite 为主**。

## 0. 审核状态与已裁决

**已裁决（2026-12-23 审核）**

| # | 事项 | 结论 |
|---|---|---|
| A1 | 存储 | **初版同时支持 SQLite 与 PostgreSQL**；默认自测全部跑 SQLite，PG 走环境门控的可选集成测试 |

**按建议展开（如无异议即按此实施）**

| # | 事项 | 本版建议 |
|---|---|---|
| A2 | 同步方向 | 边缘侧主动拉取 bundle（平台无需入站可达边缘） |
| A3 | 代码组织 | 平台服务单 crate + 分层模块（domain/store/projection/search/api）；同步器为独立 `crates/dmp-sync` crate |
| A4 | 业务子集 BusinessProfile | 进领域模型，落地排 M3 |
| A5 | 认证 | V1 单租户 API Token + 反向代理 TLS；用户/RBAC/OIDC 排 M3 |
| A6 | 资料 Document | V1 只存外链 + 校验和，不托管文件本体 |

## 1. 目标与非目标

### 1.1 目标

- 建一个**版本化的工业设备型号库**：一个模型描述一批档案基本相同的设备（某厂某型号某年款），覆盖厂商、品类、型号、年款版本、点表、通讯档案、业务子集、资料引用。
- 用一组**全局唯一候选键**快速定位型号（`model_code`、厂商型号、标准码、别名、OEM 等价）。
- 向 rs-iot 等消费方输出**确定性的编译产物**（命名投影 bundle），让边缘侧「建设备即接入」。
- 型号版本发布后**不可变**；历史版本可并存、可升级、可回滚。
- 全流程可审计：谁在什么时候改了什么，发布的 content hash 是多少。

### 1.2 非目标

- 设备资产管理（EAM）：不管单台设备的序列号、条码、位置、维修记录。
- 采集运行时、协议主站/从站实现、历史存储、报警判定。
- 条码 / 序列号解析与管理（平台只提供多快捷方式检索）。
- 完整 OPC UA DI / Companion Spec 实现。
- 多租户 SaaS（V1 单租户；架构留扩展点）。

## 2. 设计原则

1. **型号 ≠ 设备个体**：平台管型号与年款；设备个体归 rs-iot / 现场。
2. **发布不可变**：已发布版本只读；修改 = 新 revision；revision 单调不复用。
3. **全量模型 + 命名投影**：平台维护全量；消费方各取裁剪后的投影；投影版本化。
4. **契约优先**：bundle 是唯一对外交付物；消费方不消费平台内部 schema。
5. **声明式 + 确定性编译**：同输入必得同输出（规范化 JSON、稳定键序、content_hash）。
6. **单一权威源**：每类事实只在一处定义；其他位置只引用。
7. **最小核心**：V1 不加多租户、工作流引擎、插件系统；扩展走 `x_` 键。
8. **数据与资料分离**：结构化模型入库；说明书/接线图等只存引用与校验和。
9. **双后端、单测试面**：SQLite 与 PG 同一逻辑模型；自动化测试只跑 SQLite，PG 作为可选集成门。

## 3. 系统上下文与部署

```text
                 ┌──────────────────────────────┐
   建模/审核人员 ──▶│  device-model-platform        │
   （REST / 后续 UI）│  ├─ domain  纯领域与校验       │
                 │  ├─ store   SQLite / PostgreSQL │
                 │  ├─ projection 投影编译         │
                 │  ├─ search   候选键检索         │
                 │  └─ api     axum REST           │
                 └───────────┬──────────────────┘
                             │ GET /api/v1/sync/bundle（HTTPS，出站拉取）
                             ▼
                 ┌──────────────────────────────┐
   现场/边缘      │  同步器（sync agent）           │
   （rs-iot 旁）  │  拉取 → 校验 → 调本地 rs-iot    │
                 │  POST /api/v1/sync/apply        │
                 └───────────┬──────────────────┘
                             ▼
                 ┌──────────────────────────────┐
                 │  rs-iot（消费方，只读）          │
                 │  devmodels 平台托管 / devreg 本地│
                 └──────────────────────────────┘
```

- 平台是**中心服务**：单进程二进制 + 一个数据库（SQLite 文件或 PG 实例）；默认监听 `127.0.0.1`，由反向代理提供 TLS。
- 平台**不直连** rs-iot，也不访问 rs-iot 的 lux；交付只走 bundle。
- 同步器 `dmp-sync` 是独立 CLI crate（不嵌入平台或 rs-iot），负责拉取、校验、重试、调用本地 rs-iot 的 `sync/apply`。
- 管理前端（Vue 3 + Vite，后续）只调平台 REST，不碰数据库。

## 4. 数据流

### 4.1 建档与发布（写路径）

```text
POST /vendors, /categories, /models        元数据入库（model_code 平台签发）
        │
        ▼
POST /models/{code}/versions               新建 draft（revision = max+1，事务内分配）
        │
        ▼
PUT  /models/{code}/versions/{rev}         编辑 content_json（仅 draft；If-Match 乐观锁）
        │
        ▼
POST /models/{code}/versions/{rev}/publish 校验 → 冻结 → content_hash → published → audit
        │
        ▼
POST /models/{code}/versions/{rev}/retire  retired（保留，不硬删）
```

发布校验顺序（任一失败拒绝发布，draft 保持可改）：

1. **结构校验**：字段类型、必填、长度、slug/正则。
2. **版本不变量**：tag 名唯一、comm `profile_id` 唯一、params 名唯一、`semantic` 格式。
3. **引用校验**：`addr_template` 的 `{param}` ⊆ `params`；`semantic` 若声明则必须在品类语义点目录内（或标记为 vendor 扩展语义）。
4. **类型校验**：`data_type` ∈ 规范类型集。
5. **地址模板语法**：`{name}` 占位符 + `+N` 偏移可解析（复用 rs-iot `model::addr` 同口径）。
6. **协议档案校验**：`protocol` ∈ 支持集合；`transport` 与序列化参数匹配（rtu 必须有 `serial`）。
7. **规范化 + 哈希**：`content_hash = sha256(canonical(content_json))`。
8. **事务落库**：状态置 `published`，写 `published_at` 与 audit。

### 4.2 Bundle 编译（读路径）

```text
GET /api/v1/sync/bundle?projection=rs-iot-edge@3&models=acme-dtz341@3,...
        │
        ▼
读取已发布版本（显式 model@revision，或按 model 取最新 published）
        │
        ▼
（M3）应用 BusinessProfile：select 裁剪 + extend 附加
        │
        ▼
应用 Projection 规则：字段白名单 / x_* / comm_profiles
        │
        ▼
逐模型规范化 → 计算 content_hash（不含 provenance）
        │
        ▼
组装 envelope：{ schema, projection, generated_at, models[] }
```

- `generated_at` 只在 envelope，不参与 content_hash。
- 同一 `(model@revision, projection)` 的输出字节必须稳定（golden 测试锁定）。
- 未发布 / 已退役版本默认不进入 bundle；`include_retired=true` 仅用于审计/迁移场景。
- 型号级 `deprecated` 只是治理标记（不推荐新建设备），**不**自动从 bundle 排除：存量设备仍可能 pin 其已发布版本，新站点全量同步需要能解析这些型号。需要下架时走版本 `retire`，由 `include_retired` 显式控制。

### 4.3 同步（平台 → 边缘 → rs-iot）

```text
[platform]   GET /api/v1/sync/bundle?projection=rs-iot-edge@3&models=...
                    │  TLS
                    ▼
[sync agent] 校验 envelope.schema → 逐模型对原始 JSON 校验 content_hash → POST 本地 rs-iot /api/v1/sync/apply
                    │
                    ▼
[rs-iot]    入口再校验原始 JSON hash → 按 model_id（code@revision）幂等插入：applied / skipped / 409
            → set_models_batch（单次 cache::reload）→ 设备 devreg pin 到该版本
```

- **同步器实现**：`crates/dmp-sync` 二进制 `dmp-sync`；平台 URL/token、projection、可选 models/vendor/category/include_retired、rs-iot URL/token 均由参数或 `DMP_SYNC_*` 环境变量提供。
- **先校验后 apply**：同步器先验证 envelope `schema == 1`、bundle `projection` 与请求一致、每个模型 `model_id == source_id@source_revision` 且 `provenance.projection` 与 envelope 一致、每个模型 `content_hash`（对原始模型 JSON 去 `provenance` 复算），全部通过后才把平台原始 bundle 字节 POST 给 rs-iot；schema/hash/provenance 一致性失败不会触达 rs-iot，也不重试。
- **apply 报告集合校验**：rs-iot 返回的 `applied ∪ skipped` 必须与 bundle 的 `model_id` 集合精确一致；重复条目、遗漏或未知 id 一律失败，不能只比对数量。
- **重试语义**：仅传输错误、408、429、5xx 重试（默认初始尝试 + 3 次，指数退避）；其它 4xx 立即失败。POST 重试依赖 rs-iot 的幂等 `apply`。
- **输出**：成功 stdout 输出 JSON 摘要（projection/fetched/applied/skipped）；失败 stderr 输出 JSON 错误并非零退出；不打印 token。
- **无反向写**：V1 rs-iot 不向平台回写任何数据（发现队列、现场覆盖都不上传）。
- 平台不可达时，rs-iot 继续用已物化的模型运行；同步器重试即可。
- `retire` 只改平台状态；rs-iot 侧按引用守卫决定能否删除（有设备引用 → 409）。
- **hash 校验口径**：`content_hash` 只对平台编译模型 JSON（去 provenance）计算；同步器与 rs-iot 均对原始 JSON 复核，rs-iot 不基于本地序列化重算。
- **adopt**：仅对已存在且 `model_id == source_id@revision` 的本地记录做替换式收编（平台模型替换本地内容 + 引用设备预检）；旧本地 id 不原地改名。
- **rs-iot 字段**：`DeviceModel` 增加可选 `provenance`/`comm_profiles`/`business_fields`，`TagTemplate` 增加可选 `semantic`；`attachments` 不进 rs-iot V1。

### 4.4 检索路径

```text
q / vendor_id / category_id
        │
        ▼
归一化（trim、ASCII 小写折叠、统一连字符）
        │
        ├─▶ 精确候选键：model_code / vendor_model_no（model_no + vendor_id）/ model_identifiers / aliases / OEM 等价
        │        ├─ 1 条 → unique
        │        ├─ 多条 → ambiguous（附 matched_on 与 score）
        │        └─ 0 条 → 继续
        └─▶ 名称/描述模糊：compact(列) LIKE ESCAPE（忽略大小写、空格、`_`、`-`；对 `%`/`!` 做 LIKE 转义；V1，FTS 后续）
                 ├─ 有 → ambiguous / unique
                 └─ 无 → none
```

### 4.5 升级与退役路径

1. 平台发布 `acme-dtz341@4`；旧 `@3` 仍存在。
2. 同步器拉取新 bundle（含 @4，或按需带 @3）。
3. rs-iot 同时持有 @3 与 @4；设备仍 pin @3，行为不变。
4. 运维显式执行 `POST /api/v1/devreg/retarget`（批量把设备从 @3 指向 @4）；运行中的采集实例需重启才按新点表展开。
5. 平台 `retire` @3；rs-iot 在有设备引用时拒绝删除。

### 4.6 数据所有权（单一方向）

| 数据 | 所有者 | 平台是否可写 | rs-iot 是否可写 |
|---|---|---|---|
| 厂商 / 品类 / 型号 / 版本 / 投影 / 资料引用 | 平台 | 是 | 否 |
| `devmodels`（平台托管） | 平台（物化到 rs-iot 只读） | 是（经同步） | 否（只读闸） |
| `devmodels`（本地自建） | rs-iot | 否 | 是 |
| `devreg` / `DeviceBinding` / 采集实例 | rs-iot / 现场 | 否 | 是 |

## 5. 领域模型（细化）

### 5.1 实体总表

| 实体 | 主键 | 归属聚合 | 说明 |
|---|---|---|---|
| Vendor | `vendor_id` | 目录 | 厂商主数据 |
| Category | `category_id` | 目录 | 树形品类；语义点目录挂此 |
| DeviceModel | `model_code` | 目录 | 型号元数据 |
| ModelVersion | `(model_code, revision)` | 版本 | 点表 + 通讯档案的快照 |
| TagTemplate | 版本内 `name` | 版本（content_json） | 点位模板 |
| CommProfile | 版本内 `profile_id` | 版本（content_json） | 通讯档案 |
| BusinessProfile | `(model_code, profile_id)` | 业务 | 业务子集/扩展 |
| Projection | `(name, version)` | 分发 | 全局命名投影 |
| Document | `doc_id` | 目录 | 资料引用（外链） |

### 5.2 字段级定义

#### Vendor（厂商）

| 字段 | 类型 | 必填 | 约束 |
|---|---|---|---|
| `vendor_id` | string | 是 | slug `^[a-z][a-z0-9-]{1,63}$`，不可变 |
| `name` | string | 是 | 1..128 字符 |
| `aliases` | string[] | 否 | 归一化后唯一 |
| `desc` | string? | 否 | |
| `extensions` | map | 否 | 键 `^x_[A-Za-z0-9_]+$` |
| `created_at` / `updated_at` | i64 | 是 | Unix 秒 |

#### Category（品类）

| 字段 | 类型 | 必填 | 约束 |
|---|---|---|---|
| `category_id` | string | 是 | slug，不可变 |
| `parent_id` | string? | 否 | 自引用；写入时环检测；深度 ≤ 8 |
| `name` | string | 是 | 1..128 |
| `desc` | string? | 否 | |
| `semantic_tags` | SemanticTag[] | 否 | 品类级语义点目录 |
| `extensions` | map | 否 | `x_*` |
| `created_at` / `updated_at` | i64 | 是 | |

`SemanticTag = { semantic_id, name, data_type?, unit?, desc? }`，`semantic_id` 形如 `meter.voltage_a`，`^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+$`。

#### DeviceModel（型号）

| 字段 | 类型 | 必填 | 约束 |
|---|---|---|---|
| `model_code` | string | 是 | slug `^[a-z][a-z0-9-]{1,63}$`，全局唯一、不可变、永不复用 |
| `vendor_id` | string | 是 | FK → Vendor |
| `category_id` | string | 是 | FK → Category |
| `model_no` | string | 是 | 厂商型号；`(vendor_id, model_no)` 唯一 |
| `name` | string? | 否 | 展示名 |
| `desc` | string? | 否 | |
| `identifiers` | ModelIdentifier[] | 否 | 候选唯一键（见 5.7） |
| `aliases` | string[] | 否 | 别名；归一化后唯一 |
| `oem_equivalents` | string[] | 否 | 等价 `model_code`（OEM/贴牌） |
| `doc_refs` | string[] | 否 | **已废弃**：非空值拒绝；资料统一走 `/api/v1/documents` |
| `status` | enum | 是 | `active` / `deprecated`，默认 `active` |
| `extensions` | map | 否 | `x_*` |
| `created_at` / `updated_at` | i64 | 是 | |

`ModelIdentifier = { scheme, issuer, value, note? }`；`scheme ∈ vendor_model | gtin | industry | legacy`。

#### ModelVersion（年款 / 批次）

| 字段 | 类型 | 必填 | 约束 |
|---|---|---|---|
| `model_code` | string | 是 | FK → DeviceModel |
| `revision` | u64 | 是 | ≥1，同一型号内单调递增、不复用 |
| `label` | string? | 否 | 展示，如 `2024 年款` / `HW rev B` |
| `status` | enum | 是 | `draft` / `published` / `retired` |
| `hardware_rev` | string? | 否 | 硬件版本（治理字段，非强约束） |
| `firmware_range` | string? | 否 | 固件基线范围 |
| `compat` | Compat? | 否 | `{ breaking: bool, notes: string }` |
| `content_json` | JSON | 是 | 规范化快照：`params` + `tags` + `comm_profiles` |
| `content_hash` | string | 发布后必填 | `sha256(canonical(content_json))`，hex |
| `created_at` / `updated_at` | i64 | 是 | |
| `published_at` | i64? | 发布后必填 | |
| `retired_at` | i64? | 退役后必填 | |

#### TagTemplate（点位模板，`content_json.tags[]`）

| 字段 | 类型 | 必填 | 约束 |
|---|---|---|---|
| `name` | string | 是 | 版本内唯一；与 rs-iot `valid_id` 同口径（非空、无空白、不含 `. * { } ,`） |
| `semantic` | string? | 否 | 品类语义点 id（`meter.voltage_a`） |
| `data_type` | enum | 是 | 规范类型集（见 5.5） |
| `unit` | string? | 否 | 工程单位 |
| `rw` | enum | 是 | `r` / `rw`，默认 `r` |
| `addr_template` | string? | 否 | 参数化地址；空 = 纯软 tag |
| `props` | Props | 否 | `{ history: bool, deadband: f64? }`，默认 `false/null` |
| `desc` | string? | 否 | |
| `extensions` | map | 否 | `x_*`（透传到 rs-iot `extra`） |

#### CommProfile（通讯档案，`content_json.comm_profiles[]`）

| 字段 | 类型 | 必填 | 约束 |
|---|---|---|---|
| `profile_id` | string | 是 | 版本内唯一（如 `mb-tcp`） |
| `protocol` | enum | 是 | `modbus-tcp` / `modbus-rtu` / `opcua` / `iec104` / `iec101` / `pmu` / `s7` / `s7ppi` / `eip` / `melsec` / `fins` / `dlms` / `dlt645` / `soft` |
| `transport` | enum | 是 | `tcp` / `rtu` / `udp` |
| `serial` | Serial? | rtu 必填 | `{ baud, data_bits, stop_bits, parity }` |
| `addressing` | map<string,string> | 否 | `unit_id` / `ca` / `ioa_base` / `station` 等默认值 |
| `defaults` | map<string,string> | 否 | 协议默认参数 |
| `capabilities` | string[] | 否 | `read` / `write` / `subscribe` |
| `desc` | string? | 否 | |

#### ModelVersion `content_json` 完整示例

```json
{
  "params": [
    { "name": "base", "desc": "寄存器基址", "required": true, "example": "100" }
  ],
  "tags": [
    {
      "name": "ua", "semantic": "meter.voltage_a", "data_type": "f32",
      "unit": "V", "rw": "r", "addr_template": "holding:{base}:f32",
      "props": { "history": true, "deadband": 0.5 },
      "desc": "A 相电压", "x_scale": 0.1
    },
    {
      "name": "energy_total", "semantic": "meter.energy_import",
      "data_type": "f64", "unit": "kWh", "rw": "r",
      "addr_template": "holding:{base}+10:u32", "props": { "history": true }
    }
  ],
  "comm_profiles": [
    {
      "profile_id": "mb-tcp", "protocol": "modbus-tcp", "transport": "tcp",
      "addressing": { "unit_id": "1" },
      "defaults": { "timeout_ms": "1000" },
      "capabilities": ["read", "write"]
    },
    {
      "profile_id": "mb-rtu", "protocol": "modbus-rtu", "transport": "rtu",
      "serial": { "baud": 9600, "data_bits": 8, "stop_bits": 1, "parity": "none" },
      "addressing": { "unit_id": "1" }
    }
  ]
}
```

#### BusinessProfile（业务子集/扩展）

| 字段 | 类型 | 必填 | 约束 |
|---|---|---|---|
| `model_code` | string | 是 | FK → DeviceModel |
| `profile_id` | string | 是 | 型号内唯一 |
| `name` | string | 是 | |
| `select` | Selector[] | 否 | 选择 tag/semantic；`["*"]` = 全量 |
| `extend` | BusinessField[] | 否 | 附加业务字段（不覆盖基础语义） |
| `status` | enum | 是 | `draft` / `published` |
| `desc` | string? | 否 | |
| `edit_version` | i64 | 是 | 草稿乐观锁；发布后冻结 |
| `published_at` | i64? | 发布后必填 | |

#### Projection（消费投影）

| 字段 | 类型 | 必填 | 约束 |
|---|---|---|---|
| `name` | string | 是 | 全局唯一（如 `rs-iot-edge`） |
| `version` | u64 | 是 | 单调 |
| `output_schema` | u32 | 是 | 产物 schema 版本（如 1） |
| `rules_json` | JSON | 是 | 字段白名单 / `x_*` / 通讯档案 / 文档开关 |
| `status` | enum | 是 | `draft` / `published` |
| `content_hash` | string? | 发布后必填 | |

#### Document（资料）

| 字段 | 类型 | 必填 | 约束 |
|---|---|---|---|
| `doc_id` | string | 是 | 平台生成 |
| `owner_type` | enum | 是 | `vendor` / `model` / `version` |
| `owner_id` | string | 是 | 对应主键 |
| `doc_type` | enum | 是 | `datasheet` / `manual` / `wiring` / `protocol` / `certificate` / `other` |
| `title` | string | 是 | |
| `version` | string? | 否 | 文档版本 |
| `lang` | string? | 否 | `zh-CN` / `en` 等 |
| `uri` | string | 是 | 仅 `http://` / `https://` |
| `checksum` | string? | 否 | `sha256:...` |
| `notes` | string? | 否 | |
| `edit_version` | i64 | 是 | 乐观锁 |

### 5.3 关系与聚合边界

```text
Vendor ──1:n── DeviceModel ──1:n── ModelVersion ──┬── TagTemplate (in content_json)
                    │                             └── CommProfile (in content_json)
                    ├── n ModelIdentifier / alias / OEM 等价
                    ├── n BusinessProfile
                    └── n Document（owner=model）

Category（树）──1:n── DeviceModel
Projection ──(rules)──▶ 编译输出（不持久保存中间产物，按需生成）
```

- **聚合根**：Vendor、Category、DeviceModel、ModelVersion、BusinessProfile、Projection、Document。
- **ModelVersion 是事务边界**：`content_json` 整体读写；发布后冻结。
- **Projection 不存编译产物**：每次按需编译（可加缓存，但以 content_hash 为键）。

### 5.4 校验矩阵（发布时）

| 检查 | 规则 | 错误码 |
|---|---|---|
| slug | `vendor_id/category_id/model_code` 匹配 `^[a-z][a-z0-9-]{1,63}$` | `validation_failed` |
| 唯一性 | `(vendor_id, model_no)`、`model_code`、`(model_code, revision)` | `conflict` |
| tag 名 | 版本内唯一；非空、无空白、不含 `. * { } ,` | `validation_failed` |
| params | 声明名唯一；`addr_template` 占位符 ⊆ params | `validation_failed` |
| 语义点 | `semantic` 格式合法；若品类目录有定义则匹配类型/单位（warn 或 error 可配） | `validation_failed` |
| 数据类型 | ∈ 规范类型集（5.5） | `validation_failed` |
| 地址模板 | `{name}` / `+N` 语法合法；整数偏移可解析 | `validation_failed` |
| 通讯档案 | `profile_id` 唯一；protocol/transport 合法；rtu 必须有 serial | `validation_failed` |
| 扩展键 | `^x_[A-Za-z0-9_]+$` | `validation_failed` |
| 状态 | 只有 `draft` 可改；`published`/`retired` 拒绝 | `immutable` |

### 5.5 数据类型与 OPC UA 映射

平台规范类型集与 rs-iot `DataType` 一一对应；到 OPC UA 内建类型为直接映射（供后续导出/映射用）：

| 平台 / rs-iot | OPC UA BuiltIn |
|---|---|
| `bool` | `Boolean` |
| `i16` / `u16` | `Int16` / `UInt16` |
| `i32` / `u32` | `Int32` / `UInt32` |
| `i64` / `u64` | `Int64` / `UInt64` |
| `f32` / `f64` | `Float` / `Double` |
| `string` | `String` |
| `bytes` | `ByteString` |
| `timestamp` | `DateTime` |

> 类型别名不进入存储：导入时归一化（如 `float` → `f32`、`int` → `i32`），无法归一化则拒绝。

### 5.6 地址模板与协议校验

- **语法（V1 强校验）**：与 rs-iot 同口径——`{name}` 占位符替换 + 紧邻占位符的 `+N` 整数偏移；无占位符原样保留。
- **占位符覆盖**：`addr_template` 中出现的每个 `{name}` 必须在 `params` 声明中存在。
- **协议语义（M2 起可选加强）**：按 `CommProfile.protocol` 选择校验器（先做 modbus / opcua；其余协议 V1 只做通用模板校验）。校验器是纯函数，注册在 `domain/addr_validator`。
- **纯软 tag**：`addr_template = None`，不要求 `params`。

### 5.7 标识符、别名与 OEM 等价

- **`model_code`**：平台签发（或管理员指定），全局唯一、不可变、永不复用；也是 rs-iot `model_id` 的 `<model_code>@<revision>` 前半段。
- **`vendor_model_no`**：厂商型号，作用域是 `vendor_id`；`(vendor_id, model_no)` 唯一。
- **`identifiers[]`**：`scheme + issuer + value` 三元组唯一；用于 GTIN、行业标准码、旧型号。
- **`aliases[]`**：自由文本别名，归一化后按 `(alias_norm, model_code)` 唯一；同一型号内重复拒绝，多型号共用别名时检索返回 `ambiguous`。
- **OEM 等价**：`oem_equivalents[]` 指向其它 `model_code`；检索时双向扩展，命中后返回候选并标注 `via: oem`。
- **条码**：不入库、不做单台设备映射；扫码工具解析出候选键后调用检索。

## 6. 版本、状态与不可变性

### 6.1 状态机

```text
ModelVersion:   draft ──publish──▶ published ──retire──▶ retired
Projection:     draft ──publish──▶ published
BusinessProfile: draft ──publish──▶ published
DeviceModel:    active ──deprecate──▶ deprecated
```

- `draft`：可编辑；可删除；可 `publish`。draft 删除后其 revision 号可重新分配（从未发布、消费方不可见）；已发布 revision 永不复用。
- `published`：只读；可 `retire`；不可回退到 draft。
- `retired`：只读；不进入新 bundle（除非显式 `include_retired`）；保留审计。
- `deprecated`（DeviceModel）：治理标记；已发布版本仍进入默认 bundle（见 §4.2），不改变版本状态机。

### 6.2 revision 分配与并发

- 新建 draft：事务内 `SELECT COALESCE(MAX(revision),0)+1 WHERE model_code=?`，靠 `UNIQUE(model_code, revision)` 兜底并发冲突（冲突返回 409，提示重试）。
- 草稿编辑：`If-Match: <edit_version>`（`model_versions.edit_version` 单调递增）；不匹配 → 412。
- 发布：`UPDATE ... SET status='published', content_hash=?, published_at=? WHERE model_code=? AND revision=? AND status='draft'`（行数 0 → 409）。

### 6.3 快照、规范化与哈希

- `content_json` 以**文本**存储（不用 PG `JSONB`——JSONB 会重排键/规范化空白，破坏字节级确定性）。
- 规范化规则：对象键字典序；数组保持声明顺序；字符串原样（不做 Unicode 归一化）；整数按十进制；浮点用最短可回读表示；无多余空白。
- `content_hash = sha256_hex(canonical(content_json))`。
- 发布后 `content_json` 与 `content_hash` 一起冻结；任何修改必须走新 revision。

### 6.4 修订（新版本）

- `POST /models/{code}/versions` 可带 `from_revision`：复制旧版本 content 生成新 draft（revision+1），可改 label/compat；`from_revision` 与 `content` 互斥。
- 旧版本保持可读、可被设备继续 pin；升级由消费方显式选择。

## 7. 投影与编译

### 7.1 投影规则模型

```json
{
  "include": {
    "tags": "all",
    "tag_fields": ["name", "semantic", "data_type", "unit", "rw", "addr_template", "props", "desc"],
    "extensions": ["x_*"],
    "comm_profiles": "all",
    "business_profile": null,
    "embed_business_profiles": false,
    "embed_documents": false
  }
}
```

- `tags`: `"all"` 或显式列表 / 语义点选择器。
- `extensions`: 透传选择器列表，只接受精确键 `x_name` 或前缀 glob `x_prefix*`（默认 `["x_*"]`，空数组 = 不透传）；`x_`、`x_*foo` 等永不匹配或含混的形态在写入时拒绝。
- `comm_profiles`: `"all"` 或指定 `profile_id` 列表。
- `business_profile`: 可选，应用一个已发布的型号级业务子集；见 ADR `2026-12-23-business-profile-document-v1.md`。
- `embed_business_profiles`: 默认 `false`；需要把 profile 定义输出到 envelope `attachments` 时打开（rs-iot 不需要）。
- `embed_documents`: 默认 `false`；需要把厂商/型号/版本资料引用输出到 envelope `attachments` 时打开（rs-iot 不需要）。

### 7.2 编译管线

1. 载入 `ModelVersion`（published）与 `Projection`（published）。
2. （可选）叠加 `BusinessProfile`：`select` 裁剪 tags，`extend` 追加业务字段。
3. 按 `rules` 投影字段；把 `addr_template` 映射为 rs-iot 的 `addr`（同名语义）。
4. 组装 rs-iot `DeviceModel` 形态：`model_id = model_code@revision`、`vendor`、`model_no`、`category`、`params`（仅名字）、`tags`。
5. 规范化 JSON → 计算 `content_hash`（只覆盖模型不可变核心，含 `business_fields`）。
6. 加 `provenance`（`source=platform`、`source_id`、`source_version`、`source_revision`、`projection`、`synced_at`、`content_hash`、`source_url?`）。配置 `[server].public_url` 时写入 `source_url = <public_url>/api/v1/models/<model_code>`；未配置则省略。
   - `source_version` 取版本 `label`（如「2024 年款」），是自由标签**不是 semver**；需要 semver 语义时由平台治理约定，字段本身不做版本比较。
   - `synced_at` = bundle 的 `generated_at`（编译时刻），**不是**消费端实际写入时刻；bundle 缓存后延迟 apply 时二者会偏离。
7. 资料 / profile 定义等可变或可增长信息放入 envelope `attachments`（不进模型 JSON、不进 hash）。
8. 包进 envelope：`{ schema: 1, projection: "name@version", generated_at, models: [...], attachments?: {...} }`。

### 7.3 确定性规则

- 同一 `(model_code, revision, projection)` → 逐字节相同（除 envelope 的 `generated_at` 与 `provenance.synced_at`）。
- 列表顺序 = 声明顺序（不排序 tags，保持作者意图，也保证与 rs-iot 的 `tags` 顺序一致）。
- `content_hash` 基于投影后、去除 `provenance` 的模型 JSON（与 rs-iot 侧复核口径一致）；`attachments` 是非哈希 sidecar，资料更新不会改变模型 hash。

### 7.4 `rs-iot-edge` 投影字段清单

| 字段 | 是否下发 | 说明 |
|---|---|---|
| `model_id` / `vendor` / `model_no` / `category` / `params` / `tags` | 是 | rs-iot `DeviceModel` 既有字段 |
| `tag.name/data_type/unit/rw/addr_template/semantic/props/desc` | 是 | `addr_template` 在 rs-iot 侧叫 `addr` |
| `tag.x_*` | 是（默认） | 走 rs-iot `extra` 透传 |
| `comm_profiles` | 是 | 默认参数，供同步器/运维参考；rs-iot 运行时以 `bind`/`app_config` 为准 |
| `attachments.business_profiles` / `attachments.documents` | 默认否 | 投影显式打开时输出到 envelope，非哈希；rs-iot 默认不消费 |
| `provenance` | 是 | 平台契约字段 |

## 8. 存储与双后端

### 8.1 策略

- **初版同时支持 SQLite 与 PostgreSQL**；启动时按配置 `db.url` 选择后端。
- **自动化测试以 SQLite 为主**：`just check` 只跑 SQLite（临时文件库）；PG 集成测试由 `DMP_TEST_PG_URL` 环境变量门控（见 §15）。
- 两后端共用同一套领域逻辑与仓储接口；连接/事务差异收敛在 `store/db.rs`，SQL 统一使用 `$n` 占位符并保留少量后端分支。

### 8.2 方言差异处理

| 差异点 | SQLite | PostgreSQL | 处理 |
|---|---|---|---|
| 占位符 | `$1..`（SQLite 也接受） | `$1..` | 统一使用 `$n`；M1 实测两后端无需 SQL 改写 |
| 布尔 | INTEGER 0/1 | BOOLEAN | sqlx 映射；DDL 各自声明 |
| 时间 | BIGINT Unix 秒 | BIGINT Unix 秒 | 统一用 `i64`，不用 `TIMESTAMP` 类型 |
| JSON 存储 | TEXT | TEXT（**不用 JSONB**） | 保字节级 `content_hash` |
| 大小写不敏感 | `LIKE`（ASCII） | `ILIKE` | 方言化；或统一用 `LOWER(col) LIKE LOWER(?)` |
| Upsert | `ON CONFLICT ... DO UPDATE` | 同 | 通用 |
| 自增 | `INTEGER PRIMARY KEY` | `BIGSERIAL` / `GENERATED` | DDL 各自声明 |
| 迁移 | `migrations/sqlite/` | `migrations/postgres/` | 两套等价脚本，同一逻辑表 |

### 8.3 迁移

- `sqlx::migrate!` 在编译期嵌入两套迁移；启动时按后端调用对应 `Migrator`。
- 两套迁移必须产生相同的逻辑表/列集合；用“schema 清单”单测（SQLite 实际跑，PG 可选）守护漂移。
- 迁移只向前；不写自动回滚（回滚 = 恢复备份 + 旧二进制）。

### 8.4 表结构（细化）

| 表 | 主键 | 关键列 | 约束/索引 |
|---|---|---|---|
| `vendors` | `vendor_id` | name, aliases_json, desc, extensions_json, edit_version, timestamps | pk |
| `categories` | `category_id` | parent_id, name, desc, semantic_tags_json, extensions_json, edit_version, timestamps | parent FK；`(parent_id, name)` 索引 |
| `device_models` | `model_code` | vendor_id, category_id, model_no, name, desc, doc_refs_json, status, extensions_json, edit_version, timestamps；identifiers / aliases / oem 在规范化子表 | `UNIQUE(vendor_id, model_no)`；`idx(vendor_id)`、`idx(category_id)` |
| `model_identifiers` | `id` | model_code, scheme, issuer, value_norm, note | `UNIQUE(scheme, issuer, value_norm)`；`idx(value_norm)` |
| `model_aliases` | `(alias_norm, model_code)` | model_code, alias_norm | `UNIQUE(alias_norm, model_code)`；`idx(model_code)` |
| `model_versions` | `(model_code, revision)` | label, status, hardware_rev, firmware_range, compat_json, content_json (TEXT), content_hash, edit_version, timestamps | `idx(model_code, status)`；`UNIQUE(model_code, revision)` |
| `tag_index` | `(model_code, revision, tag_name)` | semantic, data_type, unit, rw | 发布时物化；**V1 预留派生索引，当前无读路径**；`idx(semantic)` 供未来语义检索 |
| `business_profiles` | `(model_code, profile_id)` | name, select_json, extend_json, status, desc | |
| `projections` | `(name, version)` | output_schema, rules_json, status, content_hash | |
| `documents` | `doc_id` | owner_type, owner_id, doc_type, title, version, lang, uri, checksum, notes | `idx(owner_type, owner_id)` |
| `audit_log` | `id` | ts, actor, action, entity_type, entity_id, detail_json | `idx(ts)`、`idx(entity_type, entity_id)` |

> `extensions_json` 仅用于不算关系的扩展键；强关系（identifiers/aliases/oem）用独立表保证唯一约束与索引。

### 8.5 SQLite 运行参数

- `PRAGMA journal_mode=WAL; foreign_keys=ON; busy_timeout=5000;`
- 连接池：`max_connections=4`（单写者）；测试可用临时文件库（不用 `:memory:` 多连接池）。
- 备份：应用停写或 `VACUUM INTO`/`.backup` 生成快照。

### 8.6 PostgreSQL 运行参数

- 连接池 `max_connections=10`；TLS 用 rustls（sqlx）。
- 迁移与备份用 `sqlx migrate` / `pg_dump`（运维手册后续补）。

## 9. 技术选型

### 9.1 语言与工具链

- Rust 2021 edition，MSRV 1.96，工具链钉 `1.100.1`（`rust-toolchain.toml`，与 rs-iot 同版）。
- cargo 命令一律 `-j 2`（本机内存约束）。

### 9.2 依赖清单（M1 引入）

| 依赖 | 用途 | 理由 / 备选 |
|---|---|---|
| `axum` 0.8 | HTTP API | 与 rs-iot / simulator-v2 同栈；tokio 原生 |
| `tokio` 1 | 异步运行时 | 生态标准 |
| `serde` + `serde_json` | JSON 编解码 | 规范库；`serde_json::Map` 默认 BTreeMap 便于规范化 |
| `sqlx` 0.8（`sqlite` + `postgres` + `runtime-tokio` + rustls TLS） | 数据库与迁移 | 异步、轻量、无 ORM 魔法；不用 `Any` 驱动（类型/JSON 保真差） |
| `thiserror` 2 | 库错误 | 与 rs-iot 一致 |
| `anyhow` 1 | 二进制错误 | 仅 `main`/启动路径 |
| `tracing` + `tracing-subscriber` | 结构化日志 | 与 rs-iot 一致 |
| `sha2` 0.10 | `content_hash`（M2 引入） | 标准实现 |
| `toml` 0.8 | `config.toml` | 配置简单 |
| `time` 0.3 | 时间格式化（M2 按需引入） | 仅展示；存储用 `i64` |
| `tower-http` 0.6（`trace`、`limit`） | 中间件 | 请求日志与体限 |

开发依赖：`tempfile`（SQLite 临时库）、`tower`（`ServiceExt::oneshot` 路由测试）、`http-body-util`、`serde_json` 已含。

### 9.3 明确不选

| 不选 | 理由 |
|---|---|
| Diesel / SeaORM | 同步/ORM 偏重；sqlx 足够且更可控 |
| `sqlx::Any` 驱动 | 类型与 JSON 处理有损，双后端用显式 `Db` 枚举更稳 |
| `JSONB` 存 `content_json` | 会重排键/空白，破坏字节级 hash |
| lux | KV 模型不适合关系型目录、唯一约束、检索、迁移 |
| 多租户 / 消息队列 / 微服务拆分 | V1 单租户单体足够；避免过度设计 |

### 9.4 配置（草案）

```toml
[server]
bind = "127.0.0.1:20020"          # 工作区 20000–20099 段内空闲端口
# public_url = "https://platform.example"  # 可选：bundle provenance.source_url 基址

[db]
url = "sqlite:data/platform.db"    # 或 "postgres://user:pass@host/db"
max_connections = 4

[auth]
token = "change-me"                # 生产由环境变量 DMP_TOKEN 覆盖

[log]
level = "info"
format = "text"                    # text | json

[integrations]
# hub_base_url = "https://scripts.example"  # 可选：管理台「适用脚本」深链到 iot-script-hub
```

环境变量覆盖：`DMP_DB_URL`、`DMP_TOKEN`、`DMP_BIND`、`DMP_PUBLIC_URL`、`DMP_LOG`、`DMP_HUB_URL`。

两个基址字段（`server.public_url`、`integrations.hub_base_url`）共用同一规范化判据：裁掉末尾 `/`、空串归一为未设置、只接受 http(s)。前者进 bundle provenance，后者进管理台外链，任一被污染都会外溢到消费方，故在配置加载期拒绝而非运行期兜底。管理台经 `GET /api/v1/meta`（viewer 及以上，非公开面）读取 `integrations.hub_base_url`；未配置时为 `null`，前端隐藏跨仓入口。

### 9.5 错误模型

统一响应：

```json
{ "error": { "code": "validation_failed", "message": "…", "details": [ { "path": "/tags/0/addr_template", "message": "…" } ] } }
```

| code | HTTP | 含义 |
|---|---|---|
| `validation_failed` | 400 | 字段/不变量/模板校验失败 |
| `unauthorized` | 401 | Token 缺失或错误 |
| `forbidden` | 403 | 已认证但角色权限不足 |
| `not_found` | 404 | 资源不存在 |
| `conflict` | 409 | 唯一性冲突 / 并发冲突 |
| `immutable` | 409 | 试图修改已发布/已退役版本 |
| `precondition_failed` | 412 | `If-Match` 不匹配 |
| `internal` | 500 | 未预期错误（不泄漏细节） |

### 9.6 可观测性

- `tracing` 结构化日志：`request_id`、method、path、status、latency_ms；`x-request-id` 响应头回传。
- `GET /healthz`（进程存活）、`GET /readyz`（DB 可连 + migration 已应用）。
- 审计：`audit_log` 记录所有写操作；`GET /api/v1/audit`（admin）可按 `entity_type`/`entity_id`/`action` 过滤查询。
- `GET /metrics`（公开，Prometheus 文本格式）：构建版本、uptime、readiness、HTTP 请求总数、in-flight、4xx/5xx 计数。

### 9.7 测试工具

- 单元测试：`cargo test -j 2`（SQLite 临时库）。
- API 测试：`tower::ServiceExt::oneshot`，不起端口。
- PG 测试：`DMP_TEST_PG_URL` 存在时跑；`DMP_REQUIRE_PG=1` 时缺失即失败（防静默跳过）。

## 10. 同步与分发

- **方向**：边缘侧主动拉取（A2）。平台暴露 `GET /api/v1/sync/bundle?projection=rs-iot-edge@3&models=...`（或 `vendor`/`category` 过滤）。
- **bundle 结构**：以 2026-12-22 总览 §四为准（`projection` + `models[]` + `provenance`）。
- **幂等**：按 `model_code + revision + content_hash`；同版本同 hash 跳过，同版本不同 hash 拒绝（`immutability_violation`）。
- **退役**：平台状态只标 `retired`；rs-iot 侧按引用守卫决定能否删。
- **离线**：bundle 可缓存；rs-iot 不依赖平台在线运行。
- **同步器**：独立 CLI `dmp-sync`（M3 已落地），负责 TLS 拉取、schema 校验、原始 JSON hash 复核、重试与调用本地 rs-iot `/api/v1/sync/apply`。
- **同步器参数**：`--platform-url`/`DMP_SYNC_PLATFORM_URL`、`--platform-token`/`DMP_SYNC_PLATFORM_TOKEN`、`--projection`、`--models`、`--vendor`、`--category`、`--include-retired`、`--rsiot-url`、`--rsiot-token`、`--timeout-secs`、`--retries`、`--retry-base-ms`。
- **失败语义**：schema/hash 错误与其它 4xx 立即失败；传输错误、408、429、5xx 按指数退避重试；成功/失败均输出单行 JSON 供 systemd/cron 采集。
- **adopt 语义**：`sync/adopt` 用平台 bundle 模型替换同 id 本地记录（要求 `model_id == source_id@revision` 且引用设备预检通过），不是给任意旧本地模型原地挂 provenance。

## 11. 检索与定位

- 入口：`GET /api/v1/search?q=...&vendor_id=...&category_id=...`。
- 匹配顺序：精确候选键（`model_code` / `model_no` / `model_identifiers` / `aliases`）→ OEM 等价 → 名称/描述模糊（compact 后 LIKE + ESCAPE）。
- 结果三态：`unique` / `ambiguous`（含 `matched_on` 与 score）/ `none`。
- 归一化：trim、ASCII 小写折叠、连字符统一；不做默认模糊编辑距离（避免误配）。
- 条码：外部扫码工具解析为候选键后调用；平台只匹配已登记的候选键/别名。

## 12. API 设计（细化）

约定：

- 前缀 `/api/v1`，JSON；错误见 §9.5。
- 元数据写操作返回资源与 `ETag: "<edit_version>"`；PATCH 必须携带匹配的 `If-Match`（支持 `*` 与多值），不匹配返回 412；草稿版本另有自己的 `edit_version`。
- 分页 `limit`（默认 50，最大 200）/ `offset`。
- V1 认证：`Authorization: Bearer <token>`；角色见 [RBAC V1](../decisions/2026-12-23-rbac-v1.md)。`GET /api/v1/sync/catalog|bundle` 自 2026-12-30 起匿名只读（[ADR](../decisions/2026-12-30-sync-anonymous-read.md)），其余 `/api/v1` 面仍要求 Bearer。`[auth].token` 为 bootstrap admin，其它用户 token 由 admin 创建/轮换。

| 方法 | 路径 | 语义 |
|---|---|---|
| GET/POST | `/api/v1/vendors` | 厂商列表 / 新建 |
| GET/PATCH | `/api/v1/vendors/{vendor_id}` | 详情 / 改元数据 |
| GET/POST | `/api/v1/categories` | 品类树（`{items:[{...category, children:[...]}]}`，不分页） / 新建 |
| GET/PATCH | `/api/v1/categories/{category_id}` | 详情 / 改元数据 |
| GET | `/api/v1/models?q=&vendor_id=&category_id=&status=` | 型号列表/检索 |
| POST | `/api/v1/models` | 建型号 |
| GET/PATCH | `/api/v1/models/{model_code}` | 详情 / 改元数据（`model_code` 不可改） |
| GET | `/api/v1/models/{model_code}/versions` | 版本列表 |
| POST | `/api/v1/models/{model_code}/versions` | 建 draft（可带 `from_revision`） |
| GET/PATCH/DELETE | `/api/v1/models/{model_code}/versions/{revision}` | 版本详情 / 改 draft / 删 draft（`If-Match`） |
| POST | `/api/v1/models/{model_code}/versions/{revision}/publish` | 发布（冻结 + hash） |
| POST | `/api/v1/models/{model_code}/versions/{revision}/retire` | 退役 |
| GET/POST | `/api/v1/projections` | 投影清单 / 定义 |
| GET/PATCH/DELETE | `/api/v1/projections/{name}/{version}` | 投影详情 / 改 draft / 删 draft（`If-Match`） |
| GET/POST | `/api/v1/models/{model_code}/business-profiles` | 业务子集清单 / 新建 draft |
| GET/PATCH/DELETE | `/api/v1/models/{model_code}/business-profiles/{profile_id}` | 业务子集详情 / 改 draft / 删 draft（`If-Match`） |
| POST | `/api/v1/models/{model_code}/business-profiles/{profile_id}/publish` | 发布业务子集（发布后冻结） |
| GET/POST | `/api/v1/documents` | 资料清单 / 登记外链 |
| GET/PATCH/DELETE | `/api/v1/documents/{doc_id}` | 资料详情 / 修改 / 删除（`If-Match`） |
| GET/POST | `/api/v1/users` | 用户列表 / 新建用户（admin；创建返回一次性 token） |
| PATCH | `/api/v1/users/{user_id}` | 改显示名 / 角色 / 禁用（admin；不能禁用自己；`If-Match` 匹配 `edit_version`，成功返回新 ETag） |
| POST | `/api/v1/users/{user_id}/token` | 轮换 API Token（admin） |
| GET | `/api/v1/audit?entity_type=&entity_id=&action=` | 审计查询（admin，倒序分页） |
| GET | `/metrics` | Prometheus 文本指标（公开，供抓取） |
| GET | `/api/v1/sync/bundle?projection=&models=&vendor=&include_retired=` | 编译 bundle（**匿名可读**） |
| GET | `/api/v1/search?q=` | 多候选键检索（三态） |
| GET | `/healthz` / `/readyz` | 存活 / 就绪 |

示例：检索响应

```json
{
  "status": "ambiguous",
  "candidates": [
    { "model_code": "acme-dtz341", "vendor": "ACME", "model_no": "DTZ341",
      "latest_published_revision": 4, "matched_on": "alias", "score": 0.9 },
    { "model_code": "acme-dtz341b", "vendor": "ACME", "model_no": "DTZ341B",
      "latest_published_revision": 1, "matched_on": "alias", "score": 0.8 }
  ]
}
```

## 13. 模块结构（Rust）

平台服务单 crate + 分层模块，同步器独立 crate（A3）：

```text
Cargo.toml               workspace root（同时包含平台 package 与 dmp-sync member）
crates/dmp-sync/
  src/lib.rs             拉取、schema/hash 校验、HTTP apply、重试
  src/main.rs            clap CLI 与 JSON 输出
  tests/sync_e2e.rs      mock platform + mock rs-iot 端到端测试
src/
  main.rs            启动：配置 → DB connect/migrate → router → graceful shutdown
  lib.rs             对外导出
  config.rs          AppConfig（TOML + 环境变量覆盖）
  error.rs           统一错误类型（thiserror）+ API 错误映射
  domain/            纯领域：实体、校验、检索结果类型（无 I/O）
    mod.rs addr_validator.rs business_profile.rs canonical.rs category.rs
    document.rs model.rs projection.rs search.rs user.rs validate.rs vendor.rs version.rs
  store/             仓储 + 迁移（SQLite / PostgreSQL 双后端）
    mod.rs db.rs audit.rs business_profile.rs category.rs document.rs
    model.rs projection.rs search.rs user.rs vendor.rs version.rs
  api/               axum 路由、DTO、鉴权、健康检查
    mod.rs auth.rs precondition.rs dto.rs vendors.rs categories.rs models.rs
    versions.rs projections.rs business_profiles.rs documents.rs search.rs sync.rs users.rs
  projection/        投影求值与 bundle 编译（canonical/hash 定义在 domain）
    mod.rs
migrations/
  sqlite/            0001_init.sql
  postgres/          0001_init.sql
```

依赖方向：`api → domain/store/projection`；`store → domain`；`projection → domain`；`domain` 不依赖任何下层。规范化 JSON 与 `content_hash` 的权威定义在 `domain::canonical`（`store` 与 `projection` 共用，避免 `store → projection` 反向依赖）。`dmp-sync` 不依赖平台服务 crate（自带契约算法，并由平台根包的 dev-dependency 测试锁定一致性）；平台服务运行时不依赖同步器。

## 14. 非功能设计

- **确定性**：`content_hash` 覆盖规范化模型 JSON；bundle 同输入同字节；测试锁定。
- **性能目标**：千级型号 / 万级点位目录下检索与版本读取为毫秒级；bundle 编译基准在 M2 实测后补数字。
- **审计**：写操作记 `audit_log`（actor、action、entity、hash、ts）；发布/退役记事件。
- **安全**：API Token；SQL 参数化；资料 URI 只允许 http/https；请求体上限；不存密钥。
- **可观测性**：M1 输出 method/path/status/latency 结构化请求日志与 `/healthz`、`/readyz`；request id 排 M2。
- **备份**：SQLite 文件快照（WAL checkpoint 后复制 / `VACUUM INTO`）；PG 用 `pg_dump`。
- **兼容性**：bundle `schema` 字段版本化；新增字段只增不改；破坏性变更走 ADR。

## 15. 测试策略

- **默认（SQLite）**：`just check` 全部跑 SQLite 临时文件库；覆盖 domain 单测、store 集成、API e2e、golden。
- **纯函数**：不变量、状态机、revision 分配、候选键归一化、规范化与 hash——TDD 密集区。
- **golden**：同一版本 + 投影 → 逐字节确定的 JSON 与 hash。
- **同步器**：真实 mock HTTP server 覆盖 schema/hash/provenance 一致性先校验、bundle 字节透传、幂等 skipped、4xx 不重试、传输/5xx 重试；平台侧 `tests/sync_cli_contract.rs` 锁定 canonical JSON/hash 两份实现一致。
- **并发**：唯一约束兜底（双开 draft 分配 revision、并发 publish）。
- **PG（可选门控）**：`DMP_TEST_PG_URL` 设置时运行同一套 store/API 测试；`DMP_REQUIRE_PG=1` 时缺失即失败；默认 `just check` 不跑 PG。
- **CI**：`.github/workflows/ci.yml` 执行 fmt/docs/clippy/全量测试，并用 `postgres:16` service 跑 `pg_smoke`（`DMP_REQUIRE_PG=1`）。
- **禁止**：永真测试、只测实现细节的测试。

## 16. 分期与验收

| 期 | 范围 | 验收 |
|---|---|---|
| M0（已完成） | 仓库骨架、门禁、文档体系 | `just check` 全绿 |
| M1（已完成） | 配置/双后端 store + migrations、Vendor/Category/DeviceModel CRUD、候选键/别名/OEM、检索三态、API Token、审计基本盘 | SQLite 单测 + API e2e 全绿；检索 golden |
| M2（已完成） | ModelVersion 生命周期（draft/publish/retire）、content 快照与 hash、Projection 编译、bundle 端点、协议地址校验器（modbus/opcua） | golden 字节一致；并发发布唯一约束验证；PG 可选测试可跑 |
| M3（第一切片已完成） | BusinessProfile、Document、投影可选应用 | 业务子集/资料 API 与投影开关测试全绿 |
| M3（同步器已完成） | `dmp-sync` CLI：拉取/校验/重试/apply + 契约级跨仓联调 | schema/hash 失败不触达 rs-iot；幂等与 4xx/5xx 矩阵测试全绿；真实部署人工验收待做 |
| M3（RBAC 已完成） | 三角色权限矩阵、`users` 表、一次性 API Token、审计身份 | 权限矩阵 / 用户生命周期测试全绿 |
| M3（可观测性已完成） | `request_id` 中间件、审计查询面与 `/metrics` | `x-request-id`、审计过滤、Prometheus 指标测试全绿 |
| M3（管理 UI 已完成） | Vue 3 管理台：Token 登录、目录/版本/投影/资料/用户/审计、RBAC 门控、Bundle 预览 | Vitest + Playwright 全绿；真实 SQLite 联调通过 |
| M3（待实施） | 真实部署联调、OIDC/密码登录 | 现场跨仓联调记录；OIDC 登录 |

## 17. 风险与待决

| # | 风险/待决 | 处置 |
|---|---|---|
| R1 | 双后端 SQL 漂移（SQLite 绿、PG 红） | 共用仓储接口 + `store/db.rs` 收敛连接/事务差异；PG 门控测试；schema 清单测试 |
| R2 | 双后端重复迁移脚本维护成本 | 两套脚本同源评审；M2 起 CI 增设 PG 可选 job（有 PG 时） |
| R3 | 同步方向（拉 vs 推） | 默认拉取；平台在内网且可直达边缘时可加推送适配 |
| R4 | 认证/权限模型 | V1 Token；M3 上 RBAC/OIDC |
| R5 | 资料文件托管 vs 外链 | V1 外链 + checksum；后续对象存储 |
| R6 | 版本粒度争议 | 治理约定 + 审核；不做自动推断 |
| R7 | 厂商型号复用/冲突 | 候选键 + 厂商作用域 + 别名；冲突人工裁决 |
| R8 | 投影契约演进 | `output_schema` 版本 + ADR；消费方按 schema 拒绝不认识的新版本 |

## 18. 关联文档

- 决策：[2026-12-22-platform-scope-identity-versioning.md](../decisions/2026-12-22-platform-scope-identity-versioning.md)
- 总览与同步契约：[2026-12-22-platform-architecture.md](2026-12-22-platform-architecture.md)
- 文档纪律：[documentation.md](../conventions/documentation.md)
- 消费方实现：rs-iot 仓库 `docs/decisions/2026-12-22-device-model-platform-sync.md`

