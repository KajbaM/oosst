//! The files of the web UI (NFR-PERF-012, docs/14 §13). The UI build writes
//! a gzip file beside each script, style and WASM file, so the station
//! compresses nothing at run time.

use axum::{
    body::Body,
    extract::Path,
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Redirect, Response},
};
use rust_embed::RustEmbed;
use std::borrow::Cow;

#[derive(RustEmbed)]
#[folder = "../../web/dist/"]
struct WebAssets;

/// One file of the UI.
struct UiFile {
    data: Cow<'static, [u8]>,
    sha256: [u8; 32],
}

fn ui_file(name: &str) -> Option<UiFile> {
    WebAssets::get(name).map(|file| UiFile {
        sha256: file.metadata.sha256_hash(),
        data: file.data,
    })
}

/// The build puts a hash of the content in the name of each file in this
/// folder, so a file with the same name never changes.
const HASHED_FOLDER: &str = "assets/";
/// A browser can keep a file with a hash in its name for one year.
const KEEP: HeaderValue = HeaderValue::from_static("public, max-age=31536000, immutable");
/// A browser asks the station before it uses another file again. Thus a new
/// version of the station shows its own UI at the next load.
const ASK: HeaderValue = HeaderValue::from_static("no-cache");

pub(crate) async fn index(headers: HeaderMap) -> Response {
    asset_response("index.html", &headers, ui_file)
}

/// The UI file of `path`. A path under `/api/` is not a page of the UI: a
/// client with a wrong path gets 404, not the UI with the status 200.
/// `/help/` opens the first page of the user guide (NFR-USA-008).
pub(crate) async fn static_asset(Path(path): Path<String>, headers: HeaderMap) -> Response {
    if path == "api" || path.starts_with("api/") {
        return (StatusCode::NOT_FOUND, "The station has no such route").into_response();
    }
    if path == "help" || path == "help/" {
        return Redirect::temporary("/help/index.html").into_response();
    }
    asset_response(&path, &headers, ui_file)
}

/// The UI file of a request path and the file name that gives its type. A
/// client route such as `/pair` has no file, so it gets `index.html` with
/// the type of `index.html` (FR-NET-003). Else the browser downloads it.
fn resolve_asset<T>(path: &str, get: impl Fn(&str) -> Option<T>) -> Option<(&str, T)> {
    let path = if path.is_empty() { "index.html" } else { path };
    get(path)
        .map(|file| (path, file))
        .or_else(|| get("index.html").map(|file| ("index.html", file)))
}

/// The items of a header with a list of values, for example
/// `gzip, br;q=0.5`.
fn items(headers: &HeaderMap, name: header::HeaderName) -> impl Iterator<Item = &str> {
    headers
        .get_all(name)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(str::trim)
}

/// True when the client reads gzip. `gzip;q=0` is a refusal.
fn accepts_gzip(headers: &HeaderMap) -> bool {
    items(headers, header::ACCEPT_ENCODING).any(|item| {
        let mut parts = item.split(';').map(str::trim);
        let gzip = parts
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case("gzip"));
        let refused = parts
            .filter_map(|part| part.strip_prefix("q="))
            .any(|q| q.parse::<f32>().is_ok_and(|q| q <= 0.0));
        gzip && !refused
    })
}

