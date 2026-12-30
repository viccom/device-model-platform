# 设备模型平台架构与路线（M0–M3）

> **状态**：partially-implemented（M0–M2 已落地；M3 第一切片、`dmp-sync` CLI、RBAC 与管理 UI 已落地；OIDC/密码登录与真实部署验收待实施）
> **日期**：2026-12-22
> **实施**：M0 仓库骨架与门禁；2026-12-23 完成 M1 目录/检索、M2 版本生命周期/投影 bundle、M3 第一切片 BusinessProfile/Document 与 `dmp-sync` 同步器 CLI；2026-12-24 完成 Vue 3 管理 UI 与真实 SQLite 联调
> **代码**：`src/lib.rs`、`src/main.rs`、`src/config.rs`、`src/domain/`、`src/store/`、`src/api/`、`crates/dmp-sync/src/lib.rs`、`crates/dmp-sync/src/main.rs`
> **测试**：`tests/api_e2e.rs`、`tests/m1_regressions.rs`、`tests/m2_versions.rs`、`tests/m3_profiles_documents.rs`、`tests/sync_cli_contract.rs`、`crates/dmp-sync/tests/sync_e2e.rs`、`tests/pg_smoke.rs`
> **遗留**：OIDC/密码登录与真实部署人工验收
> **决策**：[2026-12-22-platform-scope-identity-versioning.md](../decisions/2026-12-22-platform-scope-identity-versioning.md)
> **决策**：[2026-12-23-business-profile-document-v1.md](../decisions/2026-12-23-business-profile-document-v1.md)
> **消费方**：rs-iot 仓库 `docs/decisions/2026-12-22-device-model-platform-sync.md`
> **详细设计**：[2026-12-23-platform-architecture-design.md](2026-12-23-platform-architecture-design.md)（v1.1 accepted，M1 已实施）

**Goal:** 建一个版本化的工业设备模型目录——厂商 / 品类 / 型号 / 年款版本 / 点表 / 通讯档案 / 业务子集 / 消费投影——向 rs-iot 等消费方输出确定性的编译产物。

**非目标:** 设备资产管理（EAM）、采集运行时、历史存储、报警判定、条码 / 序列号管理、完整 OPC UA DI / Companion 实现。

---

## 一、领域模型

| 实体 | 回答什么 | 关键字段 | 唯一性 |
|---|---|---|---|
| Vendor 厂商 | 谁造的 | `vendor_id`、name、aliases、x_* | `vendor_id` 全局 |
| Category 品类 | 哪类设备 | `category_id`、parent、name、semantic_tags | 树 + id |
| DeviceModel 型号 | 什么型号 | `model_code`、`vendor_id`、`category_id`、`model_no`、identifiers、aliases、docs | `model_code` 全局；`(vendor_id, model_no)` 厂商内 |
| ModelVersion 年款 / 批次 | 哪个稳定生产配置 | `model_code`、`revision`、status、published_at、tag_table、comm_profiles、compat | `(model_code, revision)` |
| TagTemplate 点 | 有哪些点 | name、semantic、data_type、unit、rw、addr_template、x_* | 版本内唯一 |
| CommProfile 通讯档案 | 怎么连 | protocol、transport、phys_layer、addressing、defaults、capabilities | `(version, profile_id)` |
| BusinessProfile 业务子集 | 行业 / 项目要哪部分 | base_version、select、extend、x_* | `(version, profile_id)` |
| Projection 消费投影 | 给谁、给什么 | name、version、source_profile、rules | `(name, version)` |
| Document 资料 | 说明书 / 接线图 / 协议文档 | owner_type、owner_id、doc_type、version、lang、uri、checksum | `doc_id` |

要点：

- **点表挂在 ModelVersion 上**，不挂在型号上——同型号不同硬件 rev / 固件，寄存器表可能不同。
- **语义点（semantic）在品类层定义、在点表层绑定**：品类给语义点目录（如 `meter.voltage_a`），点表把语义点映射到具体地址；上位应用绑语义点，换型号不改画面。
- **通讯档案独立成实体**：同一型号可 Modbus TCP / RTU / OPC UA 多面；型号默认参数与现场实例参数分层。

## 二、版本与状态机

```text
draft ──publish──> published ──retire──> retired
```

- 发布后**不可变**：要改就发新 revision。
- `revision` 在型号内单调递增、永不复用；平台版本号（semver）与 revision 的映射由平台维护。
- 硬件 rev / 影响点表或通讯的固件变化 / 选件组合 → 新 revision；纯文档更正不升 revision。
- 消费方 pin 具体版本；平台侧 `retire` 只是标记，删除由消费方按引用情况决定。

## 三、投影与编译

