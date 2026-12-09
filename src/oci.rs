//! OCI Distribution Spec model (distribution-spec + registry HTTP API v2).
//!
//! Covers: content descriptors, image manifests + indexes, tag lists,
//! blob upload sessions (POST→PATCH→PUT / monolithic), cross-repo
//! blob mount, catalog, referrers, and the spec's error code table.
//! Route builders produce the registry API paths; types model the JSON.

/// Media types from distribution-spec.
pub mod mt {
    pub const MANIFEST_V2: &str = "application/vnd.docker.distribution.manifest.v2+json";
    pub const MANIFEST_LIST_V2: &str = "application/vnd.docker.distribution.manifest.list.v2+json";
    pub const OCI_MANIFEST: &str = "application/vnd.oci.image.manifest.v1+json";
    pub const OCI_INDEX: &str = "application/vnd.oci.image.index.v1+json";
    pub const OCI_ARTIFACT_MANIFEST: &str = "application/vnd.oci.artifact.manifest.v1+json";
    pub const OCI_LAYOUT: &str = "application/vnd.oci.layout";
    pub const OCI_IMAGE_CONFIG: &str = "application/vnd.oci.image.config.v1+json";
    pub const OCI_EMPTY_JSON: &str = "application/vnd.oci.empty.v1+json";
    pub const DOCKER_IMAGE_CONFIG: &str = "application/vnd.docker.container.image.v1+json";
    pub const OCI_LAYER_TAR: &str = "application/vnd.oci.image.layer.v1.tar";
    pub const OCI_LAYER_TAR_GZIP: &str = "application/vnd.oci.image.layer.v1.tar+gzip";
    pub const OCI_LAYER_TAR_ZSTD: &str = "application/vnd.oci.image.layer.v1.tar+zstd";
    pub const DOCKER_LAYER_TAR: &str = "application/vnd.docker.image.rootfs.diff.tar";
    pub const DOCKER_LAYER_TAR_GZIP: &str = "application/vnd.docker.image.rootfs.diff.tar.gzip";
    pub const DOCKER_FOREIGN_LAYER: &str =
        "application/vnd.docker.image.rootfs.foreign.diff.tar.gzip";
    pub const DOCKER_PLUGIN_CONFIG: &str = "application/vnd.docker.plugin.v1+json";
    pub const DOCKER_DESCRIPTOR: &str =
        "application/vnd.docker.distribution.manifest.descriptor.v2+json";
}

/// Whether a media type is an index/manifest-list (multi-arch).
pub fn is_index(mt: &str) -> bool {
    matches!(mt, mt::MANIFEST_LIST_V2 | mt::OCI_INDEX)
}

/// Whether a media type is any manifest kind.
pub fn is_manifest(mt: &str) -> bool {
    matches!(
        mt,
        mt::MANIFEST_V2
            | mt::MANIFEST_LIST_V2
            | mt::OCI_MANIFEST
            | mt::OCI_INDEX
            | mt::OCI_ARTIFACT_MANIFEST
    )
}

/// Whether a media type is a compressed layer.
pub fn is_layer(mt: &str) -> bool {
    mt.contains(".layer.") || mt.contains("rootfs")
}

/// Content descriptor (distribution-spec descriptor).
#[derive(Debug, Clone, PartialEq)]
pub struct Descriptor {
    pub media_type: String,
    /// sha256:<64-hex>
    pub digest: String,
    pub size: u64,
    pub urls: Vec<String>,
    pub annotations: Vec<(String, String)>,
    pub data: Option<String>,          // base64, rare
    pub artifact_type: Option<String>, // OCI 1.1
    pub platform: Option<Platform>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Platform {
    pub architecture: String,
    pub os: String,
    pub os_version: Option<String>,
    pub os_features: Vec<String>,
    pub variant: Option<String>,
    pub features: Vec<String>,
}

impl Platform {
    /// The spec's "unknown/unknown" platform.
    pub fn unknown() -> Self {
        Self {
            architecture: "unknown".into(),
            os: "unknown".into(),
            os_version: None,
            os_features: vec![],
            variant: None,
            features: vec![],
        }
    }
}

/// OCI image manifest.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageManifest {
    pub schema_version: u32,
    pub media_type: String,
    pub config: Descriptor,
    pub layers: Vec<Descriptor>,
    pub subject: Option<Descriptor>, // OCI 1.1 referrers
    pub annotations: Vec<(String, String)>,
}

