//! The pages of the assessment platform's two interfaces, each a bundle of the
//! directory the configuration names: the staff interface at the root, whose
//! every path but those of the API, of the health endpoints, and of
//! `candidate/` and `reports/` shows its page, and the candidate interface
//! under `candidate/`, whose page `report.html` `reports/` and each path under
//! it show. Every response carries the content security policy of
//! `specs/platform/staff-interface/navigation` "Content of the page is
//! restricted" and `specs/platform/candidate-interface` "Content of the
//! candidate pages is restricted": scripts and styles of the assessment
//! platform's origin, what the player guide's host page policy names for the
//! kernel, a recording the page has read as a file, which the marking screen
//! plays, and no framing by another site. The candidate interface's also carry
//! the permissions policy of `specs/platform/candidate-interface` "Microphone
//! of the candidate pages", which gives the microphone to their own origin
//! alone: the player's recording interaction asks for it through a frame of
//! that origin, and the frames of the content, of opaque origins, get none. It
//! gives the camera to none, which alone keeps it off in Safe Exam Browser for
//! Windows (design decision "A locked browser is Safe Exam Browser, checked by
//! the assessment platform and by the kernel"). The pages are the same files
//! for every examination, and learn the examination only from the entry, so the
//! policy cannot narrow the microphone to the examinations that use it.

use std::path::{Path, PathBuf};

use axum::Router;
use axum::http::{HeaderName, HeaderValue, header};
use axum::response::Redirect;
use axum::routing::get;
use provatia_kernel_client::KernelUrl;
use provatia_service::bundle;
use provatia_service::frame_scripts::{self, FrameScriptHashes, FrameScriptsFailure, asset_route};
use tower_http::set_header::SetResponseHeaderLayer;

/// The permissions policy of the candidate interface's pages (Permissions
/// Policy, "The Permissions-Policy HTTP Header Field").
const CANDIDATE_PERMISSIONS: (HeaderName, HeaderValue) = (
    HeaderName::from_static("permissions-policy"),
    HeaderValue::from_static("microphone=(self), camera=()"),
);

/// The path the candidate interface is served under, for which its bundle
/// is built.
const CANDIDATE_PATH: &str = "/candidate/";

/// [`CANDIDATE_PATH`] as somebody types it. It leads there, since the page
/// finds the score board beside its own address.
const CANDIDATE_PATH_AS_TYPED: &str = "/candidate";

/// The page of a bundle, which the paths of its screens show.
const PAGE: &str = "index.html";

/// The path of the lookup page of score reports, at which a number is
/// typed, and under which each report's number shows its report
/// (`specs/platform/score-reports` "QR code of a report").
const REPORTS_PATH: &str = "/reports";

/// The page of the candidate interface's bundle that looks up a score
/// report.
const REPORT_PAGE: &str = "report.html";

/// The bundles of the two interfaces, with the content security policy of
/// the pages of each.
#[derive(Debug)]
pub struct Pages {
    staff: Bundle,
    candidate: Bundle,
}

impl Pages {
    /// The bundles of the directories `staff` and `candidate`, whose pages
    /// show the player's elements with the kernel `kernel`.
    ///
    /// # Errors
    ///
    /// Returns why a bundle's hash sources of the frame scripts cannot be
    /// read.
    pub async fn read(
        staff: &Path,
        candidate: &Path,
        kernel: &KernelUrl,
    ) -> Result<Self, FrameScriptsFailure> {
        Ok(Self {
            staff: Bundle::read(staff, kernel).await?,
            candidate: Bundle::read(candidate, kernel).await?,
        })
    }

    /// The router of the pages: the candidate interface under `candidate/`,
    /// the lookup page of a score report under `reports/`, and the staff
    /// interface for every other path.
    pub(crate) fn router(&self) -> Router {
        let permissions =
            SetResponseHeaderLayer::overriding(CANDIDATE_PERMISSIONS.0, CANDIDATE_PERMISSIONS.1);
        let report = self.candidate.page(REPORT_PAGE).layer(permissions.clone());
        let candidate = self.candidate.router(None).layer(permissions);
        Router::new()
            .nest_service(REPORTS_PATH, report)
            .route(
                CANDIDATE_PATH_AS_TYPED,
                get(|| async { Redirect::permanent(CANDIDATE_PATH) }),
            )
            .nest_service(CANDIDATE_PATH, candidate)
            .fallback_service(self.staff.router(Some(PAGE)))
    }
}

/// A bundle's directory, and the policy of its pages.
#[derive(Debug)]
struct Bundle {
    directory: PathBuf,
    policy: HeaderValue,
}

impl Bundle {
    /// The bundle in `directory`, whose pages show the player's elements
    /// with the kernel `kernel`.
    async fn read(directory: &Path, kernel: &KernelUrl) -> Result<Self, FrameScriptsFailure> {
        let frame_scripts = frame_scripts::read(directory).await?;
        Ok(Self {
            directory: directory.to_owned(),
            policy: policy(kernel, &frame_scripts),
        })
    }

    /// The bundle's page `page` at every path, with the policy.
    fn page(&self, page: &str) -> Router {
        bundle::page(&self.directory, page).layer(SetResponseHeaderLayer::overriding(
            header::CONTENT_SECURITY_POLICY,
            self.policy.clone(),
        ))
    }

    /// The bundle's files, every response with the policy; a path that
    /// names none shows `page`, if given.
    fn router(&self, page: Option<&str>) -> Router {
        bundle::router(&self.directory, page).layer(SetResponseHeaderLayer::overriding(
            header::CONTENT_SECURITY_POLICY,
            self.policy.clone(),
        ))
    }
}

/// The content security policy of a page that shows the player's elements
/// with the kernel `kernel`, whose portable custom interactions run the
/// scripts of `frame_scripts` inline.
fn policy(kernel: &KernelUrl, frame_scripts: &FrameScriptHashes) -> HeaderValue {
    let kernel_url = kernel.as_url();
    let assets = asset_route(kernel_url);
    let kernel = kernel_url.origin().ascii_serialization();
    HeaderValue::from_str(&format!(
        "default-src 'none'; script-src 'self' {} {assets}; connect-src 'self' {kernel}; \
         img-src 'self' data: {kernel}; media-src 'self' blob: {kernel}; font-src 'self' {kernel}; \
         style-src 'self' 'unsafe-inline' {kernel}; base-uri 'self' {kernel}; \
         form-action 'none'; frame-ancestors 'self'",
        frame_scripts.sources()
    ))
    .expect("the policy is ASCII: an origin serialises so")
}