```text
基础模型（厂商全量：点表 + 通讯 + 资料 + 业务扩展）
   └─ BusinessProfile（行业 / 项目扩展：只裁剪和附加，不改写基础语义）
        └─ Projection（消费投影：rs-iot-edge / hmi / billing …）
```

- 投影由平台**命名并版本化**；消费方只声明订阅哪个。
- 投影规则：只含采集所需——有 `addr` 的 tag（或显式软 tag）、`data_type/rw/props/params/semantic`、通讯默认参数；**不含**文档、业务扩展、条码规则、品类树。
- 编译必须确定性：规范化 JSON（键序稳定）后序列化，同输入同输出。

## 四、同步契约（权威源）

### 4.1 bundle

```json
{
  "projection": "rs-iot-edge@3",
  "models": [
    {
      "model_id": "acme-dtz341@3",
      "vendor": "ACME", "model_no": "DTZ341", "category": "电表",
      "params": ["base"],
      "tags": [
        { "name": "ua", "data_type": "f32", "addr": "holding:{base}:f32",
          "rw": "r", "semantic": "meter.voltage_a" }
      ],
      "provenance": {
        "source": "platform", "source_id": "acme-dtz341", "source_version": "1.4.0",
        "source_revision": 3, "projection": "rs-iot-edge@3",
        "synced_at": 1734835200, "content_hash": "sha256:…"
      }
    }
  ]
}
```

envelope 另含 `schema`（当前为 `1`，同步器与消费方按此版本拒绝不认识的新版本）与 `generated_at`（编译时刻）；完整示例见 §4.4。

### 4.2 平台义务

1. **版本单调**：同一 `source_id` 的 `revision` 只增不减、永不复用。
2. **发布后不可变**：同一 `revision` 的模型 JSON 逐字节稳定；消费方以 `content_hash` 复核，冲突即拒绝。`content_hash` 只覆盖模型不可变核心；资料 / profile 定义等可变信息作为 envelope `attachments` sidecar 下发，不进入模型 JSON 或 hash。**校验位置**：同步器与 rs-iot 入口对原始 bundle JSON 复核；rs-iot 不基于本地 `DeviceModel` 重序列化重算（其缺省字段会补 `null`，口径不同），`provenance.content_hash` 原样保存用于幂等/冲突比较。
   - **两条 hash 血缘**：`model_versions.content_hash`（version_hash，`VersionContent` 快照，防库内篡改）与 `provenance.content_hash`（projection_hash，投影编译产物，供消费端幂等）同名不同义、同 revision 必不同；详见 [同步消费契约](../decisions/2026-12-23-sync-consumer-contract.md) D1。
3. **投影裁剪**：按 §三规则，不下发文档 / 业务扩展 / 条码规则 / 品类树。
4. **`model_id` 形态**：`<model_code>@<revision>`；`model_code` 必须 slug 化（不能含 `.`，因消费方 `valid_id` 禁 `.`）。

### 4.3 错误码语义（消费方实现，本仓定义）

| 码 | 含义 |
|---|---|
| `immutability_violation` | 同 revision 内容与已存不一致（409） |
| `local_collision` | 目标 id 已被消费方本地记录占用，需显式 adopt（409） |
| `platform_managed` | 消费方试图直接改 / 删平台托管记录（409） |

### 4.4 envelope attachments（可选）

```json
{
  "schema": 1,
  "projection": "rs-iot-edge@3",
  "generated_at": 1734835200,
  "models": [ /* 模型不可变核心 + provenance */ ],
  "attachments": {
    "acme-dtz341@3": {
      "business_profiles": [ { "profile_id": "billing", "name": "计费子集", "select": ["tag:ua"], "extend": [], "status": "published" } ],
      "documents": [ { "doc_id": "doc-...", "owner_type": "model", "owner_id": "acme-dtz341", "doc_type": "manual", "title": "手册", "uri": "https://..." } ]
    }
  }
}
```

- `attachments` 只在投影显式打开 `embed_business_profiles` / `embed_documents` 时出现；为空时省略。
- attachments 不参与 `content_hash`：资料可 PATCH/DELETE、profile 集合可增长，若进入 hash 会让同一 `model@rev` 的 hash 漂移并触发消费方 `immutability_violation`。
- rs-iot V1 只消费 `models[]`，忽略 `attachments`。

### 4.5 消费侧模型字段与 adopt

