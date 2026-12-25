use serde::{Deserialize, Deserializer, Serialize};

use crate::domain::{
    BusinessField, BusinessProfile, BusinessProfileStatus, Category, Compat, DeviceModel, Document,
    DocumentOwnerType, DocumentType, Extensions, ModelIdentifier, ModelStatus, Projection,
    ProjectionRules, Role, SemanticTag, User, Vendor, VersionContent,
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateVendorRequest {
    pub vendor_id: String,
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub desc: Option<String>,
    #[serde(default)]
    pub extensions: Extensions,
}

impl CreateVendorRequest {
    pub fn into_vendor(self, now: i64) -> Vendor {
        Vendor {
            vendor_id: self.vendor_id,
            name: self.name,
            aliases: self.aliases,
            desc: self.desc,
            extensions: self.extensions,
            created_at: now,
            updated_at: now,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchVendorRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub aliases: Option<Vec<String>>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub desc: Option<Option<String>>,
    #[serde(default)]
    pub extensions: Option<Extensions>,
}

impl PatchVendorRequest {
    pub fn apply_to(self, vendor: &mut Vendor) {
        if let Some(name) = self.name {
            vendor.name = name;
        }
        if let Some(aliases) = self.aliases {
            vendor.aliases = aliases;
        }
        if let Some(desc) = self.desc {
            vendor.desc = desc;
        }
        if let Some(extensions) = self.extensions {
            vendor.extensions = extensions;
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateCategoryRequest {
    pub category_id: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub desc: Option<String>,
    #[serde(default)]
    pub semantic_tags: Vec<SemanticTag>,
    #[serde(default)]
    pub extensions: Extensions,
}

impl CreateCategoryRequest {
    pub fn into_category(self, now: i64) -> Category {
        Category {
            category_id: self.category_id,
            parent_id: self.parent_id,
            name: self.name,
            desc: self.desc,
            semantic_tags: self.semantic_tags,
            extensions: self.extensions,
            created_at: now,
            updated_at: now,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchCategoryRequest {
    #[serde(default, deserialize_with = "deserialize_some")]
    pub parent_id: Option<Option<String>>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub desc: Option<Option<String>>,
    #[serde(default)]
    pub semantic_tags: Option<Vec<SemanticTag>>,
    #[serde(default)]
    pub extensions: Option<Extensions>,
}

impl PatchCategoryRequest {
    pub fn apply_to(self, category: &mut Category) {
        if let Some(parent_id) = self.parent_id {
            category.parent_id = parent_id;
        }
        if let Some(name) = self.name {
            category.name = name;
        }
        if let Some(desc) = self.desc {
            category.desc = desc;
        }
        if let Some(semantic_tags) = self.semantic_tags {
            category.semantic_tags = semantic_tags;
        }
        if let Some(extensions) = self.extensions {
            category.extensions = extensions;
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateModelRequest {
    pub model_code: String,
    pub vendor_id: String,
    pub category_id: String,
    pub model_no: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub desc: Option<String>,
    #[serde(default)]
    pub identifiers: Vec<ModelIdentifier>,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub oem_equivalents: Vec<String>,
    #[serde(default)]
    pub doc_refs: Vec<String>,
    #[serde(default)]
    pub status: ModelStatus,
    #[serde(default)]
    pub extensions: Extensions,
}

impl CreateModelRequest {
    pub fn into_model(self, now: i64) -> DeviceModel {
        DeviceModel {
            model_code: self.model_code,
            vendor_id: self.vendor_id,
            category_id: self.category_id,
            model_no: self.model_no,
            name: self.name,
            desc: self.desc,
            identifiers: self.identifiers,
            aliases: self.aliases,
            oem_equivalents: self.oem_equivalents,
            doc_refs: self.doc_refs,
            status: self.status,
            extensions: self.extensions,
            created_at: now,
            updated_at: now,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchModelRequest {
    #[serde(default)]
    pub vendor_id: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub model_no: Option<String>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub name: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub desc: Option<Option<String>>,
    #[serde(default)]
    pub identifiers: Option<Vec<ModelIdentifier>>,
    #[serde(default)]
    pub aliases: Option<Vec<String>>,
    #[serde(default)]
    pub oem_equivalents: Option<Vec<String>>,
    #[serde(default)]
    pub doc_refs: Option<Vec<String>>,
    #[serde(default)]
    pub status: Option<ModelStatus>,
    #[serde(default)]
    pub extensions: Option<Extensions>,
}

impl PatchModelRequest {
    pub fn apply_to(self, model: &mut DeviceModel) {
        if let Some(vendor_id) = self.vendor_id {
            model.vendor_id = vendor_id;
        }
        if let Some(category_id) = self.category_id {
            model.category_id = category_id;
        }
        if let Some(model_no) = self.model_no {
            model.model_no = model_no;
        }
        if let Some(name) = self.name {
            model.name = name;
        }
        if let Some(desc) = self.desc {
            model.desc = desc;
        }
        if let Some(identifiers) = self.identifiers {
            model.identifiers = identifiers;
        }
        if let Some(aliases) = self.aliases {
            model.aliases = aliases;
        }
        if let Some(oem_equivalents) = self.oem_equivalents {
            model.oem_equivalents = oem_equivalents;
        }
        if let Some(doc_refs) = self.doc_refs {
            model.doc_refs = doc_refs;
        }
        if let Some(status) = self.status {
            model.status = status;
        }
        if let Some(extensions) = self.extensions {
            model.extensions = extensions;
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct VendorListQuery {
    pub q: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct ModelListQuery {
    pub q: Option<String>,
    pub vendor_id: Option<String>,
    pub category_id: Option<String>,
    pub status: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub q: String,
    pub vendor_id: Option<String>,
    pub category_id: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ListResponse<T> {
    pub items: Vec<T>,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Serialize)]
pub struct CategoryNode {
    #[serde(flatten)]
    pub category: Category,
    pub children: Vec<CategoryNode>,
}

#[derive(Debug, Serialize)]
pub struct CategoryTreeResponse {
    pub items: Vec<CategoryNode>,
}

impl<T> ListResponse<T> {
    pub fn new(items: Vec<T>, limit: i64, offset: i64) -> Self {
        Self {
            items,
            limit,
            offset,
        }
    }
}

fn deserialize_some<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateVersionRequest {
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub hardware_rev: Option<String>,
    #[serde(default)]
    pub firmware_range: Option<String>,
    #[serde(default)]
    pub compat: Option<Compat>,
    #[serde(default)]
    pub from_revision: Option<u64>,
    #[serde(default)]
    #[serde(alias = "content_json")]
    pub content: Option<VersionContent>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchVersionRequest {
    #[serde(default, deserialize_with = "deserialize_some")]
    pub label: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub hardware_rev: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub firmware_range: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub compat: Option<Option<Compat>>,
    #[serde(default)]
    #[serde(alias = "content_json")]
    pub content: Option<VersionContent>,
}

impl PatchVersionRequest {
    pub fn apply_to(self, version: &mut crate::domain::ModelVersion) {
        if let Some(label) = self.label {
            version.label = label;
        }
        if let Some(hardware_rev) = self.hardware_rev {
            version.hardware_rev = hardware_rev;
        }
        if let Some(firmware_range) = self.firmware_range {
            version.firmware_range = firmware_range;
        }
        if let Some(compat) = self.compat {
            version.compat = compat;
        }
        if let Some(content) = self.content {
            version.content = content;
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct VersionListQuery {
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateProjectionRequest {
    pub name: String,
    pub version: u64,
    pub output_schema: u32,
    #[serde(default)]
    pub rules: ProjectionRules,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchProjectionRequest {
    #[serde(default)]
    pub output_schema: Option<u32>,
    #[serde(default)]
    pub rules: Option<ProjectionRules>,
}

impl PatchProjectionRequest {
    pub fn apply_to(self, projection: &mut Projection) {
        if let Some(output_schema) = self.output_schema {
            projection.output_schema = output_schema;
        }
        if let Some(rules) = self.rules {
            projection.rules = rules;
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct BundleQuery {
    pub projection: String,
    #[serde(default)]
    pub models: Option<String>,
    #[serde(default)]
    pub vendor: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub include_retired: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct CatalogQuery {
    /// 投影 `name@version`（必须已发布）。
    pub projection: String,
    #[serde(default)]
    pub vendor: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    /// 型号模糊查询（model_code / model_no / name / desc）。
    #[serde(default)]
    pub q: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateBusinessProfileRequest {
    pub profile_id: String,
    pub name: String,
    #[serde(default)]
    pub select: Vec<String>,
    #[serde(default)]
    pub extend: Vec<BusinessField>,
    #[serde(default)]
    pub desc: Option<String>,
}

impl CreateBusinessProfileRequest {
    pub fn into_profile(self, model_code: &str, now: i64) -> BusinessProfile {
        BusinessProfile {
            model_code: model_code.to_string(),
            profile_id: self.profile_id,
            name: self.name,
            select: self.select,
            extend: self.extend,
            status: BusinessProfileStatus::Draft,
            desc: self.desc,
            edit_version: 1,
            created_at: now,
            updated_at: now,
            published_at: None,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchBusinessProfileRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub select: Option<Vec<String>>,
    #[serde(default)]
    pub extend: Option<Vec<BusinessField>>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub desc: Option<Option<String>>,
}

impl PatchBusinessProfileRequest {
    pub fn apply_to(self, profile: &mut BusinessProfile) {
        if let Some(name) = self.name {
            profile.name = name;
        }
        if let Some(select) = self.select {
            profile.select = select;
        }
        if let Some(extend) = self.extend {
            profile.extend = extend;
        }
        if let Some(desc) = self.desc {
            profile.desc = desc;
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct BusinessProfileListQuery {
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateDocumentRequest {
    #[serde(default)]
    pub doc_id: Option<String>,
    pub owner_type: DocumentOwnerType,
    pub owner_id: String,
    pub doc_type: DocumentType,
    pub title: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub lang: Option<String>,
    pub uri: String,
    #[serde(default)]
    pub checksum: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

impl CreateDocumentRequest {
    pub fn into_document(self, doc_id: String, now: i64) -> Document {
        Document {
            doc_id,
            owner_type: self.owner_type,
            owner_id: self.owner_id,
            doc_type: self.doc_type,
            title: self.title,
            version: self.version,
            lang: self.lang,
            uri: self.uri,
            checksum: self.checksum,
            notes: self.notes,
            edit_version: 1,
            created_at: now,
            updated_at: now,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchDocumentRequest {
    #[serde(default)]
    pub owner_type: Option<DocumentOwnerType>,
    #[serde(default)]
    pub owner_id: Option<String>,
    #[serde(default)]
    pub doc_type: Option<DocumentType>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub version: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub lang: Option<Option<String>>,
    #[serde(default)]
    pub uri: Option<String>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub checksum: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub notes: Option<Option<String>>,
}

impl PatchDocumentRequest {
    pub fn apply_to(self, document: &mut Document) {
        if let Some(owner_type) = self.owner_type {
            document.owner_type = owner_type;
        }
        if let Some(owner_id) = self.owner_id {
            document.owner_id = owner_id;
        }
        if let Some(doc_type) = self.doc_type {
            document.doc_type = doc_type;
        }
        if let Some(title) = self.title {
            document.title = title;
        }
        if let Some(version) = self.version {
            document.version = version;
        }
        if let Some(lang) = self.lang {
            document.lang = lang;
        }
        if let Some(uri) = self.uri {
            document.uri = uri;
        }
        if let Some(checksum) = self.checksum {
            document.checksum = checksum;
        }
        if let Some(notes) = self.notes {
            document.notes = notes;
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct DocumentListQuery {
    pub owner_type: Option<DocumentOwnerType>,
    pub owner_id: Option<String>,
    pub doc_type: Option<DocumentType>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct AuditListQuery {
    pub entity_type: Option<String>,
    pub entity_id: Option<String>,
    pub action: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateUserRequest {
    pub user_id: String,
    pub display_name: String,
    pub role: Role,
}

#[derive(Debug, Serialize)]
pub struct UserResponse {
    pub user_id: String,
    pub display_name: String,
    pub role: Role,
    pub disabled: bool,
    pub edit_version: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<&User> for UserResponse {
    fn from(user: &User) -> Self {
        Self {
            user_id: user.user_id.clone(),
            display_name: user.display_name.clone(),
            role: user.role,
            disabled: user.disabled,
            edit_version: user.edit_version,
            created_at: user.created_at,
            updated_at: user.updated_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct CreateUserResponse {
    #[serde(flatten)]
    pub user: UserResponse,
    /// 明文 Token 只在本次响应返回一次，服务端仅保存 sha256。
    pub token: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchUserRequest {
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub role: Option<Role>,
    #[serde(default)]
    pub disabled: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct RotateTokenResponse {
    pub user_id: String,
    /// 明文 Token 只在本次响应返回一次。
    pub token: String,
}
