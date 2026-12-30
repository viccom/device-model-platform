# device-model-platform — 项目规则（Codex）

> 状态：M1–M2 已实施；M3 已实施第一切片、同步器 CLI、RBAC、request_id、审计查询、`/metrics` 与管理 UI（BusinessProfile/Document CRUD、投影可选应用、`dmp-sync` 拉取/校验/apply、viewer/editor/admin 权限矩阵、`x-request-id`、审计查询、Prometheus 指标、rs-iot P3 契约级 golden 联调、Vue 3 管理台与真实 SQLite 联调；OIDC/密码登录与真实部署验收待实施）。
> 本文件是项目级硬约束；`docs/` 是设计与决策说明。冲突时以本文件、`docs/decisions/` 与 `docs/designs/` 为准。
> 工程纪律沿用 rs-iot 仓库（cargo `-j 2`、文档宪法、TDD、证据三态）；本文只写本仓特有事实。

## 1. 项目定位与不变量

以下是不变量，任何任务都不得绕过：

- **平台是设备模型目录（型号 + 年款版本），不是设备资产库**：不管单台设备的序列号、条码、位置、维修记录；设备个体归 rs-iot / 现场。
- **版本发布后不可变**：要改就发新 revision；revision 在型号内单调递增、永不复用。
- **rs-iot 是消费方**：平台是型号库的主，rs-iot 只读消费命名投影的编译产物；平台不直连 rs-iot 的 lux，rs-iot 不消费平台 schema。
- **条码/序列号不属于平台职责**：平台只提供多快捷方式检索（候选键 + 别名 + OEM 等价）。
- **同步契约的权威源在本仓**：bundle 格式、版本规则、错误码语义见 `docs/designs/2026-12-22-platform-architecture.md` §四；改契约必须走 ADR 并同步消费方。
- **不做**：设备资产管理（EAM）、采集运行时、历史存储、报警判定、完整 OPC UA DI / Companion。
- 不提交密钥、token、密码、私钥、`.env`；不把 secret 写进日志/错误信息/提交信息。

## 2. 必读顺序

每个新会话按顺序读：

1. `AGENTS.md`（本文件）
2. `docs/decisions/2026-12-22-platform-scope-identity-versioning.md`
3. `docs/designs/2026-12-22-platform-architecture.md`
4. `docs/designs/2026-12-23-platform-architecture-design.md`（详细架构设计 v1.1）
5. `docs/conventions/documentation.md`

## 3. 目录

```text
device-model-platform/
  AGENTS.md
  README.md
  justfile
  rust-toolchain.toml
  scripts/check_docs.py
  crates/dmp-sync/           # 独立同步器 crate（CLI + 可测试同步核心）
  docs/
    README.md                  # 唯一索引
    conventions/               # 规范约束
    decisions/                 # ADR（日期前缀）
    designs/                   # 设计定稿（日期前缀）
  src/                         # 平台服务：domain/store/projection/api
  frontend/                    # 管理 UI：Vue 3 + Vite + TypeScript + Pinia + Vue Router
```

## 4. 环境与资源

- 工具链钉 `1.100.1`（`rust-toolchain.toml`），与 rs-iot 同版。
- 所有 cargo 命令**务必带 `-j 2`**（本机内存约束，沿用工作区约定）。
- 存储：初版同时支持 SQLite 与 PostgreSQL（sqlx 双后端）；自动化测试以 SQLite 为主，PG 走环境门控（`DMP_TEST_PG_URL`）。
- 前端：Node 22+ / pnpm（锁文件 `frontend/pnpm-lock.yaml`）；`frontend/node_modules` 不入库。
- 清理 `target/` 前先确认没有编译在跑：`pgrep -x cargo; pgrep -x rustc; pgrep -x rust-lld`；优先 `cargo clean -p <crate>`，不要删 `~/.cargo/registry`、`~/.cargo/git`。

## 5. 命令与门禁

```bash
just fmt          # cargo fmt --all --check
just docs         # 文档宪法：状态块/实施块/索引/链接/代码路径
just lint         # cargo clippy -j 2 --all-targets -- -D warnings
just test         # cargo test -j 2
just check        # 以上全部
just frontend-check  # 前端 ESLint + typecheck + Vitest + build（先安装 frontend 依赖）
just frontend-e2e    # Playwright 主流程（mock API，确定性）
```

任何任务完成前必须跑与改动范围匹配的最窄门禁；里程碑结束跑 `just check`。
CI 定义在 `.github/workflows/ci.yml`（fmt/docs/clippy/全量测试 + PG service 跑 `pg_smoke` + 独立 frontend job）。

## 6. 测试策略

- 任务级 TDD：先写能失败的测试，再实现；断言行为，不写永远为真的测试。
- **契约 golden 测试是核心**：`模型版本 + 投影版本 → 产物 JSON` 必须逐字节确定。
- 纯函数优先（版本状态机、投影编译、候选键解析），I/O 边界薄。

## 7. 文档纪律

- 六类分域、日期前缀、头部状态块、`docs/README.md` 唯一索引、相对链接、归档即 `git rm`——沿用 rs-iot 的文档宪法，细则见 `docs/conventions/documentation.md`。
- **跨仓引用用文字不用链接**：引用 rs-iot 等兄弟仓库时写「rs-iot 仓库 `docs/...`」。
- 改文档后跑 `just docs`；红了按报错逐条修。

## 8. Git 与提交

- 允许在本仓本地提交；禁止 push、force-push、改写历史（除非用户明确要求）。
- 提交信息用英文，说明「改了什么、为什么」；不提交 `target/`、日志、密钥、生成物（`Cargo.lock` 除外）。
- 提交保持原子性：一个提交只做一件事。

## 9. 完成定义

任务完成 = 代码 + 测试 + 相关文档/schema + `just check` 全绿 + 无无主 TODO + 无密钥。

## 10. 与 rs-iot 的接口

- **契约权威源**：本仓 `docs/designs/2026-12-22-platform-architecture.md` §四。
- **消费侧实现**：rs-iot 仓库 `docs/decisions/2026-12-22-device-model-platform-sync.md` 与 `docs/designs/2026-12-22-device-model-platform-sync-plan.md`。
- 改契约必须两边同改；冲突时以本仓契约为准，并回改消费方文档。

## 11. 当前下一步

M1–M3 第一切片、同步器 CLI、RBAC、request_id、审计查询、`/metrics` 与管理 UI 已完成：目录 CRUD、候选键/别名/OEM 检索、ETag 乐观锁、ModelVersion 生命周期（draft/publish/retire）、content hash、Projection 编译与 bundle、Modbus/OPC UA 地址校验、BusinessProfile/Document CRUD、投影可选应用，workspace 内的 `dmp-sync`（拉取、schema/hash 校验、本地 rs-iot apply、指数退避重试），viewer/editor/admin 权限矩阵、`users` 表与一次性 API Token、审计 actor 身份、`x-request-id`、审计查询面与 Prometheus 指标；`frontend/` 已实现 Vue 3 管理台并完成真实 SQLite 联调。rs-iot P3 已用本仓实际 bundle 快照完成 apply/status 跨仓契约级验证。下一步 M3：OIDC/密码登录、真实部署联调与人工验收、管理 UI 后续增强（导入导出等）。
- **已排期计划（accepted，未开工）**：bundle ed25519 分离签名——目录分发面与 iot-script-hub 统一为优选机制（`docs/decisions/2026-12-30-bundle-ed25519-signing-plan.md`）；触发条件 = bundle 经 CDN/镜像分发、不可控网络开放匿名面、或便携包要求离线验真（见该 ADR §7）。

