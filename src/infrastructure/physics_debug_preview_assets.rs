//! Immutable, caller-staged trusted assets for an isolated debug preview.
//! No filesystem lookup, path normalization, redirects, or credential route.
use std::{collections::BTreeMap, net::{Ipv4Addr, SocketAddr}};
use super::physics_debug_http::BrowserDebugRequest;

pub const MAX_PREVIEW_ASSET_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_PREVIEW_TOTAL_BYTES: usize = 128 * 1024 * 1024;
pub const MAX_PREVIEW_ASSETS: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewAssetKind { Html, JavaScript, Json, Wasm, Css, Png, Jpeg, Binary }

impl PreviewAssetKind {
    pub(super) fn mime(self) -> &'static str {
        match self {
            Self::Html => "text/html; charset=utf-8",
            Self::JavaScript => "text/javascript; charset=utf-8",
            Self::Json => "application/json",
            Self::Wasm => "application/wasm",
            Self::Css => "text/css; charset=utf-8",
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Binary => "application/octet-stream",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum PreviewAssetError { InvalidPath, DuplicatePath, Budget, MissingPage }

pub(super) struct PreviewAsset {
    pub(super) kind: PreviewAssetKind,
    pub(super) bytes: Vec<u8>,
}

#[derive(Default)]
pub struct PreviewAssets {
    entries: BTreeMap<String, PreviewAsset>,
    total: usize,
}

impl PreviewAssets {
    /// Accept bytes from an explicitly trusted compiled preview producer.
    /// Never insert secrets or a credential-bearing bootstrap asset.
    pub fn insert(&mut self, path: &str, kind: PreviewAssetKind, bytes: Vec<u8>)
        -> Result<(), PreviewAssetError>
    {
        if !valid_path(path) { return Err(PreviewAssetError::InvalidPath); }
        if self.entries.contains_key(path) { return Err(PreviewAssetError::DuplicatePath); }
        let total = self.total.checked_add(bytes.len()).ok_or(PreviewAssetError::Budget)?;
        if bytes.len() > MAX_PREVIEW_ASSET_BYTES || total > MAX_PREVIEW_TOTAL_BYTES
            || self.entries.len() >= MAX_PREVIEW_ASSETS {
            return Err(PreviewAssetError::Budget);
        }
        self.entries.insert(path.to_owned(), PreviewAsset { kind, bytes });
        self.total = total;
        Ok(())
    }

    pub(super) fn require_page(&self) -> Result<(), PreviewAssetError> {
        if self.entries.get("/").is_some_and(|asset| asset.kind == PreviewAssetKind::Html && !asset.bytes.is_empty()) {
            Ok(())
        } else {
            Err(PreviewAssetError::MissingPage)
        }
    }

    pub(super) fn get(&self, request: &BrowserDebugRequest<'_>, address: SocketAddr)
        -> Result<&PreviewAsset, u16>
    {
        if request.peer.ip() != std::net::IpAddr::V4(Ipv4Addr::LOCALHOST) {
            return Err(403);
        }
        if request.method != "GET" || request.version != "HTTP/1.1" || !valid_path(request.target) {
            return Err(404);
        }
        let headers = request.headers;
        for (index, &(name, value)) in headers.iter().enumerate() {
            if headers[..index].iter().any(|(previous, _)| previous.eq_ignore_ascii_case(name))
                || !value.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
                return Err(400);
            }
        }
        let header = |name: &str| headers.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| *value);
        let host = address.to_string();
        let origin = format!("http://{host}");
        if header("host") != Some(host.as_str())
            || header("origin").is_some_and(|value| value != origin.as_str())
            || header("sec-fetch-site").is_some_and(|value| !matches!(value, "none" | "same-origin")) {
            return Err(403);
        }
        if header("content-length").is_some_and(|value| value != "0")
            || ["transfer-encoding", "content-encoding", "expect", "trailer", "upgrade",
                "authorization", "proxy-authorization", "proxy-connection", "cookie", "range"]
                .iter().any(|name| header(name).is_some()) {
            return Err(400);
        }
        self.entries.get(request.target).ok_or(404)
    }
}

fn valid_path(path: &str) -> bool {
    if path == "/" { return true; }
    path.len() <= 512 && path.starts_with('/') && !path.starts_with("/__cocos_debug")
        && path[1..].split('/').all(|part| !part.is_empty() && part != "." && part != ".."
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_paths_budgets_and_required_page() {
        let mut assets = PreviewAssets::default();
        assert_eq!(assets.require_page(), Err(PreviewAssetError::MissingPage));
        for path in ["", "index.html", "//index.html", "/../index.html", "/a/./b", "/a/%2e%2e/b",
            "/index.html?x=1", "/a\\b", "/__cocos_debug/physics-2d/v1/frame", "/a/"] {
            assert_eq!(assets.insert(path, PreviewAssetKind::Html, vec![]), Err(PreviewAssetError::InvalidPath));
        }
        assets.insert("/", PreviewAssetKind::Html, b"<html></html>".to_vec()).unwrap();
        assets.require_page().unwrap();
        assert_eq!(assets.insert("/", PreviewAssetKind::Html, vec![]), Err(PreviewAssetError::DuplicatePath));
        assert_eq!(assets.insert("/huge", PreviewAssetKind::Binary, vec![0; MAX_PREVIEW_ASSET_BYTES + 1]),
            Err(PreviewAssetError::Budget));
        assets.total = MAX_PREVIEW_TOTAL_BYTES;
        assert_eq!(assets.insert("/extra", PreviewAssetKind::Binary, vec![0]), Err(PreviewAssetError::Budget));
    }
}
