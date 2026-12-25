//! A browser for tests that run without one.

use provatia_service_testing::http_client_builder;
use reqwest::header::{ACCEPT_LANGUAGE, HeaderMap, HeaderValue};
use reqwest::{Client, StatusCode, Url};

use crate::form_post::FormPost;

/// A browser that follows redirects, keeps cookies, and submits the forms that
/// the learning platform's pages post as they load, as a browser running their
/// script would.
#[derive(Debug)]
pub struct Browser {
    client: Client,
}

impl Browser {
    /// A browser with no cookies.
    ///
    /// # Panics
    ///
    /// Panics if the HTTP client cannot be built.
    #[must_use]
    pub fn new() -> Self {
        Self::preferring("en")
    }

    /// A browser with no cookies whose user prefers `languages`, an
    /// `Accept-Language`.
    ///
    /// # Panics
    ///
    /// Panics if the HTTP client cannot be built.
    #[must_use]
    pub fn preferring(languages: &'static str) -> Self {
        let languages = HeaderValue::from_static(languages);
        let client = http_client_builder()
            .cookie_store(true)
            .default_headers(HeaderMap::from_iter([(ACCEPT_LANGUAGE, languages)]))
            .build()
            .expect("the HTTP client builds");
        Self { client }
    }

    /// Opens `url`, which is on the learning platform, and goes on to wherever
    /// its redirects and the learning platform's posted forms lead.
    ///
    /// # Errors
    ///
    /// Returns an error when a request fails.
    ///
    /// # Panics
    ///
    /// Panics if a form the learning platform posts has an action that is not a
    /// URL.
    pub async fn open(&self, url: Url) -> Result<Page, reqwest::Error> {
        let platform_origin = url.origin();
        let mut page = self.page(self.client.get(url)).await?;
        while page.url.origin() == platform_origin {
            let Some(form) = FormPost::parse(&page.body) else {
                break;
            };
            page = self.submit(&Submission::from(form)).await?;
        }
        Ok(page)
    }

    /// Opens `url`, which is on the learning platform, follows its redirects to
    /// the page with which the learning platform posts a form, and returns the
    /// form without posting it.
    ///
    /// # Errors
    ///
    /// Returns an error when a request fails.
    ///
    /// # Panics
    ///
    /// Panics if the redirects lead to no page of the learning platform that
    /// posts a form, or the form's action is not a URL.
    pub async fn submission(&self, url: Url) -> Result<Submission, reqwest::Error> {
        let page = self.page(self.client.get(url)).await?;
        let form = FormPost::parse(&page.body)
            .unwrap_or_else(|| panic!("{} posts no form: {}", page.url, page.body));
        Ok(Submission::from(form))
    }

    /// Posts `submission` with this browser's cookies.
    ///
    /// # Errors
    ///
    /// Returns an error when the request fails.
    pub async fn submit(&self, submission: &Submission) -> Result<Page, reqwest::Error> {
        let request = self
            .client
            .post(submission.action.clone())
            .form(&submission.fields);
        self.page(request).await
    }

    async fn page(&self, request: reqwest::RequestBuilder) -> Result<Page, reqwest::Error> {
        let response = request.send().await?;
        Ok(Page {
            url: response.url().clone(),
            status: response.status(),
            body: response.text().await?,
        })
    }
}

impl Default for Browser {
    fn default() -> Self {
        Self::new()
    }
}

/// A form the learning platform posts through the browser.
#[derive(Debug)]
pub struct Submission {
    /// Where it is posted.
    pub action: Url,
    /// Its fields, as name and value.
    pub fields: Vec<(String, String)>,
}

impl Submission {
    /// The value of the field `name`.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, value)| value.as_str())
    }
}

impl From<FormPost> for Submission {
    fn from(form: FormPost) -> Self {
        Self {
            action: Url::parse(&form.action)
                .expect("the learning platform posts to a registered redirect URI"),
            fields: form.fields,
        }
    }
}

/// A page the browser has arrived at.
#[derive(Debug)]
pub struct Page {
    /// Where the page came from, after redirects.
    pub url: Url,
    /// The status of the last response, after redirects.
    pub status: StatusCode,
    /// The body of the last response, as text.
    pub body: String,
}
