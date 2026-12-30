# ADR：bundle 加 ed25519 分离签名（对齐 Hub 优选机制）

> **状态**：accepted（机制选型已定——与 Hub 统一为「分离签名 + 编译期公钥验签」，定为目录分发面的优选机制；暂不排期实施）
> **日期**：2026-12-30
> **实施**：未开始
> **代码**：未落地。拟新增：`src/projection/sign.rs`（移植 Hub 签名模块）、sync 签名端点（`src/api/sync.rs` 扩展）；消费侧改动落在 rs-iot 仓库（文字描述见 §5，跨仓不建链接）
> **测试**：未落地。拟新增 tests/sync_signing_e2e.rs；golden 用例（tests/sync_cli_contract.rs 等）应零 diff
> **遗留**：全部（签名端点、私钥配置、meta 公钥暴露、rs-iot 验签接线、双仓文档回改、px 密钥部署）
> **关联**：[同步消费契约](2026-12-23-sync-consumer-contract.md)、[sync 匿名只读 ADR](2026-12-30-sync-anonymous-read.md)、[RBAC V1](2026-12-23-rbac-v1.md)、[架构设计 §七 API 面](../designs/2026-12-22-platform-architecture.md)、rs-iot 仓库 `docs/decisions/2026-12-22-device-model-platform-sync.md`

## 1. 问题与定位

sync 匿名只读面（见关联 ADR）上线后，目录/投影 bundle 的真实性完全依赖 **TLS 通道 + 端点身份**：
只要消费者信任 `models.px.metme.top` 这个源，链路就是安全的。以下场景会让这个前提变脆：

- bundle 走 CDN / 镜像 / 第三方仓储分发（源不再是平台本身）；
- 反代/TLS 配置失误、证书替换、或便携包被引导指向克隆站；
- 未来把匿名读面开放给不可控网络环境。

iot-script-hub 已经用 **ed25519 分离签名**解决同类问题（目录 `index.json` + `.sig` 端点 +
rs-iot 编译期内置公钥验签）。本 ADR 决策：**平台目录分发面统一到同一机制**，并将其定为
两个平台共同的**优选机制**——新分发面设计一律按「内容可独立验真，不依赖通道信任」出发。

**现状判断（诚实）**：单源自建 + HTTPS 的今天，本项属于**加固而非修缺**，故 accepted 不排期；
触发实施的信号见 §7。

## 2. 决策：分离签名，签名域 = canonical(models[])

与 Hub 同构但刻意避开 envelope 字节变更：

1. **签名对象**：`canonical_json({"schema":1, "projection":"<name@ver>", "models":[…]})` ——
   即 envelope 中内容确定的 `models[]` 子数组（逐模型 `content_hash` 已保证其确定性）。
   签名是**带外旁证**，不进 envelope → **bundle wire 字节零变更**，golden 契约测试不动，
   §四 同步契约的形式本体不受影响（本 ADR 只给契约**追加**一个可选的旁证端点）。
2. **端点**：拟建 `GET /api/v1/sync/bundle.sig?projection=…&models=…&vendor=…&category=…`
   （匿名只读，与 sync 两面同层同红线：只允许 GET）；服务端用与 bundle **完全相同的选集逻辑**
   重算 models[] 后签名。响应体 = 裸 64 字节签名（`application/octet-stream`），与 Hub 的
   index.json.sig 同格式（rs-iot 现有验签解析直接复用）。
3. **密钥**：`DMP_SIGNING_KEY`（32 字节 hex 私钥）经环境变量注入，不入库、不写日志、不进镜像；
   公钥由配置暴露或 `/api/v1/meta` 增加 `signing_public_key` 字段（自描述，便利但不作为信任来源）。
   便携包/rs-iot 侧以**编译期内置公钥 + 配置公钥列表**为信任锚，形态照抄 Hub 的
   `verify_index` / `catalog_verify_keys` 多公钥轮换探验。
4. **降级语义**：未配置私钥 → `.sig` 端点返回 503（或 404），bundle/catalog 照常工作；
   消费方未配置 `devmodel_verify_keys` → 不验签（与今天行为一致）。**配了才强制**，绝不静默半验。

### 为什么不选另外两种形态

