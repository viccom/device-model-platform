-- 0006: tag_index FK + enum CHECK constraints.

DELETE FROM tag_index
WHERE NOT EXISTS (
    SELECT 1 FROM model_versions v
    WHERE v.model_code = tag_index.model_code AND v.revision = tag_index.revision
);

ALTER TABLE model_versions
    ADD CONSTRAINT chk_model_versions_status
    CHECK (status IN ('draft', 'published', 'retired'));

ALTER TABLE tag_index
    ADD CONSTRAINT fk_tag_index_model_version
    FOREIGN KEY (model_code, revision)
    REFERENCES model_versions(model_code, revision)
    ON DELETE CASCADE;

ALTER TABLE projections
    ADD CONSTRAINT chk_projections_status
    CHECK (status IN ('draft', 'published'));

ALTER TABLE business_profiles
    ADD CONSTRAINT chk_business_profiles_status
    CHECK (status IN ('draft', 'published'));

ALTER TABLE documents
    ADD CONSTRAINT chk_documents_owner_type
    CHECK (owner_type IN ('vendor', 'model', 'version'));

ALTER TABLE documents
    ADD CONSTRAINT chk_documents_doc_type
    CHECK (doc_type IN ('datasheet', 'manual', 'wiring', 'protocol', 'certificate', 'other'));
