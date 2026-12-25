//! Help with the words of a question and the captions of its videos, from
//! the files they need to what the examination lets its candidate read.

use provatia_kernel_testing::move_to_item;
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::changed_questions::change;
use crate::instance::SendChecked;
use crate::kinds_of_question::{examined, stored};
use crate::question_files::{place, store};
use crate::support::questions_of_each_kind::question;
use crate::support::{open_window, send, signed_in};

/// The start of an MP4 video, which the platform stores as it is.
pub(crate) const VIDEO: &[u8] = b"\0\0\0\x18ftypmp42\0\0\0\0mp42isom";

/// Captions.
pub(crate) const CAPTIONS: &[u8] = b"WEBVTT\n\n00:00.000 --> 00:02.000\nMars berputar.\n";

/// The supports of an explanation and of translations into Indonesian,
/// offered as options.
const EXPLAINED_AND_TRANSLATED: &str = r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><glossary-on-screen/><keyword-translation xml:lang="id"/><activate-as-option-set><glossary-on-screen/><keyword-translation/></activate-as-option-set></access-for-all-pnp>"#;

/// A question whose video has captions and in which "orbit" is explained,
/// translated, and signed, by files of the root that it is stored in.
pub(crate) fn helped((root, video): &(String, String), captions: &str) -> Value {
    let mut helped = question(
        "one_answer",
        &json!({
            "options": [{ "id": "A", "text": "A path" }, { "id": "B", "text": "A star" }],
            "right": "A",
        }),
    );
    helped["root"] = json!(root);
    helped["text"] = json!(format!(
        r#"<video src="{video}"/><p>What is an <span data-catalog-idref="orbit">orbit</span>?</p>"#
    ));
    helped["videos"] = json!([
        { "file": video, "captions": { "file": captions, "language": "id" }, "says_nothing": false },
    ]);
    helped["help"] = json!([{
        "id": "orbit",
        "explanation": "<p>The path around a star</p>",
        "translations": [
            { "language": "id", "text": "<p>Garis edar</p>" },
            { "language": "ja", "text": "<p>軌道</p>" },
        ],
        "signed": { "language": "ase", "file": video },
    }]);
    helped
}

/// platform/questions#Word explained
/// platform/questions#Directions in the candidate's language
/// platform/questions#Video with captions
#[tokio::test]
async fn help_is_given_as_the_examination_offers_it_and_captions_to_everybody() {
    for offered in [None, Some(EXPLAINED_AND_TRANSLATED)] {
        let signed_in = signed_in(&[Role::Author, Role::Administrator]).await;
        let (instance, session, _) = &signed_in;
        let video = place(&store(instance, session, "", VIDEO, "video").await);
        let query = format!("?root={}", video.0);
        let captions = place(&store(instance, session, &query, CAPTIONS, "captions").await);
        let question = helped(&video, &captions.1);
        let questions = stored(instance, session, &[question]).await;
        let held = &questions[0];
        let unchanged = (&held["id"], 1);
        let again = change(instance, session, unchanged, &held["question"], "again").await;
        assert_eq!(again.status(), StatusCode::CREATED, "{}", again.text());
        assert_eq!(again.json::<Value>()["question"], held["question"]);
        let mut members = open_window();
        if let Some(offered) = offered {
            members["offered_supports"] = json!(offered);
        }

        let (_, (_, token, attempt)) = examined(signed_in, &questions, &members).await;

        let item = move_to_item(&token, &attempt, "I1").await;
        let markup = item["markup"].as_str().expect("the markup");
        assert!(markup.contains(r#"srclang="id""#), "{markup}");
        assert!(markup.contains(r#"kind="captions""#), "{markup}");
        assert!(!markup.contains("The path around"), "{markup}");
        let cards = item["catalog_cards"].to_string();
        let given = ["The path around a star", "Garis edar", "sign-language"]
            .map(|text| cards.contains(text));
        assert_eq!(given, [offered.is_some(), offered.is_some(), false]);
    }
}

/// A passage takes help and videos as a question does.
#[tokio::test]
async fn a_passage_holds_help_and_a_video_in_which_nothing_is_said() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let (root, video) = place(&store(&instance, &session, "", VIDEO, "video").await);
    let passage = json!({
        "root": root,
        "title": "Orbits",
        "language": "en",
        "text": format!(
            r#"<video src="{video}"/><p>An <span data-catalog-idref="orbit">orbit</span>.</p>"#
        ),
        "videos": [{ "file": video, "says_nothing": true }],
        "help": [{ "id": "orbit", "explanation": "<p>A path</p>" }],
    });

    let request = (Method::POST, "/v1/passages");
    let stored = send(
        &instance,
        &session,
        request,
        Some(&passage),
        StatusCode::CREATED,
    )
    .await;

    assert_eq!(stored["passage"]["videos"], passage["videos"]);
    assert_eq!(stored["passage"]["help"], passage["help"]);
    let id = stored["id"].as_str().expect("an identifier");
    let read = instance
        .with_session(Method::GET, &format!("/v1/passages/{id}"), &session)
        .send_checked()
        .await;
    assert_eq!(read.json::<Value>()["passage"], stored["passage"]);
}
