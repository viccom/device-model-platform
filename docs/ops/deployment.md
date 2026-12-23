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
```

环境变量覆盖：`DMP_DB_URL`、`DMP_BIND`、`DMP_PUBLIC_URL`、`DMP_TOKEN`、`DMP_LOG`、`DMP_CONFIG`。

安全清单：

- 生产必须用 `DMP_TOKEN` 注入 bootstrap admin token，不写进仓库/镜像。
- 只读消费方（看板、同步器）应创建 `viewer` 用户 token；发布/退役只给 `admin`。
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

监控抓取：`GET http://127.0.0.1:20020/metrics`（Prometheus 文本格式，公开端点；生产上由反向代理限制来源网段）。

## 4. 同步器

```bash
export DMP_SYNC_PLATFORM_URL=https://models.example.com
export DMP_SYNC_PLATFORM_TOKEN='<viewer-or-admin-token>'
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