- **envelope 内加 `signature` 字段**：改动 §四 契约的 wire 字节，两侧 golden 全量重验；收益不比分离签名多。否。
- **签整个 envelope**：envelope 的 generated_at/synced_at 是墙钟（projection/mod.rs 现状），
  两次请求字节不一致，签名对不上；除非把时间戳改为内容推导（Hub 用
  snapshot_generated_at_filtered 这么做）——那同样是动 wire 语义。用 canonical(models[]) 绕开。否。

## 3. 与 Hub 机制的一致性（"统一"具体统一什么）

| 维度 | Hub 现状 | 本方案 | 一致 |
|---|---|---|---|
| 签名算法/格式 | 裸 64 字节 ed25519（ed25519-dalek 2） | 同库同格式 | ✅ |
| 签名载体 | 独立 `.sig` GET 端点 | 独立 `.sig` GET 端点 | ✅ |
| 信任锚 | 消费方编译期内置公钥 + 配置多公钥 | 同款（rs-iot 已有该设施） | ✅ |
| 签名对象 | index.json 原始字节（generated_at 内容推导 → 字节确定） | canonical(models[])（content_hash 体系保证确定） | 思路同：只签确定性字节 |
| 匿名公开面 | `/catalog/*` | `/api/v1/sync/*` 三面 | ✅（红线相同：只许 GET） |

## 4. 兼容性与不变量

- 旧数据零迁移；bundle/apply 幂等语义、错误码、`adopt/detach/retire` 不变。
- 匿名读边界不因本方案扩大：`.sig` 与两面同属 sync 只读面；**写面与未来的设备模型上传
  仍然永远 protected + 绑定用户**（sync 匿名 ADR 的红线原文适用）。
- dmp-sync 同步器可不改（继续走 HTTPS 信任）；后续可选支持 `--verify-key`。

## 5. 消费侧（rs-iot，跨仓文字描述）

rs-iot 的 devmodel pull 链路（api/routes_sync.rs 的 pull → model/platform.rs fetch_bundle →
model/sync.rs apply_bundle）在 fetch 与 apply 之间插入验签步：拉 `.sig` → 用内置/配置公钥
对 canonical(models[]) 验签 → 失败即拒绝落库并上报 `signature_invalid`。插件 lua_core 的
stdlib_sync 已有裸签名解析与多公钥探验实现，可直接上抽复用；新增配置键
`devmodel_verify_keys`（形状照 `lua_package_verify_keys`）。

## 6. 实施前必须完成的验证（进排期时第一步）

1. **全量确认 envelope 级 generated_at/synced_at 无任何逻辑依赖**（已初查：dmp-sync 与
   rs-iot apply_bundle 只消费 models[]；尚需扫 pull 回执、status、审计与前端展示路径），
   确保签名域 = models[] 无死角。
2. **确认 canonical_json 序列化在两侧字节一致**（DMP 已有 canonical 工具；rs-iot 验签侧重建
   同一字节必须走同一实现或按原文透传——**方案取"验签方对收到的 bundle 里的 models[] 原文
   做 canonical 化"**，需在实施设计中钉死，防止双重序列化漂移）。
3. 密钥轮换流程演练（两把公钥并存 → 换私钥 → 旧包仍可验）。

## 7. 触发实施的条件（何时从 accepted 转排期）

- 任何 bundle/目录内容开始经 CDN/镜像/第三方分发；或
- 匿名读面被用于跨组织/不可控网络环境；或
- 便携包要对外发布且要求离线可验真。

## 8. 运维成本与风险（如实）

- 新增一把**需要保管的秘密**（签名私钥）与相应的备份/轮换纪律——这正是当初 token 方案被
  否掉的负担形态，区别在于：**签名私钥不进任何便携包**，泄露只影响"伪造新 bundle"，
  吊销 = 换公钥重新发布包，不波及消费端凭据。
- 实施工作量预估：DMP 侧 ~150 行 + 测试（多数从 Hub 移植）；rs-iot 侧 ~80 行接线 + 测试；
  双仓各一篇文档回改 + px 部署演练。
- 不做的时间窗内，风险敞口 = 匿名读面的真实性完全依赖 HTTPS（已在匿名读 ADR §5 记录）。
