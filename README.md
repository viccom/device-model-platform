# device-model-platform

工业设备模型目录（Rust）：厂商 / 品类 / 型号 / 年款版本 / 点表 / 通讯档案 / 业务子集 / 消费投影。
平台是**型号库**，不是设备资产库——一个模型描述一批档案基本相同的设备，设备个体归采集侧（rs-iot / 现场）。

> 状态：M1–M2 已实施；M3 第一切片、同步器 CLI、RBAC、request_id/审计查询、`/metrics` 与管理 UI 已实施（BusinessProfile/Document CRUD、业务子集/资料投影开关、`dmp-sync` 拉取/校验/apply、viewer/editor/admin 权限矩阵、`x-request-id`、审计查询、Prometheus 指标、SQLite 主测试面、PostgreSQL 可选门控、Vue 3 管理台）。OIDC/密码登录与真实部署人工验收待实施。路线见 [架构与路线 M0–M3](docs/designs/2026-12-22-platform-architecture.md)。

## 它解决什么

现场拿到一台设备，需要快速定位「它是什么型号、有哪些点、怎么连」，而不是从零手写点表。
平台把这份**型号档案**版本化管起来，并向 rs-iot 输出确定性的编译产物（命名投影），让边缘侧「建设备即接入」。

## 快速开始

```bash
just check        # fmt + docs + clippy + test（本机门禁）
cargo run -j 2 -- --version
cp config.example.toml config.toml
cargo run -j 2 -- serve   # REST API：127.0.0.1:20020
```

## 管理前端（Vue 3）

```bash
cd frontend
pnpm install
pnpm dev                  # http://127.0.0.1:5275；/api 代理到 DMP_API_BASE（默认 127.0.0.1:20020）
```

- 使用平台 bootstrap `[auth].token` 或管理员创建的用户 Token 登录；角色为 viewer / editor / admin。
- 已覆盖总览、定位、型号/版本/资料/业务子集/标识/Bundle、厂商、品类、投影、资料、用户与审计。
- 可选环境变量：`DMP_API_BASE`（Vite 代理目标）、`VITE_API_BASE`（直接 API 基址）、`CHROME_PATH`（Playwright 本机 Chromium）。
- 门禁：`just frontend-check`（ESLint + typecheck + Vitest + build）、`just frontend-e2e`（Playwright，mock API 确定性运行）。

### 同步到本地 rs-iot

`dmp-sync` 是 workspace 内的独立 CLI：拉取平台 bundle，校验 schema、provenance 一致性（`model_id`/projection）与逐模型 `content_hash`，
再原样 POST 到本地 rs-iot `/api/v1/sync/apply`。它不持有状态，不访问 lux，也不向平台回写。

```bash
export DMP_SYNC_PLATFORM_URL=https://models.example.com
export DMP_SYNC_PLATFORM_TOKEN='<platform-token>'
export DMP_SYNC_RSIOT_TOKEN='<rs-iot JWT>'
cargo run -j 2 -p dmp-sync -- \
  --projection rs-iot-edge@3 \
  --models acme-dtz341@3 \
  --rsiot-url http://127.0.0.1:8790
```

- 可选过滤：`--vendor`、`--category`、`--include-retired`；`--models` 支持逗号分隔。
- 重试：传输错误、408、429、5xx 默认重试 3 次（指数退避）；schema/hash 错误与其它 4xx 立即失败。
- 成功时 stdout 输出一行 JSON 摘要（`projection/fetched/applied/skipped`）；失败时 stderr 输出 JSON 错误并以非零码退出。
- 所有参数都有 `DMP_SYNC_*` 环境变量；令牌只从参数/环境变量读取，不写日志。

API 使用 Bearer Token；`/healthz`、`/readyz` 不鉴权。主要入口：

- `GET/POST /api/v1/vendors`、`GET/PATCH /api/v1/vendors/{vendor_id}`
- `GET/POST /api/v1/categories`、`GET/PATCH /api/v1/categories/{category_id}`
- `GET/POST /api/v1/models`、`GET/PATCH /api/v1/models/{model_code}`
- `GET/POST /api/v1/models/{model_code}/versions`、`GET/PATCH/DELETE /api/v1/models/{model_code}/versions/{revision}`、`POST .../publish`、`POST .../retire`
- `GET/POST /api/v1/models/{model_code}/business-profiles`、`GET/PATCH/DELETE /api/v1/models/{model_code}/business-profiles/{profile_id}`、`POST .../publish`
- `GET/POST /api/v1/documents`、`GET/PATCH/DELETE /api/v1/documents/{doc_id}`
- `GET/POST /api/v1/users`、`PATCH /api/v1/users/{user_id}`、`POST /api/v1/users/{user_id}/token`（admin）
- `GET /api/v1/me`（当前用户身份与角色）
- `GET /api/v1/audit?entity_type=&entity_id=&action=`（admin）
- `GET /healthz`、`GET /readyz`、`GET /metrics`（公开）
- `GET/POST /api/v1/projections`、`GET/PATCH/DELETE /api/v1/projections/{name}/{version}`、`POST .../publish`
- `GET /api/v1/sync/bundle?projection=rs-iot-edge@3&models=acme-dtz341@3`
- `GET /api/v1/search?q=...&vendor_id=...&category_id=...`

PostgreSQL 可选测试：`DMP_TEST_PG_URL=postgres://... just test-pg`（仅指向专用测试库）。

## 文档

- 决策：[平台范围、身份与版本](docs/decisions/2026-12-22-platform-scope-identity-versioning.md)
- 决策：[BusinessProfile 与 Document V1](docs/decisions/2026-12-23-business-profile-document-v1.md)
- 架构与路线：[M0–M3](docs/designs/2026-12-22-platform-architecture.md)
- 管理 UI：[原型设计与实施记录](docs/designs/2026-12-23-management-ui-design.md)
- 文档纪律：[conventions/documentation.md](docs/conventions/documentation.md)
- 索引：[docs/README.md](docs/README.md)

## 与 rs-iot 的关系

- 平台是型号库的**主**；rs-iot 是消费方，只读消费投影产物，`devreg`（设备个体）永远在 rs-iot 本地。
- 同步契约的**权威源在本仓**：[架构与路线](docs/designs/2026-12-22-platform-architecture.md) §四。
- RBAC：viewer/editor/admin；`[auth].token` 是 bootstrap admin，其它用户 token 由 admin 创建并只显示一次，详见 [RBAC V1](docs/decisions/2026-12-23-rbac-v1.md)。
- rs-iot 侧实现见 rs-iot 仓库 `docs/decisions/2026-12-22-device-model-platform-sync.md`。

## 非目标

设备资产管理（EAM）、采集运行时、历史存储、报警判定、条码/序列号管理、完整 OPC UA DI / Companion 实现。

