//! The HTML pages the tool shows in a user's browser, and the files they
//! load from the tool, which `files` serves. A page that names a delivery
//! or test shows its title as the kernel gave it, escaped, and in no stated
//! language, since its author stated none. Every page but the
//! player's is styled by the player's tokens and the tool's stylesheet,
//! and loads styles and scripts from the tool alone. `strings` holds what
//! the pages say, in each language.

pub(crate) mod files;
pub(crate) mod strings;

use std::fmt::Write as _;
use std::iter;
use std::num::NonZeroU32;

use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use provatia_kernel_client::{
    ContentSummary, Cursor, Delivery, ExternalScored, Page, ProblemCode, RequestError,
    ReviewPolicy, TestId,
};
use provatia_lti::{AuthenticationResponse, DeepLinkingResponse, RESPONSE_PARAMETER};
use provatia_service::frame_scripts::{FrameScriptHashes, asset_route};
use provatia_service::{is_database_unavailable, log};
use reqwest::Url;
use serde_json::json;
use time::OffsetDateTime;

use self::strings::{Locale, Text};
use crate::configuration::PublicUrls;
use crate::launch::admission::Standing;

/// The form field in which the tool's page at a launch posts the state it
/// read from the learning platform's postMessage storage.
const STORED_STATE_FIELD: &str = "stored_state";

/// The prefix of the key under which the tool keeps a login's state in the
/// learning platform's postMessage storage, before the state itself: a key
/// built from the state lets launches in several frames keep theirs apart
/// (LTI OIDC Login with LTI Client Side postMessages, section 2.3.3).
const STORAGE_KEY_PREFIX: &str = "state_";

/// The review policies an instructor chooses from, with their labels.
const REVIEW_POLICIES: [(ReviewPolicy, Text); 3] = [
    (ReviewPolicy::None, Text::SeesNothing),
    (ReviewPolicy::Responses, Text::SeesResponses),
    (ReviewPolicy::ResponsesAndSolutions, Text::SeesSolutions),
];

/// The content security policy of a page that runs no script and posts no
/// form.
const STATIC_POLICY: &str =
    "default-src 'none'; style-src 'self'; base-uri 'none'; form-action 'none'";

/// The content security policy of a page that runs no script, and posts its
/// forms to the tool.
const FORM_POLICY: &str =
    "default-src 'none'; style-src 'self'; base-uri 'none'; form-action 'self'";

/// The challenge of a launch refused with 401, without which HTTP allows no
/// 401 (RFC 9110, section 15.5.2). It names what authenticates a launch, the
/// ID token its learning platform posts, so no browser asks its user for it.
const LAUNCH_CHALLENGE: HeaderValue = HeaderValue::from_static(r#"Bearer realm="id_token""#);

/// The step of the tool a refused request was part of, which titles the
/// page that refuses it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Step {
    /// A login, a launch, or the page a launch shows.
    Launch,
    /// A deep linking request, its picker, or the choice made in it.
    Choice,
}

impl Step {
    /// The page's title, which heads it too.
    const fn title(self) -> Text {
        match self {
            Self::Launch => Text::NotOpened,
            Self::Choice => Text::AssessmentCannotBeLinked,
        }
    }
}

/// What the picker shows: a page of the tenant's open deliveries and a page
/// of its tests, found by `title` when given.
#[derive(Debug)]
pub(crate) struct Picker<'a> {
    /// Where the choice is posted, the picker's own URL.
    pub(crate) action: &'a Url,
    pub(crate) deliveries: &'a Page<Delivery>,
    pub(crate) tests: &'a Page<ContentSummary<TestId>>,
    /// The text the titles of both were searched for.
    pub(crate) title: Option<&'a str>,
}

/// Where a login's state is kept in the learning platform's postMessage
/// storage: the frame of its page, the origin it answers from, and the key.
pub(crate) struct PlatformStorage<'a> {
    /// The name of the frame, or `_parent` for the page that frames the
    /// tool, as the login initiation's `lti_storage_target` named it.
    pub(crate) target: &'a str,
    /// The origin of the learning platform's authorisation endpoint, the
    /// only one the frame is sent messages for and answers from (LTI
    /// postMessage Storage, section 1.1.1.1).
    pub(crate) origin: &'a str,
    /// The login's state, which the key names and which is the value kept.
    pub(crate) state: &'a str,
}

