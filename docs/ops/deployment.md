# 部署、升级与回滚

> **状态**：有效

## 1. 构建产物

```bash
cargo build --release --workspace -j 2
```

- 平台服务：`target/release/device-model-platform`
- 同步器：`target/release/dmp-sync`
- 产物应落 `bin-backup/<服务名>/<日期>-<commit>/` 这类稳定副本，再由服务管理器引用；不要直接托管 `target/` 路径（`cargo test`/换 feature 会覆盖）。

## 2. 配置

最小配置：

```toml
[server]
bind = "127.0.0.1:20020"
public_url = "https://models.example.com"

[db]
url = "sqlite:/var/lib/device-model-platform/platform.db"
max_connections = 4

[auth]
token = "change-me"

[integrations]
# 可选：管理台型号页「适用脚本」深链到 iot-script-hub；留空则不渲染入口
# hub_base_url = "https://luascr.px.metme.top"
```

环境变量覆盖：`DMP_DB_URL`、`DMP_BIND`、`DMP_PUBLIC_URL`、`DMP_TOKEN`、`DMP_LOG`、`DMP_CONFIG`、`DMP_HUB_URL`。

`server.public_url` 与 `integrations.hub_base_url` 共用同一规范化判据（裁末尾 `/`、空串归未设置、只收 http(s)），
配置加载期拒绝非法值。管理台经 `GET /api/v1/meta`（viewer 及以上）读取 `hub_base_url`。

### 2.1 前端静态托管

服务二进制**不内嵌前端**。`pnpm --dir frontend build` 产出 `frontend/dist/`，由反向代理站点以静态文件托管，
SPA 回退由反代片段 `try_files $uri $uri/ /index.html` 提供；`/api/`、`/healthz`、`/readyz` 反代到服务端口。
升级前端 = 替换站点静态目录（先备份旧目录，再原子 `mv`），不需要重启服务。

安全清单：

- 生产必须用 `DMP_TOKEN` 注入 bootstrap admin token，不写进仓库/镜像。
- 只读消费方（看板、同步器）可匿名访问 sync 两面（2026-12-30 起，见 decisions ADR）；需要访问其它读面时创建 `viewer` 用户 token；发布/退役只给 `admin`。
- 平台默认监听 `127.0.0.1`；对外由反向代理终结 TLS。
- `/healthz`、`/readyz` 公开；`/api/v1/*` 全部要求 Bearer Token。

## 3. 运行

直接运行：

```bash
device-model-platform serve --config /etc/device-model-platform/config.toml
```

systemd 示例：

```ini
[Unit]
Description=device-model-platform
After=network.target

[Service]
WorkingDirectory=/var/lib/device-model-platform
ExecStart=/opt/device-model-platform/device-model-platform serve --config /etc/device-model-platform/config.toml
Environment=DMP_TOKEN=%d/token
Restart=on-failure
User=device-model-platform

[Install]
WantedBy=multi-user.target
```

反向代理：Nginx/Caddy/1Panel 终结 TLS，反代到 `127.0.0.1:20020`；保留 `Authorization` 头。

### 3.1 实际布局（px.metme.top，2026-12-24）

| 路径 | 说明 |
|---|---|
| `/opt/device-model-platform/bin/device-model-platform` | release 二进制（开发机构建，glibc 需求 ≤ 2.34，目标机 2.35） |
| `/opt/device-model-platform/config.toml` | `dmp:dmp 0600`，含 bootstrap token；已配 `[integrations] hub_base_url = "https://luascr.px.metme.top"` |
| `/opt/device-model-platform/data/platform.db` | SQLite（`ReadWritePaths`） |
| `/opt/device-model-platform/backup/<时间>-pre-<commit>/` | 升级前的二进制、配置与前端目录副本 |
| `/opt/1panel/www/sites/models.px.metme.top/index/` | 前端静态目录（1Panel 站点 id 19，泛域名证书 `*.px.metme.top`） |
| `/etc/systemd/system/device-model-platform.service` | `User=dmp` + `ProtectSystem=strict` 等加固 |

站点必须在 1Panel 中创建（走面板 API，手改 `conf.d` 面板看不到）；`/metrics` 不在反代白名单内，仅本机可抓。

监控抓取：`GET http://127.0.0.1:20020/metrics`（Prometheus 文本格式，公开端点；生产上由反向代理限制来源网段）。

## 4. 同步器

```bash
export DMP_SYNC_PLATFORM_URL=https://models.example.com
export DMP_SYNC_PLATFORM_TOKEN='<viewer-or-admin-token>'   # sync/bundle 已匿名可读；带 token 亦兼容
export DMP_SYNC_RSIOT_TOKEN='<rs-iot-jwt>'
dmp-sync --projection rs-iot-edge@3 --models acme-dtz341@3 \
  --rsiot-url http://127.0.0.1:20000
```

- 成功输出一行 JSON：`projection/fetched/applied/skipped`；失败 stderr JSON + 非零退出。
- 重试仅覆盖传输错误、408、429、5xx；schema/hash/4xx 立即失败。

## 5. 升级

1. 备份数据库（见 [备份与恢复](backup-restore.md)）。
2. 构建新 release，落 `bin-backup/<服务>/<日期>-<commit>/`。
3. 停服务 → 替换二进制/配置 → 启动。
4. 验证：`/healthz`、`/readyz`、一次 `dmp-sync`、`GET /api/v1/sync/status`。

迁移在启动时自动执行（`sqlx::migrate!`）。新增迁移文件后如本地增量构建未生效，触碰 `src/store/db.rs` 强制宏重扫；干净构建不受影响。

## 6. 回滚

1. 停服务。
2. 恢复上一版二进制与配置。
3. 若新版本已执行破坏性迁移，恢复升级前备份（见 [备份与恢复](backup-restore.md)）。
4. 启动并重复健康检查。

回滚前确认没有平台托管模型正在被 rs-iot 采集；平台侧 `retire` 只改状态，rs-iot 侧按引用守卫决定能否删除。
