//! The files of a bundle that `pnpm build` writes for browsers: a page or
//! an entry module under a name of its own, and under `assets/` the files
//! they load, each named after a digest of its content.

use std::path::Path;

use axum::Router;
use axum::http::{HeaderValue, Response, header};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

/// The directory of a bundle whose files are named after a digest of their
/// content.
const ASSETS: &str = "assets";

/// How a browser keeps a file of [`ASSETS`], whose name changes with its
/// content: for a year, without asking whether it changed even when its
/// page is reloaded (RFC 8246, section 2).
const KEPT: HeaderValue = HeaderValue::from_static("public, max-age=31536000, immutable");

/// How a browser keeps any other file: it asks whether the file changed
/// before each use, so that a new release's files take its place.
const ASKED_FOR: HeaderValue = HeaderValue::from_static("no-cache");

/// The files of the bundle in `directory`, at their paths. A file with a
/// compressed copy beside it, `<file>.br` or `<file>.gz`, is sent as the
/// copy to a browser that accepts its coding. A path outside `assets/`
/// that names no file shows `page`, a file of the bundle, or answers 404
/// when none is given.
///
/// # Examples
///
/// ```
/// use std::path::Path;
///
/// use axum::Router;
/// use provatia_service::bundle;
///
/// let player: Router = bundle::router(Path::new("/srv/player"), None);
/// let interface: Router = bundle::router(Path::new("/srv/staff"), Some("index.html"));
/// ```
pub fn router<S: Clone + Send + Sync + 'static>(directory: &Path, page: Option<&str>) -> Router<S> {
    let assets = files(&directory.join(ASSETS));
    let others = files(directory);
    let others = match page {
        Some(page) => {
            Router::new().fallback_service(others.fallback(ServeFile::new(directory.join(page))))
        }
        None => Router::new().fallback_service(others),
    };
    others
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            ASKED_FOR,
        ))
        .nest_service(
            &format!("/{ASSETS}"),
            Router::<()>::new()
                .fallback_service(assets)
                .layer(SetResponseHeaderLayer::overriding(
                    header::CACHE_CONTROL,
                    |answer: &Response<_>| {
                        // A file that is missing may exist in the next release.
                        answer.status().is_success().then_some(KEPT)
                    },
                )),
        )
        .layer(SetResponseHeaderLayer::overriding(
            header::CONTENT_TYPE,
            with_charset,
        ))
        // A cache between the service and the browser keeps each coding
        // apart (RFC 9110, section 12.5.5).
        .layer(SetResponseHeaderLayer::overriding(
            header::VARY,
            HeaderValue::from_name(header::ACCEPT_ENCODING),
        ))
}

/// The page `page` of the bundle in `directory`, at every path, which loads
/// its files from where the bundle's own router serves them.
///
/// # Examples
///
/// ```
/// use std::path::Path;
///
/// use axum::Router;
/// use provatia_service::bundle;
///
/// let lookup: Router = bundle::page(Path::new("/srv/candidate"), "report.html");
/// ```
pub fn page<S: Clone + Send + Sync + 'static>(directory: &Path, page: &str) -> Router<S> {
    Router::new()
        .fallback_service(ServeFile::new(directory.join(page)))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            ASKED_FOR,
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::CONTENT_TYPE,
            with_charset,
        ))
}

/// The media type of `answer` with the encoding of the bundle's text, which
/// the server of its files leaves out (OWASP ASVS 5.0.0 requirement 4.1.1);
/// `None`, which leaves the type as it is, for a type that takes no charset.
fn with_charset<B>(answer: &Response<B>) -> Option<HeaderValue> {
    let media_type = answer.headers().get(header::CONTENT_TYPE)?.to_str().ok()?;
    (media_type.starts_with("text/") || media_type.ends_with("+xml"))
        .then(|| HeaderValue::try_from(format!("{media_type}; charset=utf-8")).ok())
        .flatten()
}

