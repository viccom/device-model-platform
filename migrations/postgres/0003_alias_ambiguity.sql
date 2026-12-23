CREATE TABLE model_aliases_new (
    alias_norm TEXT NOT NULL,
    alias TEXT NOT NULL,
    model_code TEXT NOT NULL REFERENCES device_models(model_code) ON DELETE CASCADE,
    PRIMARY KEY (alias_norm, model_code)
);

INSERT INTO model_aliases_new (alias_norm, alias, model_code)
SELECT alias_norm, alias, model_code FROM model_aliases;

DROP TABLE model_aliases;
ALTER TABLE model_aliases_new RENAME TO model_aliases;
CREATE INDEX idx_model_aliases_model ON model_aliases(model_code);
