# BusinessProfile 与 Document V1：选择语义、资料边界与 bundle 可选字段

> **状态**：partially-implemented（M3 第一切片、`dmp-sync`、RBAC 与管理 UI 已落地；OIDC/密码登录与真实部署验收未开始）
> **日期**：2026-12-23
> **实施**：2026-12-23 完成 BusinessProfile/Document 领域、双后端迁移、CRUD、发布冻结、投影可选应用与资料下发开关；同日深度审查修复：attachments 移出 content_hash、draft 删除、约束迁移 0006
> **代码**：`src/domain/business_profile.rs`、`src/domain/document.rs`、`src/store/business_profile.rs`、`src/store/document.rs`、`src/api/business_profiles.rs`、`src/api/documents.rs`、`src/projection/mod.rs`、`migrations/sqlite/0005_m3_profiles_documents.sql`、`migrations/postgres/0005_m3_profiles_documents.sql`
> **测试**：`tests/m3_profiles_documents.rs`、`src/domain/business_profile.rs` 内单测、`src/domain/document.rs` 内单测
> **遗留**：真实部署联调、OIDC/密码登录；BusinessProfile 的跨版本治理策略仍按本 ADR 的模型级语义执行
> **关联**：[平台范围/身份/版本](2026-12-22-platform-scope-identity-versioning.md)、[架构与路线](../designs/2026-12-22-platform-architecture.md)、[详细架构设计 v1.1](../designs/2026-12-23-platform-architecture-design.md)

## 1. 问题

详细设计只给出了 BusinessProfile 的字段名（`select` / `extend`）和 Document 的字段表，没有定义：

1. `select` 的 JSON 语法、按 tag 还是 semantic 选择、没有命中时是报错还是静默跳过；
2. `extend` 是否允许覆盖基础 tag / semantic；
3. 一个 BusinessProfile 是否绑定某个 ModelVersion；
4. 投影如何选择业务子集、资料什么时候进入 bundle；
5. `doc_id` 由谁生成、owner 如何校验、URI/checksum 的边界。

如果不先定义这些，M2 的 bundle 字节确定性会被隐含语义破坏。

## 2. 决策

### D1 BusinessProfile 是型号级、可复用的业务视图

- `BusinessProfile` 挂在 `DeviceModel` 上，主键 `(model_code, profile_id)`；`profile_id` 在型号内唯一。
- V1 **不把 profile 固定到某个 revision**：profile 表达“这类业务关心哪些语义/点位、附加哪些业务字段”，编译时针对具体 ModelVersion 求值。
- `draft` 可编辑；`published` 不可变。需要改选择范围或业务字段时新建 `profile_id`，不就地改已发布 profile。
- 如果同一 `profile_id` 在不同 revision 上可能不适用，平台在 bundle 编译时严格报错，不静默降级。

### D2 `select` 的 V1 语法

`select` 是字符串数组：

| 值 | 语义 |
|---|---|
| 缺省 / `[]` / `["*"]` | 全量 |
| `tag:<name>` | 精确选择点位名 |
| `semantic:<id>` | 精确选择语义点 |
| `<name>`（无前缀） | 兼容简写，等价 `tag:<name>` |

- `*` 必须单独出现；与其它 selector 混用视为 `validation_failed`。
- 重复 selector（去前缀归一化后）视为 `validation_failed`。
- 非 `*` selector 在目标 ModelVersion 中一个 tag 都没命中时，bundle 编译返回 `validation_failed`；不输出缺点的“半截模型”。
- 选择顺序不改变 tag 声明顺序；输出 tag 顺序仍按 ModelVersion 声明顺序，保证确定性。

### D3 `extend` 的 V1 结构

`extend` 是 `BusinessField[]`，字段为：

```json
{
  "name": "tariff",
  "data_type": "string",
  "semantic": "billing.tariff",
  "unit": null,
  "required": false,
  "desc": "费率编号",
  "x_source": "billing"
}
```

- `name` 版本内唯一，`data_type` 使用平台规范类型集，`semantic` 若存在必须符合语义点格式。
- `x_*` 透传，规则与既有 ModelVersion 扩展键一致。
- `extend` **不覆盖基础语义**：业务字段名不得与已选 tag 名相同，业务字段 semantic 不得与已选 tag semantic 相同；冲突在编译时返回 `validation_failed`。
- 业务字段作为模型 JSON 的可选 `business_fields` 数组输出，不混入 `tags`，避免 rs-iot 把业务元数据误当采集点。

