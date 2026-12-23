CREATE TABLE vendors (
    vendor_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    aliases_json TEXT NOT NULL DEFAULT '[]',
    description TEXT,
    extensions_json TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE categories (
    category_id TEXT PRIMARY KEY,
    parent_id TEXT REFERENCES categories(category_id),
    name TEXT NOT NULL,
    description TEXT,
    semantic_tags_json TEXT NOT NULL DEFAULT '[]',
    extensions_json TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX idx_categories_parent ON categories(parent_id);

CREATE TABLE device_models (
    model_code TEXT PRIMARY KEY,
    vendor_id TEXT NOT NULL REFERENCES vendors(vendor_id),
    category_id TEXT NOT NULL REFERENCES categories(category_id),
    model_no TEXT NOT NULL,
    name TEXT,
    description TEXT,
    identifiers_json TEXT NOT NULL DEFAULT '[]',
    aliases_json TEXT NOT NULL DEFAULT '[]',
    oem_json TEXT NOT NULL DEFAULT '[]',
    doc_refs_json TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL DEFAULT 'active',
    extensions_json TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE (vendor_id, model_no)
);
CREATE INDEX idx_device_models_vendor ON device_models(vendor_id);
CREATE INDEX idx_device_models_category ON device_models(category_id);
CREATE INDEX idx_device_models_status ON device_models(status);

CREATE TABLE model_identifiers (
    scheme TEXT NOT NULL,
    issuer TEXT NOT NULL,
    ident_value TEXT NOT NULL,
    value_norm TEXT NOT NULL,
    model_code TEXT NOT NULL REFERENCES device_models(model_code) ON DELETE CASCADE,
    note TEXT,
    PRIMARY KEY (scheme, issuer, value_norm)
);
CREATE INDEX idx_model_identifiers_model ON model_identifiers(model_code);
CREATE INDEX idx_model_identifiers_value ON model_identifiers(value_norm);

CREATE TABLE model_aliases (
    alias_norm TEXT PRIMARY KEY,
    alias TEXT NOT NULL,
    model_code TEXT NOT NULL REFERENCES device_models(model_code) ON DELETE CASCADE
);
CREATE INDEX idx_model_aliases_model ON model_aliases(model_code);

CREATE TABLE model_oem_equiv (
    model_code TEXT NOT NULL REFERENCES device_models(model_code) ON DELETE CASCADE,
    equivalent_code TEXT NOT NULL,
    PRIMARY KEY (model_code, equivalent_code)
);
CREATE INDEX idx_model_oem_equiv_equiv ON model_oem_equiv(equivalent_code);

CREATE TABLE audit_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ts INTEGER NOT NULL,
    actor TEXT NOT NULL,
    action TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    detail_json TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX idx_audit_ts ON audit_log(ts);
CREATE INDEX idx_audit_entity ON audit_log(entity_type, entity_id);
