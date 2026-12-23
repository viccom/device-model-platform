-- 0006: tag_index FK + enum CHECK constraints.
-- SQLite cannot ALTER TABLE ADD CONSTRAINT, so rebuild affected tables in place.

CREATE TABLE model_versions_new (
    model_code TEXT NOT NULL REFERENCES device_models(model_code) ON DELETE CASCADE,
    revision BIGINT NOT NULL,
    label TEXT,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'published', 'retired')),
    hardware_rev TEXT,
    firmware_range TEXT,
    compat_json TEXT,
    content_json TEXT NOT NULL,
    content_hash TEXT,
    edit_version BIGINT NOT NULL DEFAULT 1,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL,
    published_at BIGINT,
    retired_at BIGINT,
    PRIMARY KEY (model_code, revision)
);
INSERT INTO model_versions_new (model_code, revision, label, status, hardware_rev, firmware_range, compat_json, content_json, content_hash, edit_version, created_at, updated_at, published_at, retired_at)
SELECT model_code, revision, label, status, hardware_rev, firmware_range, compat_json, content_json, content_hash, edit_version, created_at, updated_at, published_at, retired_at FROM model_versions;
DROP TABLE model_versions;
ALTER TABLE model_versions_new RENAME TO model_versions;
CREATE INDEX idx_model_versions_status ON model_versions(model_code, status);

CREATE TABLE tag_index_new (
    model_code TEXT NOT NULL,
    revision BIGINT NOT NULL,
    tag_name TEXT NOT NULL,
    semantic TEXT,
    data_type TEXT NOT NULL,
    unit TEXT,
    rw TEXT NOT NULL,
    PRIMARY KEY (model_code, revision, tag_name),
    FOREIGN KEY (model_code, revision) REFERENCES model_versions(model_code, revision) ON DELETE CASCADE
);
INSERT INTO tag_index_new (model_code, revision, tag_name, semantic, data_type, unit, rw)
SELECT model_code, revision, tag_name, semantic, data_type, unit, rw FROM tag_index
WHERE EXISTS (
    SELECT 1 FROM model_versions v
    WHERE v.model_code = tag_index.model_code AND v.revision = tag_index.revision
);
DROP TABLE tag_index;
ALTER TABLE tag_index_new RENAME TO tag_index;
CREATE INDEX idx_tag_index_semantic ON tag_index(semantic);

CREATE TABLE projections_new (
    name TEXT NOT NULL,
    version BIGINT NOT NULL,
    output_schema BIGINT NOT NULL,
    rules_json TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'published')),
    content_hash TEXT,
    edit_version BIGINT NOT NULL DEFAULT 1,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL,
    published_at BIGINT,
    PRIMARY KEY (name, version)
);
INSERT INTO projections_new (name, version, output_schema, rules_json, status, content_hash, edit_version, created_at, updated_at, published_at)
SELECT name, version, output_schema, rules_json, status, content_hash, edit_version, created_at, updated_at, published_at FROM projections;
DROP TABLE projections;
ALTER TABLE projections_new RENAME TO projections;
CREATE INDEX idx_projections_status ON projections(name, status);

CREATE TABLE business_profiles_new (
    model_code TEXT NOT NULL REFERENCES device_models(model_code) ON DELETE CASCADE,
    profile_id TEXT NOT NULL,
    name TEXT NOT NULL,
    select_json TEXT NOT NULL DEFAULT '[]',
    extend_json TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'published')),
    description TEXT,
    edit_version BIGINT NOT NULL DEFAULT 1,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL,
    published_at BIGINT,
    PRIMARY KEY (model_code, profile_id)
);
INSERT INTO business_profiles_new (model_code, profile_id, name, select_json, extend_json, status, description, edit_version, created_at, updated_at, published_at)
SELECT model_code, profile_id, name, select_json, extend_json, status, description, edit_version, created_at, updated_at, published_at FROM business_profiles;
DROP TABLE business_profiles;
ALTER TABLE business_profiles_new RENAME TO business_profiles;
CREATE INDEX idx_business_profiles_status ON business_profiles(model_code, status);

CREATE TABLE documents_new (
    doc_id TEXT PRIMARY KEY,
    owner_type TEXT NOT NULL CHECK (owner_type IN ('vendor', 'model', 'version')),
    owner_id TEXT NOT NULL,
    doc_type TEXT NOT NULL CHECK (doc_type IN ('datasheet', 'manual', 'wiring', 'protocol', 'certificate', 'other')),
    title TEXT NOT NULL,
    version TEXT,
    lang TEXT,
    uri TEXT NOT NULL,
    checksum TEXT,
    notes TEXT,
    edit_version BIGINT NOT NULL DEFAULT 1,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);
INSERT INTO documents_new (doc_id, owner_type, owner_id, doc_type, title, version, lang, uri, checksum, notes, edit_version, created_at, updated_at)
SELECT doc_id, owner_type, owner_id, doc_type, title, version, lang, uri, checksum, notes, edit_version, created_at, updated_at FROM documents;
DROP TABLE documents;
ALTER TABLE documents_new RENAME TO documents;
CREATE INDEX idx_documents_owner ON documents(owner_type, owner_id);
CREATE INDEX idx_documents_type ON documents(doc_type);
