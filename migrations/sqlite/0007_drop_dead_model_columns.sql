-- 0007: identifiers / aliases / oem 的唯一权威是规范化子表；
-- device_models 上的同名 JSON 列是历史遗留，停止写入后删除。

ALTER TABLE device_models DROP COLUMN identifiers_json;
ALTER TABLE device_models DROP COLUMN aliases_json;
ALTER TABLE device_models DROP COLUMN oem_json;