- rs-iot `DeviceModel` 新增可选字段 `provenance`、`comm_profiles`、`business_fields`，`TagTemplate` 新增可选 `semantic`；全部 `serde(default, skip_serializing_if = "Option::is_none")`，旧本地模型序列化逐字节不变。
- `comm_profiles` / `business_fields` 是平台 wire 的已知字段，必须落具名字段，不能落入 `extra`（`extra` 只允许 `x_*`）。
- `sync/adopt` = 显式替换式收编：仅对已存在且 `model_id == source_id@revision` 的本地记录，用平台 bundle 模型替换并挂 provenance；引用设备校验不过则 409；旧本地 id 不原地改名，迁移走平台模型 + 显式 retarget。
- `provenance.source_url` 可选：平台配置 `[server].public_url` 时由 bundle 写入 `/api/v1/models/<model_code>`，供消费方前端「查看档案」外链；未配置则省略（不参与 `content_hash`）。

### 4.6 同步器 `dmp-sync`

- 本仓 workspace 的独立 CLI crate，不嵌入平台服务或 rs-iot；V1 无状态、无反向写、不改变 bundle 契约。
- 拉取后先校验 envelope `schema`、projection、逐模型 provenance 身份一致性（`model_id == source_id@source_revision`、`provenance.projection`）与原始 JSON `content_hash`，再原样 `POST` 本地 rs-iot `/api/v1/sync/apply`。
- 传输错误、408、429、5xx 默认重试 3 次（指数退避）；schema/hash 错误与其它 4xx 立即失败。
- 配置来自参数或 `DMP_SYNC_*` 环境变量；成功/失败输出单行 JSON，便于 systemd/cron 集成。

## 五、检索（定位模型）

- 入口：任意候选键（`model_code` / 厂商型号 / 标准码 / 别名）或自由文本。
- 结果三态：**唯一命中 / 多候选 / 未命中**。多候选必须人工确认，不做静默猜测。
- 别名与 OEM 等价是检索的一等公民。

## 六、存储选型（2026-12-23 已裁决）

**初版同时支持 SQLite 与 PostgreSQL**（sqlx 双后端）；自动化测试以 SQLite 为主，PG 走环境门控的可选集成测试。双后端的方言处理、迁移与表结构细化见 [2026-12-23-platform-architecture-design.md](2026-12-23-platform-architecture-design.md) §8/§9。

## 七、API 面（草案，M1 起落地）

| 方法 | 路径 | 语义 |
|---|---|---|
| GET | `/api/v1/models?vendor=&category=&q=` | 型号检索（多候选键） |
| POST | `/api/v1/models` | 建型号 |
| GET | `/api/v1/models/{model_code}` | 型号详情（含版本列表） |
| POST | `/api/v1/models/{model_code}/versions` | 建 draft 版本 |
| POST | `/api/v1/models/{model_code}/versions/{revision}/publish` | 发布（不可变起点） |
| POST | `/api/v1/models/{model_code}/versions/{revision}/retire` | 标记退役 |
| GET | `/api/v1/projections` | 投影清单 |
| GET | `/api/v1/sync/bundle` | 按投影 + 型号集编译 bundle（`?projection=<name@ver>&models=&vendor=&category=&include_retired=`） | （**匿名可读**，2026-12-30 ADR）
| GET | `/api/v1/sync/catalog` | 投影可见型号目录（`?projection=<name@ver>&vendor=&category=&q=`）——供消费方市场页浏览选型（V2G-G7） | （**匿名可读**，2026-12-30 ADR）
| GET | `/api/v1/search?q=` | 多候选键解析（三态结果） |

## 八、分期

| 期 | 内容 | 验收 |
|---|---|---|
| M0 | 仓库骨架、工程门禁、文档体系、领域类型占位 | `just check` 全绿 |
| M1 | 型号库 CRUD + 多候选键检索（Vendor / Category / DeviceModel / Version draft） | 单测 + API e2e |
| M2 | 版本发布 / 退役 + 投影编译 + bundle 导出 | golden：模型版本 + 投影版本 → 逐字节确定产物 |
| M3 | 同步器 CLI 与 rs-iot 联调（apply / adopt / detach / retire / status 全链路 + 错误矩阵）、RBAC、UI | 同步器错误/重试矩阵、RBAC 权限矩阵、契约级跨仓测试与管理 UI 全绿；真实部署联调、OIDC/密码登录待做 |

## 九、风险

| # | 风险 | 缓解 |
|---|---|---|
| R1 | 厂商型号命名混乱、一型号多固件 | 版本挂 ModelVersion；候选键 + 别名 + OEM 等价 |
| R2 | 点表 / 资料的版权与来源合规 | 资料只存外链与校验和；入库前确认授权 |
| R3 | 版本粒度争议 | 治理约定（D3）+ 评审；不自动判断 |
| R4 | 投影契约变更需两边同改 | 契约权威源在本仓 §四；变更走 ADR |
| R5 | 存储选型未定 | M1 开工前裁决（§六） |