/// The pages that answer a request: where the files they load are, the
/// language they speak, and the page a refusal leads back to, if any.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pages<'a> {
    pub(crate) urls: &'a PublicUrls,
    pub(crate) locale: Locale,
    /// The picker of a refused choice, where the user chooses again.
    pub(crate) way_back: Option<&'a Url>,
}

/// The status of an answer that `error` kept the tool from giving: 503 where
/// its database was unavailable, since the request may succeed when repeated,
/// and 500 otherwise.
fn failure_status(error: &(dyn std::error::Error + 'static)) -> StatusCode {
    let mut causes = iter::successors(Some(error), |error| error.source());
    if causes.any(|cause| cause.downcast_ref().is_some_and(is_database_unavailable)) {
        StatusCode::SERVICE_UNAVAILABLE
    } else {
        StatusCode::INTERNAL_SERVER_ERROR
    }
}

impl<'a> Pages<'a> {
    /// The pages that load their files from `urls`, in the language that the
    /// `headers` of the request prefer.
    pub(crate) fn new(urls: &'a PublicUrls, headers: &HeaderMap) -> Self {
        Self {
            urls,
            locale: Locale::accepted(headers),
            way_back: None,
        }
    }

    /// The pages in the language that `tag` names, as a launch does, when they
    /// speak it.
    pub(crate) fn in_language(self, tag: Option<&str>) -> Self {
        Self {
            locale: tag.and_then(Locale::of_tag).unwrap_or(self.locale),
            ..self
        }
    }

    /// A page telling the user why the tool cannot go on with `step`, with
    /// `status`, and leading back to where they choose again, if anywhere.
    pub(crate) fn refusal(self, step: Step, status: StatusCode, reason: Text) -> Response {
        let title = self.text(step.title());
        let way_back = self.way_back.map_or_else(String::new, |url| {
            format!(
                "\n<a class=\"provatia-button\" data-variant=\"primary\" href=\"{}\">{}</a>",
                escape(url.as_str()),
                self.text(Text::ChooseAgain)
            )
        });
        let body = format!(
            "<main>\n<h1>{title}</h1>\n<p>{}</p>{way_back}\n</main>",
            self.text(reason)
        );
        let mut response = (status, self.styled(title, &body, STATIC_POLICY)).into_response();
        if status == StatusCode::UNAUTHORIZED {
            response
                .headers_mut()
                .insert(header::WWW_AUTHENTICATE, LAUNCH_CHALLENGE);
        }
        response
    }

    /// Logs a failure of the tool, with `context` and the chain of `error`'s
    /// causes, and returns the page of `step` that tells the user to try again.
    pub(crate) fn failure(
        self,
        step: Step,
        context: &str,
        error: &(dyn std::error::Error + 'static),
    ) -> Response {
        let status = failure_status(error);
        let fields = [("error", json!(log::chain(&error)))];
        if status == StatusCode::SERVICE_UNAVAILABLE {
            log::warning(context, fields);
        } else {
            log::error(context, fields);
        }
        self.refusal(step, status, Text::Failed)
    }

    /// The page of `step` for `error`, by which the kernel refused a request
    /// of the tool or left it without an answer. It says `absent` where the
    /// kernel does not hold what was asked for, whom to tell where somebody
    /// else has to act, and otherwise `unanswered`, which asks to try again.
    pub(crate) fn kernel_failure(
        self,
        step: Step,
        error: &RequestError,
        absent: Text,
        unanswered: Text,
    ) -> Response {
        let (status, reason) = match error.problem().map(|problem| &problem.code) {
            Some(ProblemCode::NotFound) => (StatusCode::NOT_FOUND, absent),
            Some(ProblemCode::DeliveryClosed) => (StatusCode::CONFLICT, Text::AssessmentClosed),
            Some(ProblemCode::NothingPresented) => (StatusCode::CONFLICT, Text::NothingPresented),
            Some(ProblemCode::TenantSuspended | ProblemCode::Unauthenticated) => {
                (StatusCode::BAD_GATEWAY, Text::NoLongerAllowed)
            }
            _ => (StatusCode::BAD_GATEWAY, unanswered),
        };
        // Whoever reads the log suspended the tenant themselves.
        if status == StatusCode::BAD_GATEWAY && !error.is_suspension() {
            log::warning(
                "the kernel refused a request, or failed",
                [("error", json!(log::chain(error)))],
            );
        }
        self.refusal(step, status, reason)
    }

    /// The page of `step` that tells the user to try again, when the tool has
    /// given the request up.
    pub(crate) fn unavailable(self, step: Step) -> Response {
        self.refusal(step, StatusCode::SERVICE_UNAVAILABLE, Text::Failed)
    }

    /// The page that runs the player, in the page's language, for the
    /// attempt of `candidate_session_token`, at the kernel `kernel`. The
    /// browser offers no translation of it, which would give away a test of a
    /// language, and does not load it again as it is pulled down on a phone.
    /// The candidate session token is in the page, so the page is not stored, and
    /// its content security policy lets it load scripts from the tool alone and
    /// reach the kernel alone; and, as the player guide states for a host page,
    /// lets the frame of a portable custom interaction, which keeps the page's
    /// policy, run the scripts of `frame_scripts` inline, load modules from the
    /// kernel's asset route, and set its base URL to the kernel's. A script of
    /// the tool shows the page's template, styled as the tool's other pages,
    /// once the kernel refuses the token.
    pub(crate) fn player(
        self,
        kernel: &Url,
        candidate_session_token: &str,
        frame_scripts: &FrameScriptHashes,
    ) -> Response {
        let head = format!(
            "<meta name=\"google\" content=\"notranslate\">\n\
             <style>html {{ overscroll-behavior-y: contain; }}</style>\n\
             <script type=\"module\" src=\"{}\"></script>\n\
             <script type=\"module\" src=\"{}\"></script>\n",
            escape(self.urls.session_end_script.as_str()),
            escape(self.urls.player.as_str())
        );
        let body = format!(
            "<provatia-player base-url=\"{}\" token=\"{}\" language=\"{}\"></provatia-player>\n\
             <template id=\"session-ended\" data-title=\"{ended}\">\n{}\
             <main>\n<div role=\"alert\">\n<h1>{ended}</h1>\n<p>{}</p>\n</div>\n</main>\n</template>",
            escape(kernel.as_str()),
            escape(candidate_session_token),
            self.locale.tag(),
            self.stylesheets(),
            self.text(Text::LaunchForSession),
            ended = self.text(Text::SessionEnded)
        );
        let assets = asset_route(kernel);
        let kernel = kernel.origin().ascii_serialization();
        let policy = format!(
            "default-src 'none'; script-src 'self' {} {assets}; connect-src {kernel}; \
             img-src {kernel} data:; media-src blob: {kernel}; font-src {kernel}; \
             style-src 'self' 'unsafe-inline' {kernel}; base-uri {kernel}; form-action 'none'",
            frame_scripts.sources()
        );
        let page = self.page(self.text(Text::Assessment), &head, &body);
        served(page, &policy)
    }

    /// The page that shows a user who takes no attempt, such as an instructor,
    /// what a resource link offers learners: `delivery`'s title and review
    /// policy, and `attempt_limit`, the link's.
    pub(crate) fn link_details(
        self,
        delivery: &Delivery,
        attempt_limit: Option<NonZeroU32>,
    ) -> Response {
        let limit = attempt_limit.map_or_else(
            || self.text(Text::NoLimit).to_owned(),
            |limit| limit.get().to_string(),
        );
        let body = format!(
            "<main>\n<h1 lang=\"\">{}</h1>\n<dl>\n<dt>{}</dt><dd>{}</dd>\n\
             <dt>{}</dt><dd>{}</dd>\n</dl>\n</main>",
            escape(&delivery.title),
            self.text(Text::SeenAfterAttempt),
            self.review(delivery),
            self.text(Text::AttemptLimit),
            escape(&limit)
        );
        self.styled(&delivery.title, &body, STATIC_POLICY)
    }

    /// The page of a learner whom a launch shows no attempt: how they stand in
    /// the delivery, and, with a `choice`, its identifier and what a further
    /// attempt does to their score in a gradebook, the buttons that start one
    /// and show the answers of the latest. Those come first, since nothing is
    /// lost by looking.
    pub(crate) fn standing(
        self,
        standing: &Standing,
        choice: Option<(&str, Option<Text>)>,
    ) -> Response {
        let title = &standing.delivery.title;
        let taken = self.locale.taken(standing.taken);
        let stands = match standing.left {
            Some(0) => format!("{taken} {}", self.text(Text::NoneLeft)),
            _ if !standing.may_take_again() => format!("{taken} {}", self.text(Text::Closed)),
            Some(left) => format!("{taken} {}", self.locale.left(left)),
            None => taken,
        };
        let mut body = format!(
            "<main>\n<h1 lang=\"\">{}</h1>\n<p>{stands}</p>\n",
            escape(title)
        );
        if let Some((choice, score)) = choice {
            if let Some(score) = score {
                self.paragraph(&mut body, score);
            }
            let [review, again] = [("review", Text::SeeAnswers), ("again", Text::TakeAgain)];
            let buttons = if standing.shows_answers() {
                vec![review, again]
            } else {
                vec![again]
            };
            let action = self.urls.launch_choice(choice);
            writeln!(
                body,
                "<form method=\"post\" action=\"{}\">",
                escape(action.as_str())
            )
            .expect("writing to a string succeeds");
            let mut variant = " data-variant=\"primary\"";
            for (name, label) in buttons {
                writeln!(
                    body,
                    "<button class=\"provatia-button\"{variant} name=\"{name}\">{}</button>",
                    self.text(label)
                )
                .expect("writing to a string succeeds");
                variant = "";
            }
            body.push_str("</form>\n");
        }
        body.push_str("</main>");
        self.styled(title, &body, FORM_POLICY)
    }

    /// The page on which an instructor links an open delivery, or creates one
    /// from a test, and sets the link's attempt limit. Its forms post to the
    /// picker alone, and it runs no script.
    pub(crate) fn picker(self, picker: &Picker<'_>) -> Response {
        let action = escape(picker.action.as_str());
        let mut body = String::new();
        write!(
            body,
            "<main>\n<h1>{}</h1>\n\
             <form method=\"get\" action=\"{action}\">\n<div class=\"provatia-field\">\n\
             <label class=\"provatia-field-label\" for=\"title\">{}</label>\n\
             <input class=\"provatia-field-control\" id=\"title\" name=\"title\" type=\"search\" \
             value=\"{}\">\n</div>\n\
             <button class=\"provatia-button\">{}</button>\n</form>\n\
             <form method=\"post\" action=\"{action}\">\n<fieldset>\n\
             <legend class=\"provatia-field-label\">{}</legend>\n",
            self.text(Text::ChooseAssessment),
            self.text(Text::FindByTitle),
            escape(picker.title.unwrap_or_default()),
            self.text(Text::Find),
            self.text(Text::OpenDelivery)
        )
        .expect("writing to a string succeeds");
        for delivery in &picker.deliveries.data {
            let value = ("delivery", delivery.id.as_str());
            let description = self.description(delivery);
            choice(&mut body, value, &delivery.title, (&description, true));
        }
        // What a list without an entry says: that nothing has the title, or
        // that there is `nothing` to choose.
        let empty = |nothing| picker.title.map_or(nothing, |_| Text::NoTitleMatches);
        if picker.deliveries.data.is_empty() {
            self.paragraph(&mut body, empty(Text::NoOpenDelivery));
        }
        body.push_str("</fieldset>\n");
        self.more(
            &mut body,
            picker,
            ("deliveries", Text::MoreDeliveries),
            picker.deliveries.next_cursor.as_ref(),
        );
        self.attempt_limit(&mut body, "delivery-attempt-limit");
        write!(
            body,
            "<button class=\"provatia-button\" data-variant=\"primary\">{}</button>\n</form>\n\
             <form method=\"post\" action=\"{action}\">\n<fieldset>\n\
             <legend class=\"provatia-field-label\">{}</legend>\n",
            self.text(Text::LinkDelivery),
            self.text(Text::NewDelivery)
        )
        .expect("writing to a string succeeds");
        for test in &picker.tests.data {
            let mut scorers = test.external_scored.iter().flatten();
            let needs_marker = scorers.any(|scorer| *scorer == ExternalScored::Human);
            let created = self.created(test.created_at);
            let note = if needs_marker {
                format!("{created} {}", self.text(Text::NeedsMarker))
            } else {
                created
            };
            let value = ("test", test.id.as_str());
            choice(&mut body, value, &test.title, (&note, !needs_marker));
        }
        if picker.tests.data.is_empty() {
            self.paragraph(&mut body, empty(Text::NoTest));
        }
        body.push_str("</fieldset>\n");
        self.more(
            &mut body,
            picker,
            ("tests", Text::MoreTests),
            picker.tests.next_cursor.as_ref(),
        );
        write!(
            body,
            "<div class=\"provatia-field\">\n\
             <label class=\"provatia-field-label\" for=\"review-policy\">{}</label>\n\
             <span class=\"provatia-select\"><select class=\"provatia-field-control\" \
             id=\"review-policy\" name=\"review_policy\">\n",
            self.text(Text::SeenAfterAttempt)
        )
        .expect("writing to a string succeeds");
        for (policy, label) in REVIEW_POLICIES {
            writeln!(
                body,
                "<option value=\"{}\">{}</option>",
                policy.as_str(),
                self.text(label)
            )
            .expect("writing to a string succeeds");
        }
        body.push_str("</select></span>\n</div>\n");
        self.attempt_limit(&mut body, "test-attempt-limit");
        write!(
            body,
            "<button class=\"provatia-button\">{}</button>\n</form>\n\
             <form method=\"post\" action=\"{action}\">\n\
             <button class=\"provatia-button\" data-variant=\"text\" name=\"cancel\">{}</button>\n\
             </form>\n</main>",
            self.text(Text::CreateAndLink),
            self.text(Text::Cancel)
        )
        .expect("writing to a string succeeds");
        self.styled(self.text(Text::ChooseAssessment), &body, FORM_POLICY)
    }

    /// The page that returns `response` to the learning platform: a form that
    /// posts it to the return URL, which the tool's script submits as the page
    /// loads (Deep Linking 2.0, section 2.3).
    pub(crate) fn deep_linking_response(self, response: &DeepLinkingResponse) -> Response {
        let body = format!(
            "<main>\n<form method=\"post\" action=\"{}\">\n\
             <input type=\"hidden\" name=\"{RESPONSE_PARAMETER}\" value=\"{}\">\n\
             <button class=\"provatia-button\" data-variant=\"primary\">{}</button>\n</form>\n</main>\n\
             <script src=\"{}\"></script>",
            escape(response.return_url.as_str()),
            escape(&response.jwt),
            self.text(Text::Return),
            escape(self.urls.submit_script.as_str())
        );
        let policy = format!(
            "default-src 'none'; script-src 'self'; style-src 'self'; base-uri 'none'; form-action {}",
            response.return_url.origin().ascii_serialization()
        );
        self.styled(self.text(Text::Returning), &body, &policy)
    }

    /// The page with which a login initiation keeps the login's state in the
    /// learning platform's postMessage storage, `storage`, and then sends the
    /// browser to `authentication_request`: the tool's script stores it with
    /// `lti.put_data` (LTI OIDC Login with LTI Client Side postMessages,
    /// section 2.3), and goes on without when the storage does not answer.
    pub(crate) fn storing_state(
        self,
        storage: &PlatformStorage<'_>,
        authentication_request: &Url,
    ) -> Response {
        let body = format!(
            "<div id=\"platform-storage\" hidden{} data-value=\"{}\" data-next=\"{}\"></div>\n\
             <script src=\"{}\"></script>",
            storage_attributes(storage),
            escape(storage.state),
            escape(authentication_request.as_str()),
            escape(self.urls.platform_storage_script.as_str())
        );
        let policy = "default-src 'none'; script-src 'self'; style-src 'self'; base-uri 'none'; \
                      form-action 'none'";
        self.styled(self.text(Text::Launching), &body, policy)
    }

    /// The page with which a launch whose login's state was kept in the
    /// learning platform's postMessage storage, `storage`, reads it back with
    /// `lti.get_data` (section 2.7.2) and posts `response` to the launch
    /// endpoint again with the state read, which the tool compares (section
    /// 2.7.3); or shows the refusal when the storage does not hold it.
    pub(crate) fn reading_state(
        self,
        storage: &PlatformStorage<'_>,
        response: &AuthenticationResponse,
    ) -> Response {
        let title = self.text(Step::Launch.title());
        let mut fields = String::new();
        let posted = [
            ("state", Some(&response.state)),
            ("id_token", response.id_token.as_ref()),
            ("error", response.error.as_ref()),
            ("error_description", response.error_description.as_ref()),
        ];
        for (name, value) in posted {
            if let Some(value) = value {
                writeln!(
                    fields,
                    "<input type=\"hidden\" name=\"{name}\" value=\"{}\">",
                    escape(value)
                )
                .expect("writing to a string succeeds");
            }
        }
        let body = format!(
            "<main>\n<div id=\"refusal\" role=\"alert\" data-title=\"{title}\" hidden>\n<h1>{title}</h1>\n<p>{}</p>\n</div>\n\
             <form id=\"launch\" method=\"post\" action=\"{}\">\n{fields}\
             <input type=\"hidden\" name=\"{STORED_STATE_FIELD}\">\n</form>\n</main>\n\
             <div id=\"platform-storage\" hidden{}></div>\n<script src=\"{}\"></script>",
            self.text(Text::NotKeptHere),
            escape(self.urls.launch.as_str()),
            storage_attributes(storage),
            escape(self.urls.platform_storage_script.as_str())
        );
        let policy = "default-src 'none'; script-src 'self'; style-src 'self'; base-uri 'none'; \
                      form-action 'self'";
        self.styled(self.text(Text::Launching), &body, policy)
    }

    /// What `text` says in the pages' language, which holds no markup.
    fn text(self, text: Text) -> &'static str {
        text.in_locale(self.locale)
    }

    /// Appends to `body` a paragraph that says `text`.
    fn paragraph(self, body: &mut String, text: Text) {
        writeln!(body, "<p>{}</p>", self.text(text)).expect("writing to a string succeeds");
    }

    /// What a learner sees after an attempt of `delivery`.
    fn review(self, delivery: &Delivery) -> &'static str {
        REVIEW_POLICIES
            .iter()
            .find(|(policy, _)| *policy == delivery.review_policy)
            .map_or_else(
                || delivery.review_policy.as_str(),
                |(_, label)| self.text(*label),
            )
    }

    /// What tells `delivery` from another of the same test, whose title both
    /// have.
    fn description(self, delivery: &Delivery) -> String {
        format!(
            "{}: {}. {}",
            self.text(Text::SeenAfterAttempt),
            self.review(delivery),
            self.created(delivery.created_at)
        )
    }

    /// When something was created, to the minute, since two of one title may
    /// be of one day.
    fn created(self, time: OffsetDateTime) -> String {
        format!(
            "{}: {} {:02}:{:02} UTC.",
            self.text(Text::Created),
            time.date(),
            time.hour(),
            time.minute()
        )
    }

    /// Appends to `body` a link, with `label`, to the page of `list` after
    /// `next`, when there is one, keeping the picker's search.
    fn more(
        self,
        body: &mut String,
        picker: &Picker<'_>,
        (list, label): (&str, Text),
        next: Option<&Cursor>,
    ) {
        let Some(next) = next else {
            return;
        };
        let mut url = picker.action.clone();
        {
            let mut query = url.query_pairs_mut();
            query.append_pair(list, next.as_str());
            if let Some(title) = picker.title {
                query.append_pair("title", title);
            }
        }
        writeln!(
            body,
            "<a class=\"provatia-button\" href=\"{}\">{}</a>",
            escape(url.as_str()),
            self.text(label)
        )
        .expect("writing to a string succeeds");
    }

    /// Appends to `body` the field of a link's attempt limit, with the element
    /// identifier `id`: a whole number of 1 or more, or empty for no limit.
    fn attempt_limit(self, body: &mut String, id: &str) {
        write!(
            body,
            "<div class=\"provatia-field\">\n\
             <label class=\"provatia-field-label\" for=\"{id}\">{}</label>\n\
             <input class=\"provatia-field-control\" id=\"{id}\" name=\"attempt_limit\" \
             type=\"number\" min=\"1\" step=\"1\">\n</div>\n",
            self.text(Text::AttemptLimitOrNone)
        )
        .expect("writing to a string succeeds");
    }

    /// The page with `title` and `body`, styled by the player's tokens and the
    /// tool's stylesheet, under the content security policy `policy`, and not
    /// stored.
    fn styled(self, title: &str, body: &str, policy: &str) -> Response {
        served(self.page(title, &self.stylesheets(), body), policy)
    }

    /// The links to the player's tokens and to the tool's stylesheet.
    fn stylesheets(self) -> String {
        format!(
            "<link rel=\"stylesheet\" href=\"{}\">\n<link rel=\"stylesheet\" href=\"{}\">\n",
            escape(self.urls.tokens_stylesheet.as_str()),
            escape(self.urls.pages_stylesheet.as_str())
        )
    }

    /// A page with `title`, and `head` and `body`, which are HTML.
    fn page(self, title: &str, head: &str, body: &str) -> String {
        format!(
            concat!(
                "<!DOCTYPE html>\n<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n",
                "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n",
                "<title>{}</title>\n{}</head>\n<body>\n{}\n</body>\n</html>\n",
            ),
            self.locale.tag(),
            escape(title),
            head,
            body
        )
    }
}

