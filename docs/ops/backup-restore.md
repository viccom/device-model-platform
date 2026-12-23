# 备份与恢复

> **状态**：有效

## 1. 范围

平台只存结构化目录数据（厂商/品类/型号/版本/投影/业务子集/资料元数据/用户/审计）。资料文件本身是外链，不在备份范围；需要单独备份外链目标。

## 2. SQLite

停写或短停服务后备份：

```bash
sqlite3 /var/lib/device-model-platform/platform.db \
  ".backup '/var/backups/device-model-platform-$(date +%F).db'"
sqlite3 /var/backups/device-model-platform-$(date +%F).db 'PRAGMA integrity_check;'
```

或使用 `VACUUM INTO`：

```bash
sqlite3 /var/lib/device-model-platform/platform.db \
  "VACUUM INTO '/var/backups/device-model-platform-$(date +%F).db'"
```

恢复：

```bash
systemctl stop device-model-platform
cp /var/backups/device-model-platform-YYYY-MM-DD.db \
   /var/lib/device-model-platform/platform.db
systemctl start device-model-platform
curl -fsS http://127.0.0.1:20020/readyz
```

## 3. PostgreSQL

备份：

```bash
pg_dump --format=custom --file=platform-$(date +%F).dump "$DMP_DB_URL"
```

恢复：

```bash
systemctl stop device-model-platform
pg_restore --clean --if-exists --dbname="$DMP_DB_URL" platform-YYYY-MM-DD.dump
systemctl start device-model-platform
```

## 4. 校验

- `GET /readyz` 返回 `ready`。
行数抽查：

```sql
SELECT 'vendors', COUNT(*) FROM vendors
UNION ALL SELECT 'device_models', COUNT(*) FROM device_models
UNION ALL SELECT 'model_versions', COUNT(*) FROM model_versions
UNION ALL SELECT 'users', COUNT(*) FROM users;
```

同步面：对任一已发布模型执行一次 `dmp-sync`，确认 `applied/skipped` 与 `sync/status` 一致。

## 5. 保留策略

- 每日备份保留 7–14 天；每月保留 1 份至 6–12 个月（按合规要求）。
- 备份文件与数据库同机不同盘；至少一份离线/异机副本。
- 每季度做一次恢复演练，记录耗时与校验结果。