impl ImageManifest {
    /// Collect every descriptor this manifest references (config + layers + subject).
    pub fn references(&self) -> Vec<&Descriptor> {
        let mut out = vec![&self.config];
        out.extend(self.layers.iter());
        if let Some(s) = &self.subject {
            out.push(s);
        }
        out
    }
    /// All digests the manifest depends on.
    pub fn dependent_digests(&self) -> Vec<&str> {
        self.references()
            .iter()
            .map(|d| d.digest.as_str())
            .collect()
    }
}

/// OCI image index / manifest list.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageIndex {
    pub schema_version: u32,
    pub media_type: String,
    pub manifests: Vec<Descriptor>,
    pub annotations: Vec<(String, String)>,
}

impl ImageIndex {
    /// Find manifest descriptor for a platform.
    pub fn for_platform(&self, arch: &str, os: &str) -> Option<&Descriptor> {
        self.manifests.iter().find(|d| {
            d.platform
                .as_ref()
                .map(|p| p.architecture == arch && p.os == os)
                .unwrap_or(false)
        })
    }
}

/// Tag list response (both docker and OCI share shape).
#[derive(Debug, Clone, PartialEq)]
pub struct TagList {
    pub name: String,
    pub tags: Vec<String>,
}

/// Catalog response.
#[derive(Debug, Clone, PartialEq)]
pub struct Catalog {
    pub repos: Vec<String>,
}

/// Referrers response (OCI 1.1): descriptors of manifests that
/// reference a subject digest.
#[derive(Debug, Clone, PartialEq)]
pub struct Referrers {
    pub descriptors: Vec<Descriptor>,
}

// ---------- registry API v2 routes ----------

/// API version check path.
pub const API_VERSION_PATH: &str = "/v2/";

/// `<name>/manifests/<reference>` where reference is tag or digest.
pub fn manifest_path(name: &str, reference: &str) -> String {
    format!("/v2/{name}/manifests/{reference}")
}

/// `<name>/blobs/<digest>`.
pub fn blob_path(name: &str, digest: &str) -> String {
    format!("/v2/{name}/blobs/{digest}")
}

/// `<name>/tags/list`.
pub fn tags_path(name: &str) -> String {
    format!("/v2/{name}/tags/list")
}

/// Start a blob upload: `POST /v2/<name>/blobs/uploads/`.
/// Optional `from` (cross-repo mount source) and `mount`/`digest` params.
pub fn start_upload_path(name: &str) -> String {
    format!("/v2/{name}/blobs/uploads/")
}

/// Given a Location header returned by POST, resolve the upload
/// session path (may be absolute URL or relative).
pub fn resolve_location(location: &str, _registry_base: &str) -> String {
    if let Some(rest) = location
        .strip_prefix("http://")
        .or_else(|| location.strip_prefix("https://"))
    {
        // strip scheme://host
        let path = rest
            .split_once('/')
            .map(|(_, p)| format!("/{p}"))
            .unwrap_or_else(|| "/".to_string());
        // keep query
        path
    } else if location.starts_with('/') {
        location.to_string()
    } else {
        format!("/{location}")
    }
    .replace("//_uploads", "/_uploads")
    .replace("//", "/")
}

/// Catalog path: `/v2/_catalog` (optionally ?n=&last=).
pub fn catalog_path(last: Option<&str>, n: Option<u32>) -> String {
    let mut q = Vec::new();
    if let Some(l) = last {
        q.push(format!("last={l}"));
    }
    if let Some(n) = n {
        q.push(format!("n={n}"));
    }
    if q.is_empty() {
        "/v2/_catalog".to_string()
    } else {
        format!("/v2/_catalog?{}", q.join("&"))
    }
}

/// Referrers path: `/v2/<name>/referrers/<digest>`.
pub fn referrers_path(name: &str, digest: &str) -> String {
    format!("/v2/{name}/referrers/{digest}")
}

// ---------- error codes ----------

/// Registry error codes (distribution-spec errcode).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    BlobUnknown,
    BlobUploadInvalid,
    BlobUploadUnknown,
    DigestInvalid,
    ManifestBlobUnknown,
    ManifestInvalid,
    ManifestUnknown,
    ManifestUnverified,
    NameInvalid,
    NameUnknown,
    SizeInvalid,
    Unauthorized,
    Denied,
    Unsupported,
    TooManyRequests,
}

