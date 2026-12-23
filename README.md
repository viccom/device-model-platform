# device-model-platform

工业设备模型目录（Rust）：厂商 / 品类 / 型号 / 年款版本 / 点表 / 通讯档案 / 业务子集 / 消费投影。
平台是**型号库**，不是设备资产库——一个模型描述一批档案基本相同的设备，设备个体归采集侧（rs-iot / 现场）。

> 状态：M1–M2 已实施；M3 第一切片已实施（BusinessProfile/Document CRUD、业务子集/资料投影开关、SQLite 主测试面、PostgreSQL 可选门控）。路线见 [架构与路线 M0–M3](docs/designs/2026-12-22-platform-architecture.md)。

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

API 使用 Bearer Token；`/healthz`、`/readyz` 不鉴权。主要入口：

- `GET/POST /api/v1/vendors`、`GET/PATCH /api/v1/vendors/{vendor_id}`
- `GET/POST /api/v1/categories`、`GET/PATCH /api/v1/categories/{category_id}`
- `GET/POST /api/v1/models`、`GET/PATCH /api/v1/models/{model_code}`
- `GET/POST /api/v1/models/{model_code}/versions`、`GET/PATCH/DELETE /api/v1/models/{model_code}/versions/{revision}`、`POST .../publish`、`POST .../retire`
- `GET/POST /api/v1/models/{model_code}/business-profiles`、`GET/PATCH/DELETE /api/v1/models/{model_code}/business-profiles/{profile_id}`、`POST .../publish`
- `GET/POST /api/v1/documents`、`GET/PATCH/DELETE /api/v1/documents/{doc_id}`
- `GET/POST /api/v1/projections`、`GET/PATCH/DELETE /api/v1/projections/{name}/{version}`、`POST .../publish`
- `GET /api/v1/sync/bundle?projection=rs-iot-edge@3&models=acme-dtz341@3`
- `GET /api/v1/search?q=...&vendor_id=...&category_id=...`

PostgreSQL 可选测试：`DMP_TEST_PG_URL=postgres://... just test-pg`（仅指向专用测试库）。

## 文档

- 决策：[平台范围、身份与版本](docs/decisions/2026-12-22-platform-scope-identity-versioning.md)
- 决策：[BusinessProfile 与 Document V1](docs/decisions/2026-12-23-business-profile-document-v1.md)
- 架构与路线：[M0–M3](docs/designs/2026-12-22-platform-architecture.md)
- 文档纪律：[conventions/documentation.md](docs/conventions/documentation.md)
- 索引：[docs/README.md](docs/README.md)

## 与 rs-iot 的关系

- 平台是型号库的**主**；rs-iot 是消费方，只读消费投影产物，`devreg`（设备个体）永远在 rs-iot 本地。
- 同步契约的**权威源在本仓**：[架构与路线](docs/designs/2026-12-22-platform-architecture.md) §四。
- rs-iot 侧实现见 rs-iot 仓库 `docs/decisions/2026-12-22-device-model-platform-sync.md`。

## 非目标

设备资产管理（EAM）、采集运行时、历史存储、报警判定、条码/序列号管理、完整 OPC UA DI / Companion 实现。