### D4 投影显式选择与资料开关

`ProjectionInclude` 新增/明确以下字段（均为可选，默认关闭）：

```json
{
  "include": {
    "business_profile": "billing",
    "embed_business_profiles": false,
    "embed_documents": false
  }
}
```

- `business_profile`：应用一个已发布的型号级 profile；未找到、未发布或 selector 不命中时 bundle 编译失败。
- profile 是型号级资源，投影发布时无法全局校验其存在性；bundle 编译时严格校验，并一次性列出所有缺失该 profile 的型号，避免逐个试错。
- `embed_business_profiles`：为 true 时，把该型号全部已发布 profile 定义数组放入 envelope 的 `attachments`，便于 HMI/管理端读取；rs-iot-edge 默认 false。
- `embed_documents`：为 true 时，把 owner 为厂商、型号或该 ModelVersion 的资料引用数组放入 envelope 的 `attachments`；默认 false。资料仍然只存外链与 checksum，不下载文件本体。
- **hash 边界**：`content_hash` 只覆盖模型 JSON 的不可变核心（`model_id` / `vendor` / `model_no` / `category` / `params` / `tags` / `comm_profiles` / `business_fields`）。资料可变、profile 列表可增长，因此只能作为 envelope 级 sidecar，绝不进入模型 JSON 或 hash。
- envelope 形态：`{ schema, projection, generated_at, models: [...], attachments: { "<model_id>": { business_profiles?: [...], documents?: [...] } } }`；`attachments` 为空时省略。
- 应用 `business_profile` 时，`params` 收敛为所选 tags 实际引用的参数，避免下发无关注入参数。
- 附加信息采用瘦形态：profile 去掉 `model_code`/`edit_version`/时间戳，document 去掉 `edit_version`/时间戳。

### D5 Document 的 owner、URI 与 ID

- `owner_type ∈ vendor | model | version`；`owner_id`：
  - vendor/model 使用对应 slug；
  - version 使用 `model_code@revision`，且 revision 必须已存在。
- `uri` 只允许带 host 的 `http://` / `https://`，不托管文件本体；`checksum` 只允许 `sha256:` + 64 hex。
- `doc_id` 默认由平台生成（`doc-<time>-<nonce>-<counter>`），也允许导入时显式提供合法 ID；`doc_id` 不可修改，且必须匹配 `^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$`（避免 `/`、`?`、`#` 破坏路由）。
- Document 更新与删除都要求 `If-Match` 匹配当前 `edit_version`；删除不会静默覆盖并发修改。
- `DeviceModel.doc_refs` **已废弃**：非空值直接 `validation_failed`，资料统一走 `/api/v1/documents`；投影只读 `documents` 表，消除双轨真相。
- draft 可删除；未发布的 revision 号在 draft 删除后允许重新分配（该号从未进入 bundle，消费方不可见）。已发布 revision 永不复用。

## 3. 备选否决

| 备选 | 否决理由 |
|---|---|
| BusinessProfile 固定到 revision | 业务视图通常跨年款复用；固定 revision 会让同一行业视图在每次年款升级时重复建设。若选择器跨版本失效，严格报错比静默漏点安全 |
| selector 未命中时跳过 | 会生成缺点的“成功”模型，现场难以发现，违反确定性/可审计目标 |
| `extend` 覆盖 tag | 会把业务扩展变成隐式点位改写，破坏基础语义单一权威源 |
| 默认把 docs / business profiles 下发给 rs-iot | 消费方不需要，增加体积与契约面；必须显式打开 |
| 资料文件本体入库 | 存储、版权、备份和版本治理都不属于型号库 V1；只存外链 + checksum |

## 4. 兼容性与回退

- 既有 M1/M2 数据不迁移：新表新增；投影旧规则不出现新字段时行为不变。
- `business_profile` / `embed_business_profiles` / `embed_documents` 都是可选字段；消费方按 `output_schema` 与字段存在性判断。
- 回退：停用新投影开关即可恢复 M2 产物；BusinessProfile/Document 表可保留不读，不影响旧 bundle。

## 5. 关联文档

- 平台定位与版本：[2026-12-22-platform-scope-identity-versioning.md](2026-12-22-platform-scope-identity-versioning.md)
- 同步契约权威源：[2026-12-22-platform-architecture.md](../designs/2026-12-22-platform-architecture.md)
- 字段级详细设计：[2026-12-23-platform-architecture-design.md](../designs/2026-12-23-platform-architecture-design.md)