impl ErrorCode {
    pub fn code(&self) -> &'static str {
        match self {
            Self::BlobUnknown => "BLOB_UNKNOWN",
            Self::BlobUploadInvalid => "BLOB_UPLOAD_INVALID",
            Self::BlobUploadUnknown => "BLOB_UPLOAD_UNKNOWN",
            Self::DigestInvalid => "DIGEST_INVALID",
            Self::ManifestBlobUnknown => "MANIFEST_BLOB_UNKNOWN",
            Self::ManifestInvalid => "MANIFEST_INVALID",
            Self::ManifestUnknown => "MANIFEST_UNKNOWN",
            Self::ManifestUnverified => "MANIFEST_UNVERIFIED",
            Self::NameInvalid => "NAME_INVALID",
            Self::NameUnknown => "NAME_UNKNOWN",
            Self::SizeInvalid => "SIZE_INVALID",
            Self::Unauthorized => "UNAUTHORIZED",
            Self::Denied => "DENIED",
            Self::Unsupported => "UNSUPPORTED",
            Self::TooManyRequests => "TOOMANYREQUESTS",
        }
    }
    /// HTTP status mapping per distribution-spec.
    pub fn http_status(&self) -> u16 {
        match self {
            Self::Unauthorized => 401,
            Self::Denied => 403,
            Self::NameUnknown
            | Self::ManifestUnknown
            | Self::BlobUnknown
            | Self::BlobUploadUnknown => 404,
            Self::TooManyRequests => 429,
            Self::Unsupported => 405,
            _ => 400,
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "BLOB_UNKNOWN" => Self::BlobUnknown,
            "BLOB_UPLOAD_INVALID" => Self::BlobUploadInvalid,
            "BLOB_UPLOAD_UNKNOWN" => Self::BlobUploadUnknown,
            "DIGEST_INVALID" => Self::DigestInvalid,
            "MANIFEST_BLOB_UNKNOWN" => Self::ManifestBlobUnknown,
            "MANIFEST_INVALID" => Self::ManifestInvalid,
            "MANIFEST_UNKNOWN" => Self::ManifestUnknown,
            "MANIFEST_UNVERIFIED" => Self::ManifestUnverified,
            "NAME_INVALID" => Self::NameInvalid,
            "NAME_UNKNOWN" => Self::NameUnknown,
            "SIZE_INVALID" => Self::SizeInvalid,
            "UNAUTHORIZED" => Self::Unauthorized,
            "DENIED" => Self::Denied,
            "UNSUPPORTED" => Self::Unsupported,
            "TOOMANYREQUESTS" => Self::TooManyRequests,
            _ => return None,
        })
    }
}

/// The spec's error response envelope.
#[derive(Debug, Clone, PartialEq)]
pub struct ErrorResponse {
    pub errors: Vec<ErrorEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ErrorEntry {
    pub code: ErrorCode,
    pub message: String,
    pub detail: Option<String>,
}

impl ErrorResponse {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            errors: vec![ErrorEntry {
                code,
                message: message.into(),
                detail: None,
            }],
        }
    }
}

/// Digest validation: `algo:hex` with algo in {sha256, sha512}.
pub fn valid_digest(d: &str) -> bool {
    let Some((algo, hex)) = d.split_once(':') else {
        return false;
    };
    let hexlen = match algo {
        "sha256" => 64,
        "sha512" => 128,
        "sha384" => 96,
        _ => return false,
    };
    hex.len() == hexlen && hex.chars().all(|c| c.is_ascii_hexdigit())
}

/// Repository name validation (distribution-spec grammar):
/// lowercase components, separators [._]|__|[-]*, no leading/trailing
/// separator, ≤255 chars total path.
pub fn valid_repo_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 255 {
        return false;
    }
    for comp in name.split('/') {
        if comp.is_empty() {
            return false;
        }
        if !comp
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
        {
            return false;
        }
        if comp.starts_with('.')
            || comp.starts_with('-')
            || comp.ends_with('.')
            || comp.ends_with('-')
        {
            return false;
        }
        if comp.contains("..") {
            return false;
        }
    }
    true
}

