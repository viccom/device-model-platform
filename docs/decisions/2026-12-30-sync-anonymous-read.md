# ADR：sync 消费面（catalog / bundle）改为匿名只读

> **状态**：implemented（本地验证通过；px 生产部署待运维放行）
> **日期**：2026-12-30
> **实施**：2026-12-30 路由分层（sync 移出鉴权层）+ 测试；px 部署单独执行
> **代码**：`src/api/mod.rs`（`router()`：`sync::router()` 与 protected 并列 nest 于 `/api/v1`）、`src/api/sync.rs`（模块红线注释）
> **测试**：`tests/sync_anonymous_e2e.rs`（匿名两 GET 200；匿名写/非 sync 读 401；未发布投影匿名与登录同码非 200）
> **遗留**：px 生产部署与公网复测（本地全绿后由用户放行执行）
> **关联**：[同步消费契约](2026-12-23-sync-consumer-contract.md)、[RBAC V1](2026-12-23-rbac-v1.md)、[平台范围/身份/版本](2026-12-22-platform-scope-identity-versioning.md)、rs-iot 仓库 `docs/decisions/2026-12-22-device-model-platform-sync.md`

## 1. 问题

便携包（rsiot-desktop rs-iot 演示包）内置了 DMP 消费链（管理台「设备模型市场」页 →
`GET /api/v1/sync/catalog`）。DMP 的 V1 设计里 `/api/v1` 全部要求 Bearer：

- 要么每个便携包打包时注入平台 token（`RSIOT_DMP_TOKEN` 机制）——实测这是运维陷阱：
  打包漏注入 → 用户一点市场页就 `401 unauthorized`（2026-12-30 便携包现场即此因）；
  注入了 → token 随 zip 公开分发，且轮换时**所有已分发的包全部失效**，需要人手换 token。
- 要么改变鉴权边界。

关键事实（读代码核实，非推断）：**DMP 的 token 没有任何过期机制**——bootstrap token 与
用户 `dmp_` token 都不存有效期（`src/api/auth.rs`、`src/store/user.rs` 无 expire/ttl），
「token 到期」这个担忧本身不成立；痛点是**分发形态不该要求持有秘密**。

## 2. 决策

**`GET /api/v1/sync/catalog` 与 `GET /api/v1/sync/bundle` 改为匿名只读**；其余一切维持 Bearer + RBAC。

实现是路由分层而非中间件放行：`sync::router()`（只含两个 GET）从 protected 摘出，与
protected 并列 nest 在 `/api/v1` 下——`require_auth` 的 `route_layer` 只作用于 protected 内路由，
公开面在结构上**不可能**漂进写端点。

### 固定边界（红线，测试钉住）

| 面 | 匿名 | 依据 |
|---|---|---|
| `GET /sync/catalog`、`GET /sync/bundle` | ✅ 200（已发布投影） | 本 ADR |
| 未发布投影的 sync 读 | ❌ 与登录态同码非 200（状态判定在 handler 内，两层共用，不泄漏草案） | 测试 3 |
| 任何写端点（vendors/models/projections/users…） | ❌ 401 | 测试 2 |
| 非 sync 的读端点（vendors/users/audit…） | ❌ 401 | 测试 2 |
| **未来的设备模型上传 / rs-iot→DMP 推送** | ❌ 必须挂 protected 层 + **绑定用户身份**（审计 actor 可追溯是谁上传） | 设计约束，见 §4 |

`src/api/sync.rs` 的模块注释写明：**禁止向该模块添加非 GET 路由**——加写路由等于直接公开写权。

## 3. 备选与放弃理由

- **B. 打包注入 viewer token**：token 随 zip 扩散即公开秘密；DMP token 不过期 → 想吊销时只能重建
  全部包。放弃。
- **C. 反代层给 sync 路径注 token 头**：秘密挪进 nginx 配置，迁移/复制环境时最容易漏，且机制隐蔽。放弃。
- **A（选定）的代价**：已发布投影的目录内容（型号/点表/单位/通讯档案等出厂元数据）可被公开读取与爬取。
  这符合平台定位——型号库本就是给生态消费的目录（无现场数据、无隐私、无资产信息）；
  px 上 iot-script-hub 的目录面（`/catalog`）已是同形态先例。

## 4. 与不变量的一致性

- **不改同步契约 §四**：bundle/catalog 的 wire 格式、错误码、golden 产物逐字节不变——本 ADR 只动**访问控制**。
- **rs-iot 是消费方**不变：消费链仍然只读 sync 两面；`devmodel_catalog_token` 配置键**保留**——
  带 token 的请求不受影响（兼容私有化部署里继续收紧的场景，见 §5）。
- **上传 ≠ 消费**：若未来开放「rs-iot 现场型号回流平台」，那是新的写端点族：必须走
  protected + 绑定用户（用户 token / 未来的机器身份），并另立 ADR 定配额、审核流与审计。
  匿名面**永远**只包含只读 sync。

## 5. 部署与运维

- 无配置变更、无迁移；升级 = 换二进制重启服务。
- 想要「私有目录」的部署：在反代层对 `/api/v1/sync/*` 加 IP 白名单或自行恢复鉴权即可，
  平台不内置该开关（避免双面语义）。
- 消费端（便携包 / dmp-sync / rs-iot）零配置即可用；已有 token 配置的继续工作，无行为差异。
- 监控：sync 匿名流量计入现有 `/metrics`；如出现滥用可反代限流，不影响鉴权面。

## 6. 验证证据

- `tests/sync_anonymous_e2e.rs` 3/3（先红后绿：改前匿名 sync 实测 401，与便携包现场报错逐字一致）；
- 全量 `cargo test -j 2`：149 通过 / 0 失败 / 3 ignored（PG 门控）；`just fmt`/`just lint`/`just docs` 见提交时输出。
- 线上复测（px 部署后执行）：匿名 `curl 'https://models.px.metme.top/api/v1/sync/catalog?projection=rs-iot-edge%403'` 应 200。
