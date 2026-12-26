//! An instructor's deep linking.

use provatia_test_learning_platform::{
    Browser, DeepLinkingRequest, Page, Role, Submission, TestLearningPlatform,
};
use reqwest::{StatusCode, Url};

/// An instructor's deep linking through the test learning platform, in a
/// browser of its own.
#[derive(Debug)]
pub struct DeepLinking {
    /// The browser, which carries the instructor's cookies.
    pub browser: Browser,
    /// The picker the deep linking request opened.
    pub picker: Page,
}

impl DeepLinking {
    /// Opens a deep linking request of an instructor from `platform` at the
    /// tool, and arrives at the tool's picker.
    ///
    /// # Panics
    ///
    /// Panics if a request fails, or the tool answers with no picker.
    pub async fn open(platform: &TestLearningPlatform) -> Self {
        Self::open_in(platform, None).await
    }

    /// As [`Self::open`], with the request naming the language `locale`.
    ///
    /// # Panics
    ///
    /// Panics as [`Self::open`] does.
    pub async fn open_in(platform: &TestLearningPlatform, locale: Option<&str>) -> Self {
        let browser = Browser::new();
        let request = DeepLinkingRequest {
            user: "instructor-1".to_owned(),
            role: Role::Instructor,
            locale: locale.map(str::to_owned),
            files_only: false,
        };
        let picker = browser
            .open(platform.deep_linking_url(&request))
            .await
            .expect("a picker");
        assert_eq!(picker.status, StatusCode::OK, "{}", picker.body);
        Self { browser, picker }
    }

    /// Posts `choice`, the fields of a form of the picker, and returns the
    /// tool's answer.
    ///
    /// # Panics
    ///
    /// Panics if the request fails.
    pub async fn choose(&self, choice: &[(&str, &str)]) -> Page {
        let submission = Submission {
            action: self.picker.url.clone(),
            fields: choice
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
        };
        self.browser.submit(&submission).await.expect("an answer")
    }

    /// Posts the deep linking response that `answer`, the tool's page
    /// returning it, holds to the learning platform, as the page's script
    /// does, and returns the learning platform's page.
    ///
    /// # Panics
    ///
    /// Panics if `answer` holds no deep linking response, or the request
    /// fails.
    pub async fn return_response(&self, answer: &Page) -> Page {
        let field = |name: &str| {
            answer
                .body
                .split_once(&format!("{name}=\""))
                .and_then(|(_, rest)| rest.split_once('"'))
                .map_or_else(
                    || panic!("no {name} in {}", answer.body),
                    |(value, _)| value.replace("&amp;", "&"),
                )
        };
        let submission = Submission {
            action: Url::parse(&field("action")).expect("a return URL"),
            fields: vec![("JWT".to_owned(), field("name=\"JWT\" value"))],
        };
        self.browser.submit(&submission).await.expect("a page")
    }
}
