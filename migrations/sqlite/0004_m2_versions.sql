CREATE TABLE model_versions (
    model_code TEXT NOT NULL REFERENCES device_models(model_code) ON DELETE CASCADE,
    revision BIGINT NOT NULL,
    label TEXT,
    status TEXT NOT NULL DEFAULT 'draft',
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
CREATE INDEX idx_model_versions_status ON model_versions(model_code, status);

CREATE TABLE tag_index (
    model_code TEXT NOT NULL,
    revision BIGINT NOT NULL,
    tag_name TEXT NOT NULL,
    semantic TEXT,
    data_type TEXT NOT NULL,
    unit TEXT,
    rw TEXT NOT NULL,
    PRIMARY KEY (model_code, revision, tag_name)
);
CREATE INDEX idx_tag_index_semantic ON tag_index(semantic);

CREATE TABLE projections (
    name TEXT NOT NULL,
    version BIGINT NOT NULL,
    output_schema BIGINT NOT NULL,
    rules_json TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft',
    content_hash TEXT,
    edit_version BIGINT NOT NULL DEFAULT 1,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL,
    published_at BIGINT,
    PRIMARY KEY (name, version)
);
CREATE INDEX idx_projections_status ON projections(name, status);