/// Tag validation: [\w][\w.-]{0,127}.
pub fn valid_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 128
        && tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        && !tag.starts_with('.')
        && !tag.starts_with('-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_type_classification() {
        assert!(is_index(mt::OCI_INDEX));
        assert!(is_index(mt::MANIFEST_LIST_V2));
        assert!(is_manifest(mt::OCI_MANIFEST));
        assert!(!is_manifest(mt::OCI_LAYER_TAR_GZIP));
        assert!(is_layer(mt::OCI_LAYER_TAR_GZIP));
        assert!(is_layer(mt::DOCKER_FOREIGN_LAYER));
    }

    #[test]
    fn manifest_references() {
        let m = ImageManifest {
            schema_version: 2,
            media_type: mt::OCI_MANIFEST.into(),
            config: Descriptor {
                media_type: mt::OCI_IMAGE_CONFIG.into(),
                digest: format!("sha256:{}", "a".repeat(64)),
                size: 100,
                urls: vec![],
                annotations: vec![],
                data: None,
                artifact_type: None,
                platform: None,
            },
            layers: vec![Descriptor {
                media_type: mt::OCI_LAYER_TAR_GZIP.into(),
                digest: format!("sha256:{}", "b".repeat(64)),
                size: 200,
                urls: vec![],
                annotations: vec![],
                data: None,
                artifact_type: None,
                platform: None,
            }],
            subject: None,
            annotations: vec![],
        };
        assert_eq!(m.dependent_digests().len(), 2);
    }

    #[test]
    fn index_platform_lookup() {
        let idx = ImageIndex {
            schema_version: 2,
            media_type: mt::OCI_INDEX.into(),
            manifests: vec![Descriptor {
                media_type: mt::OCI_MANIFEST.into(),
                digest: format!("sha256:{}", "c".repeat(64)),
                size: 500,
                urls: vec![],
                annotations: vec![],
                data: None,
                artifact_type: None,
                platform: Some(Platform {
                    architecture: "amd64".into(),
                    os: "linux".into(),
                    os_version: None,
                    os_features: vec![],
                    variant: None,
                    features: vec![],
                }),
            }],
            annotations: vec![],
        };
        assert!(idx.for_platform("amd64", "linux").is_some());
        assert!(idx.for_platform("arm64", "linux").is_none());
    }

    #[test]
    fn api_routes() {
        assert_eq!(
            manifest_path("library/ubuntu", "latest"),
            "/v2/library/ubuntu/manifests/latest"
        );
        let dg = format!("sha256:{}", "d".repeat(64));
        assert_eq!(
            manifest_path("library/ubuntu", &dg),
            format!("/v2/library/ubuntu/manifests/{dg}")
        );
        assert_eq!(blob_path("x", "sha256:abc"), "/v2/x/blobs/sha256:abc");
        assert_eq!(tags_path("x"), "/v2/x/tags/list");
        assert_eq!(catalog_path(None, None), "/v2/_catalog");
        assert_eq!(
            catalog_path(Some("foo"), Some(100)),
            "/v2/_catalog?last=foo&n=100"
        );
        assert_eq!(
            referrers_path("x", "sha256:abc"),
            "/v2/x/referrers/sha256:abc"
        );
        assert_eq!(start_upload_path("x"), "/v2/x/blobs/uploads/");
    }

    #[test]
    fn error_codes() {
        assert_eq!(ErrorCode::ManifestUnknown.code(), "MANIFEST_UNKNOWN");
        assert_eq!(ErrorCode::ManifestUnknown.http_status(), 404);
        assert_eq!(ErrorCode::Unauthorized.http_status(), 401);
        assert_eq!(ErrorCode::TooManyRequests.http_status(), 429);
        assert_eq!(
            ErrorCode::parse("BLOB_UNKNOWN"),
            Some(ErrorCode::BlobUnknown)
        );
        assert_eq!(ErrorCode::parse("NOPE"), None);
    }

    #[test]
    fn name_and_digest_validation() {
        assert!(valid_repo_name("library/ubuntu"));
        assert!(valid_repo_name("a/b/c.d_e-f"));
        assert!(!valid_repo_name("Upper/Case"));
        assert!(!valid_repo_name("a//b"));
        assert!(!valid_repo_name("a/../b"));
        assert!(valid_digest(&format!("sha256:{}", "e".repeat(64))));
        assert!(!valid_digest("sha256:xyz"));
        assert!(!valid_digest("md5:abc"));
        assert!(valid_tag("v1.2.3-rc1"));
        assert!(!valid_tag("bad tag"));
        assert!(!valid_tag("-lead"));
    }
}
