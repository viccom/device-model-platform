CREATE TABLE business_profiles (
    model_code TEXT NOT NULL REFERENCES device_models(model_code) ON DELETE CASCADE,
    profile_id TEXT NOT NULL,
    name TEXT NOT NULL,
    select_json TEXT NOT NULL DEFAULT '[]',
    extend_json TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL DEFAULT 'draft',
    description TEXT,
    edit_version BIGINT NOT NULL DEFAULT 1,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL,
    published_at BIGINT,
    PRIMARY KEY (model_code, profile_id)
);
CREATE INDEX idx_business_profiles_status ON business_profiles(model_code, status);

CREATE TABLE documents (
    doc_id TEXT PRIMARY KEY,
    owner_type TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    doc_type TEXT NOT NULL,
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
CREATE INDEX idx_documents_owner ON documents(owner_type, owner_id);
CREATE INDEX idx_documents_type ON documents(doc_type);