/// The files of `directory`, each sent as its compressed copy to a browser
/// that accepts it.
fn files(directory: &Path) -> ServeDir {
    ServeDir::new(directory)
        .precompressed_br()
        .precompressed_gzip()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;
    use uuid::Uuid;

    use super::*;

    /// A bundle in a directory of its own, removed when this is dropped.
    struct Bundle(PathBuf);

    impl Bundle {
        /// A page, an entry module with both copies, and a chunk under
        /// `assets/` with a gzip copy alone. A copy holds its own name in
        /// place of compressed content, which tells what was sent.
        fn create() -> Self {
            let directory =
                std::env::temp_dir().join(format!("provatia-test-bundle-{}", Uuid::new_v4()));
            fs::create_dir_all(directory.join(ASSETS)).expect("a directory for the bundle");
            for (file, content) in [
                ("index.html", "page"),
                ("entry.js", "entry"),
                ("entry.js.br", "entry br"),
                ("entry.js.gz", "entry gz"),
                ("assets/chunk-B1.js", "chunk"),
                ("assets/chunk-B1.js.gz", "chunk gz"),
            ] {
                fs::write(directory.join(file), content).expect("a file of the bundle");
            }
            Self(directory)
        }

        /// The status, `Content-Encoding`, `Cache-Control`, and body of the
        /// answer to `path` from a browser that accepts `codings`, when
        /// paths that name no file show `page`.
        async fn answer(
            &self,
            page: Option<&str>,
            path: &str,
            codings: &str,
        ) -> (StatusCode, String, String, String) {
            let request = Request::get(path)
                .header(header::ACCEPT_ENCODING, codings)
                .body(Body::empty())
                .expect("a request");
            let response = router::<()>(&self.0, page)
                .oneshot(request)
                .await
                .expect("the router answers");
            assert_eq!(response.headers()[header::VARY], "accept-encoding");
            let header = |name| {
                response
                    .headers()
                    .get(name)
                    .map_or_default(|value| value.to_str().expect("text").to_owned())
            };
            let (status, coding, kept) = (
                response.status(),
                header(header::CONTENT_ENCODING),
                header(header::CACHE_CONTROL),
            );
            let body = to_bytes(response.into_body(), 1024).await.expect("a body");
            (
                status,
                coding,
                kept,
                String::from_utf8(body.to_vec()).expect("text"),
            )
        }
    }

    impl Drop for Bundle {
        fn drop(&mut self) {
            // A directory left behind fails no test.
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// An answer that a file of the bundle gives.
    fn found(coding: &str, kept: &HeaderValue, body: &str) -> (StatusCode, String, String, String) {
        (
            StatusCode::OK,
            coding.to_owned(),
            kept.to_str().expect("text").to_owned(),
            body.to_owned(),
        )
    }

    /// services/operations#First load of a bundle
    /// services/operations#Bundle loaded again
    /// services/operations#First load of a bundle
    /// services/operations#Bundle loaded again
    #[tokio::test]
    async fn a_file_is_sent_as_the_copy_the_browser_accepts() {
        let bundle = Bundle::create();
        for (path, codings, expected) in [
            ("/entry.js", "gzip, br", found("br", &ASKED_FOR, "entry br")),
            ("/entry.js", "gzip", found("gzip", &ASKED_FOR, "entry gz")),
            ("/entry.js", "identity", found("", &ASKED_FOR, "entry")),
            (
                "/assets/chunk-B1.js",
                "gzip, br",
                found("gzip", &KEPT, "chunk gz"),
            ),
            ("/assets/chunk-B1.js", "br", found("", &KEPT, "chunk")),
        ] {
            assert_eq!(
                bundle.answer(None, path, codings).await,
                expected,
                "{path} for {codings}"
            );
        }
    }

    /// A page open since an earlier release may ask for a chunk of it. The
    /// page in the chunk's place would be kept as the chunk for a year.
    ///
    /// services/operations#File of an earlier release
    /// services/operations#File of an earlier release
    #[tokio::test]
    async fn a_missing_asset_is_not_found_and_not_kept() {
        let bundle = Bundle::create();
        let (status, _, kept, _) = bundle
            .answer(Some("index.html"), "/assets/chunk-A0.js", "br")
            .await;
        assert_eq!((status, kept.as_str()), (StatusCode::NOT_FOUND, ""));
    }

    #[tokio::test]
    async fn another_path_shows_the_page_when_one_is_given() {
        let bundle = Bundle::create();
        assert_eq!(
            bundle
                .answer(Some("index.html"), "/examinations/1", "br")
                .await,
            found("", &ASKED_FOR, "page")
        );
        let (status, ..) = bundle.answer(None, "/examinations/1", "br").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn every_text_states_its_encoding() {
        let bundle = Bundle::create();
        for (file, media_type) in [
            ("index.html", "text/html; charset=utf-8"),
            ("entry.js", "text/javascript; charset=utf-8"),
            ("assets/style.css", "text/css; charset=utf-8"),
            ("assets/icon.svg", "image/svg+xml; charset=utf-8"),
            ("licenses.txt", "text/plain; charset=utf-8"),
            ("README.md", "text/markdown; charset=utf-8"),
            ("manifest.json", "application/json"),
            ("assets/font.woff2", "font/woff2"),
        ] {
            fs::write(bundle.0.join(file), file).expect("a file of the bundle");
            for router in [router::<()>(&bundle.0, None), page(&bundle.0, file)] {
                let request = Request::get(format!("/{file}")).body(Body::empty());
                let response = router
                    .oneshot(request.expect("a request"))
                    .await
                    .expect("the router answers");
                assert_eq!(response.status(), StatusCode::OK, "{file}");
                assert_eq!(response.headers()[header::CONTENT_TYPE], media_type);
            }
        }
    }

    /// A bundle's file in another's place, such as `index.html` at `/`,
    /// would show another page than the one asked for.
    #[tokio::test]
    async fn a_page_is_shown_at_every_path() {
        let bundle = Bundle::create();
        for path in ["/", "/index.html", "/assets/chunk-B1.js", "/ABCD1234"] {
            let response = page::<()>(&bundle.0, "entry.js")
                .oneshot(Request::get(path).body(Body::empty()).expect("a request"))
                .await
                .expect("the router answers");
            assert_eq!(
                (
                    response.status(),
                    &response.headers()[header::CACHE_CONTROL]
                ),
                (StatusCode::OK, &ASKED_FOR),
                "{path}"
            );
            let body = to_bytes(response.into_body(), 1024).await.expect("a body");
            assert_eq!(body, "entry", "{path}");
        }
    }
}
