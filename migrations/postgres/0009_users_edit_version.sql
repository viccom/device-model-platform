-- 0009: users 增加乐观锁版本；PATCH 必须携带匹配的 If-Match。
ALTER TABLE users ADD COLUMN edit_version BIGINT NOT NULL DEFAULT 1;
