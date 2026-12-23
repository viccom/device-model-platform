# device-model-platform

工业设备模型目录（Rust）：厂商 / 品类 / 型号 / 年款版本 / 点表 / 通讯档案 / 业务子集 / 消费投影。
平台是**型号库**，不是设备资产库——一个模型描述一批档案基本相同的设备，设备个体归采集侧（rs-iot / 现场）。

> 状态：M0 骨架（仓库与文档体系已建，业务功能未实施）。路线见 [架构与路线 M0–M3](docs/designs/2026-12-22-platform-architecture.md)。

## 它解决什么

现场拿到一台设备，需要快速定位「它是什么型号、有哪些点、怎么连」，而不是从零手写点表。
平台把这份**型号档案**版本化管起来，并向 rs-iot 输出确定性的编译产物（命名投影），让边缘侧「建设备即接入」。

## 快速开始

```bash
just check        # fmt + docs + clippy + test（本机门禁）
cargo run -j 2    # 打印版本，验证骨架
```

## 文档

- 决策：[平台范围、身份与版本](docs/decisions/2026-12-22-platform-scope-identity-versioning.md)
- 架构与路线：[M0–M3](docs/designs/2026-12-22-platform-architecture.md)
- 文档纪律：[conventions/documentation.md](docs/conventions/documentation.md)
- 索引：[docs/README.md](docs/README.md)

## 与 rs-iot 的关系

- 平台是型号库的**主**；rs-iot 是消费方，只读消费投影产物，`devreg`（设备个体）永远在 rs-iot 本地。
- 同步契约的**权威源在本仓**：[架构与路线](docs/designs/2026-12-22-platform-architecture.md) §四。
- rs-iot 侧实现见 rs-iot 仓库 `docs/decisions/2026-12-22-device-model-platform-sync.md`。

## 非目标

设备资产管理（EAM）、采集运行时、历史存储、报警判定、条码/序列号管理、完整 OPC UA DI / Companion 实现。