/// The tag of the content. The two forms of a file have different tags,
/// because their bytes are different.
fn tag(file: &UiFile, gzip: bool) -> String {
    let hex: String = file.sha256[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let form = if gzip { "-gz" } else { "" };
    format!("\"{hex}{form}\"")
}

fn asset_response(
    path: &str,
    headers: &HeaderMap,
    get: impl Fn(&str) -> Option<UiFile>,
) -> Response {
    let Some((name, file)) = resolve_asset(path, &get) else {
        return (
            StatusCode::NOT_FOUND,
            "Web app assets are missing. Run `npm --prefix web run build`.",
        )
            .into_response();
    };
    let packed = get(&format!("{name}.gz"));
    let has_two_forms = packed.is_some();
    let packed = packed.filter(|_| accepts_gzip(headers));
    let gzip = packed.is_some();
    let etag = tag(&file, gzip);
    // A proxy can make a weak tag of a tag.
    let known = items(headers, header::IF_NONE_MATCH)
        .any(|item| item == "*" || item.trim_start_matches("W/") == etag);
    let body = if known {
        Body::empty()
    } else {
        Body::from(packed.map_or(file.data, |packed| packed.data))
    };
    let mut response = Response::new(body);
    if known {
        *response.status_mut() = StatusCode::NOT_MODIFIED;
    }
    let out = response.headers_mut();
    let mime = mime_guess::from_path(name).first_or_octet_stream();
    out.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(mime.as_ref())
            .unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    let cache = if name.starts_with(HASHED_FOLDER) {
        KEEP
    } else {
        ASK
    };
    out.insert(header::CACHE_CONTROL, cache);
    if let Ok(etag) = HeaderValue::from_str(&etag) {
        out.insert(header::ETAG, etag);
    }
    if has_two_forms {
        out.insert(header::VARY, HeaderValue::from_static("accept-encoding"));
    }
    if gzip && !known {
        out.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(name: &str) -> Option<UiFile> {
        let data: &'static [u8] = match name {
            "index.html" => b"<!doctype html>",
            "assets/app-1a2b.js" => b"script script script",
            "assets/app-1a2b.js.gz" => b"packed",
            _ => return None,
        };
        let mut sha256 = [0; 32];
        sha256[0] = u8::try_from(data.len()).unwrap();
        Some(UiFile {
            data: data.into(),
            sha256,
        })
    }

    fn get(path: &str, headers: &[(header::HeaderName, &'static str)]) -> Response {
        let headers = headers
            .iter()
            .map(|(name, value)| (name.clone(), HeaderValue::from_static(value)))
            .collect();
        asset_response(path, &headers, files)
    }

    async fn body(response: Response) -> Vec<u8> {
        axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap()
            .to_vec()
    }

    /// A client route gets `index.html` as HTML, not as a download.
    #[test]
    fn fr_net_003_client_route_is_served_as_html() {
        // `coach` is the Coach view deep link (FR-COACH-001, docs/17 §1).
        for path in ["", "pair", "live", "coach", "assets/old-9f.js"] {
            let response = get(path, &[]);
            assert_eq!(response.status(), StatusCode::OK, "{path}");
            assert_eq!(response.headers()[header::CONTENT_TYPE], "text/html");
            // The page must not stay in the cache under another name.
            assert_eq!(response.headers()[header::CACHE_CONTROL], "no-cache");
        }
        let script = get("assets/app-1a2b.js", &[]);
        assert_eq!(script.headers()[header::CONTENT_TYPE], "text/javascript");
        assert!(resolve_asset("pair", |_: &str| None::<()>).is_none());
    }

    #[tokio::test]
    async fn nfr_usa_008_the_help_folder_opens_the_first_page_of_the_guide() {
        for path in ["help", "help/"] {
            let response = static_asset(Path(path.to_owned()), HeaderMap::new()).await;
            assert_eq!(response.status(), StatusCode::TEMPORARY_REDIRECT, "{path}");
            assert_eq!(response.headers()[header::LOCATION], "/help/index.html");
        }
    }

    #[tokio::test]
    async fn nfr_perf_012_a_script_goes_out_with_gzip() {
        let accept = [(header::ACCEPT_ENCODING, "br, GZIP;q=0.8")];
        let response = get("assets/app-1a2b.js", &accept);
        assert_eq!(response.headers()[header::CONTENT_ENCODING], "gzip");
        assert_eq!(response.headers()[header::VARY], "accept-encoding");
        assert_eq!(response.headers()[header::CONTENT_TYPE], "text/javascript");
        assert_eq!(body(response).await, b"packed");
        // A client without gzip gets the file itself.
        for accept in ["gzip;q=0", "br", ""] {
            let response = get("assets/app-1a2b.js", &[(header::ACCEPT_ENCODING, accept)]);
            assert!(!response.headers().contains_key(header::CONTENT_ENCODING));
            assert_eq!(response.headers()[header::VARY], "accept-encoding");
            assert_eq!(body(response).await, b"script script script");
        }
    }

    #[tokio::test]
    async fn nfr_perf_012_a_known_file_is_not_sent_again() {
        let first = get("", &[]);
        let etag = first.headers()[header::ETAG].to_str().unwrap().to_owned();
        let known: &'static str = Box::leak(format!("\"other\", W/{etag}").into_boxed_str());
        let again = get("", &[(header::IF_NONE_MATCH, known)]);
        assert_eq!(again.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(again.headers()[header::ETAG], etag.as_str());
        assert!(body(again).await.is_empty());
        let other = get("", &[(header::IF_NONE_MATCH, "\"other\"")]);
        assert_eq!(other.status(), StatusCode::OK);
    }

    #[test]
    fn nfr_perf_012_only_files_with_a_hash_stay_in_the_cache() {
        let script = get("assets/app-1a2b.js", &[]);
        let cache = script.headers()[header::CACHE_CONTROL].to_str().unwrap();
        assert!(cache.contains("immutable"), "{cache}");
        assert_eq!(get("", &[]).headers()[header::CACHE_CONTROL], "no-cache");
        // The two forms of a file have different tags.
        let packed = get("assets/app-1a2b.js", &[(header::ACCEPT_ENCODING, "gzip")]);
        assert_ne!(
            script.headers()[header::ETAG],
            packed.headers()[header::ETAG]
        );
    }
}