/// The attributes, each after a space, from which the tool's script reads
/// where `storage` keeps a login's state.
fn storage_attributes(storage: &PlatformStorage<'_>) -> String {
    format!(
        " data-target=\"{}\" data-origin=\"{}\" data-key=\"{}{}\"",
        escape(storage.target),
        escape(storage.origin),
        STORAGE_KEY_PREFIX,
        escape(storage.state)
    )
}

/// The response that serves `page`, which no browser stores, under the content
/// security policy `policy`, and a referrer policy that tells a learning
/// platform the tool's origin and no address: a browser leaves the origin out
/// of a form posted there under the stricter one of the tool's other
/// responses.
fn served(page: String, policy: &str) -> Response {
    let policy =
        HeaderValue::from_str(policy).expect("the policy is ASCII: an origin serialises so");
    let headers = [
        (header::CONTENT_SECURITY_POLICY, policy),
        (
            header::REFERRER_POLICY,
            HeaderValue::from_static("strict-origin"),
        ),
        (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
    ];
    (headers, Html(page)).into_response()
}

/// Appends to `body` a radio button named `name` choosing `value`, labelled
/// with `title`, a delivery's or a test's, with the description that stands
/// under it, and whether it may be chosen.
fn choice(
    body: &mut String,
    (name, value): (&str, &str),
    title: &str,
    (description, may_be_chosen): (&str, bool),
) {
    let value = escape(value);
    let state = if may_be_chosen {
        "required"
    } else {
        "disabled"
    };
    writeln!(
        body,
        "<label class=\"choice\"><input class=\"provatia-check\" type=\"radio\" name=\"{name}\" value=\"{value}\" {state} \
         aria-describedby=\"about-{value}\"> <span lang=\"\">{}</span></label>\n\
         <p class=\"provatia-field-description\" id=\"about-{value}\">{description}</p>",
        escape(title)
    )
    .expect("writing to a string succeeds");
}

/// `text` with the characters that end an attribute value or begin markup
/// written as character references.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use axum::body::to_bytes;
    use provatia_lti_tool_testing::served_delivery;
    use provatia_service_testing::LogCapture;
    use serde_json::json;

    use super::*;

    /// The texts of the elements `element` of `page`, in order.
    fn texts(page: &str, element: &str) -> Vec<String> {
        let (opening, closing) = (format!("<{element}"), format!("</{element}>"));
        page.split(&opening)
            .skip(1)
            .filter_map(|rest| rest.split_once(&closing)?.0.split_once('>'))
            .map(|(_, text)| text.trim().to_owned())
            .collect()
    }

    /// The paragraphs, and the buttons, that a learner reads in `locale` who
    /// has completed `taken` attempts, may complete `left` more, if there is
    /// a limit, and is asked as `choice` says, of a delivery in a state and
    /// with a review policy.
    async fn read(
        locale: Locale,
        (state, review_policy): (&str, &str),
        (taken, left): (u32, Option<u32>),
        choice: Option<(&str, Option<Text>)>,
    ) -> (Vec<String>, Vec<String>) {
        let mut delivery = served_delivery("dlv_1");
        delivery["title"] = json!("Planets <b>& moons</b>");
        delivery["state"] = json!(state);
        delivery["review_policy"] = json!(review_policy);
        let standing = Standing {
            delivery: serde_json::from_value(delivery).expect("a delivery"),
            taken,
            left,
        };
        let urls = PublicUrls::under(&Url::parse("https://lti.example/").expect("a URL"));
        let pages = Pages {
            urls: &urls,
            locale,
            way_back: None,
        };
        let page = pages.standing(&standing, choice);
        let page = to_bytes(page.into_body(), usize::MAX).await;
        let page = String::from_utf8(page.expect("the page").to_vec()).expect("a page of text");
        assert_eq!(
            texts(&page, "h1"),
            ["Planets &lt;b&gt;&amp; moons&lt;/b&gt;"]
        );
        let form = "<form method=\"post\" action=\"https://lti.example/launch/0f\">";
        assert_eq!(page.contains(form), choice.is_some(), "{page}");
        (texts(&page, "p"), texts(&page, "button"))
    }

    /// lti/launches#Page on a shared computer
    #[test]
    fn a_page_is_not_stored() {
        let page = served(String::new(), STATIC_POLICY);
        assert_eq!(page.headers()[header::CACHE_CONTROL], "no-store");
    }

    /// lti/operations#Database without a free connection
    #[test]
    fn a_failure_is_a_warning_where_the_database_is_unavailable_and_an_error_elsewhere() {
        let logs = LogCapture::start();
        let urls = PublicUrls::under(&Url::parse("https://lti.example/").expect("a URL"));
        let pages = Pages::new(&urls, &HeaderMap::new());
        let context = "a failure of this test";
        for error in [sqlx::Error::PoolTimedOut, sqlx::Error::RowNotFound] {
            pages.failure(Step::Launch, context, &error);
        }
        let told = logs.records(|record| record["message"] == context);
        let levels: Vec<_> = told.iter().map(|record| &record["level"]).collect();
        assert_eq!(levels, ["warning", "error"], "{told:?}");
    }

    fn owned(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|&text| text.to_owned()).collect()
    }

    /// lti/launches#Answers not shown
    /// lti/launches#Score to be replaced
    /// lti/launches#Latest attempt not yet marked
    #[tokio::test]
    async fn a_learner_with_an_attempt_left_reads_how_they_stand_and_chooses() {
        let hidden = ("open", "none");
        for (locale, delivery, attempts, score, paragraphs, buttons) in [
            (
                Locale::English,
                hidden,
                (1, Some(2)),
                None,
                &["You have completed this once. You may take it 2 more times."][..],
                &["Take it again"][..],
            ),
            (
                Locale::Indonesian,
                hidden,
                (1, Some(2)),
                None,
                &[
                    "Anda sudah mengerjakan ini sekali. Anda masih boleh mengerjakannya 2 kali lagi.",
                ],
                &["Kerjakan lagi"],
            ),
            (
                Locale::English,
                ("open", "responses"),
                (2, Some(1)),
                Some(Text::ScoreReplaced),
                &[
                    "You have completed this 2 times. You may take it once more.",
                    "If you take it again, the new score replaces the one in the gradebook, even if it is lower.",
                ],
                &["See your answers", "Take it again"],
            ),
            (
                Locale::Indonesian,
                ("open", "responses"),
                (2, Some(1)),
                Some(Text::ScoreReplaced),
                &[
                    "Anda sudah mengerjakan ini 2 kali. Anda masih boleh mengerjakannya sekali lagi.",
                    "Jika Anda mengerjakan lagi, skor yang baru menggantikan skor di buku nilai, walaupun lebih rendah.",
                ],
                &["Lihat jawaban Anda", "Kerjakan lagi"],
            ),
            (
                Locale::Indonesian,
                ("open", "responses_and_solutions"),
                (2, Some(1)),
                Some(Text::ScoreAwaited),
                &[
                    "Anda sudah mengerjakan ini 2 kali. Anda masih boleh mengerjakannya sekali lagi.",
                    "Jawaban Anda masih dinilai. Jika Anda mengerjakan lagi, hanya skor yang baru yang masuk ke buku nilai.",
                ],
                &["Lihat jawaban Anda", "Kerjakan lagi"],
            ),
            (
                Locale::English,
                ("open", "responses"),
                (1, None),
                None,
                &["You have completed this once."],
                &["See your answers", "Take it again"],
            ),
        ] {
            assert_eq!(
                read(locale, delivery, attempts, Some(("0f", score))).await,
                (owned(paragraphs), owned(buttons))
            );
        }
    }

    /// lti/launches#Nothing left and nothing to see
    /// lti/launches#Assessment closed after an attempt
    #[tokio::test]
    async fn a_learner_with_nothing_left_and_nothing_to_see_reads_why() {
        for (locale, state, attempts, paragraph) in [
            (
                Locale::English,
                "open",
                (3, Some(0)),
                "You have completed this 3 times. No attempt is left.",
            ),
            (
                Locale::Indonesian,
                "open",
                (3, Some(0)),
                "Anda sudah mengerjakan ini 3 kali. Kesempatan Anda sudah habis.",
            ),
            (
                Locale::English,
                "closed",
                (1, None),
                "You have completed this once. The assessment is closed.",
            ),
            (
                Locale::Indonesian,
                "closed",
                (1, Some(1)),
                "Anda sudah mengerjakan ini sekali. Asesmen ini sudah ditutup.",
            ),
        ] {
            assert_eq!(
                read(locale, (state, "none"), attempts, None).await,
                (owned(&[paragraph]), Vec::new())
            );
        }
    }
}
