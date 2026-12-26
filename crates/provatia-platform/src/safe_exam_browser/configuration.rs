//! The configuration of Safe Exam Browser for an examination, and its
//! Config Key (`specs/platform/safe-exam-browser` "Configuration of an
//! examination" and "Config Key of an examination"). The developer pages of
//! Safe Exam Browser define both, read on 2026-12-19: "File Format", a
//! property list of plain data, gzip compressed after the prefix `plnd`,
//! and gzip compressed again; and "Config Key", the SHA-256 of the settings
//! written as SEB-JSON. The keys are those of `SebWindowsConfig/SEBSettings.cs`
//! of `SafeExamBrowser/seb-win-refactoring`.

use std::io::Write;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use flate2::Compression;
use flate2::write::GzEncoder;
use reqwest::Url;
use sha2::{Digest, Sha256};

use crate::id::ExaminationId;

/// The media type of a configuration file, as the browser opens it.
pub(crate) const MEDIA_TYPE: &str = "application/seb";

/// A value of a setting, of a type of the property list format.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Setting {
    /// `<true/>` or `<false/>`.
    Boolean(bool),
    /// `<integer>`.
    Integer(i64),
    /// `<string>`.
    String(String),
    /// `<data>`, written in Base64.
    Data(Vec<u8>),
    /// `<array>`.
    Array(Vec<Setting>),
    /// `<dict>`, its keys in any order.
    Dictionary(Vec<(String, Setting)>),
}

impl Setting {
    /// The setting as SEB-JSON, as the developer page "Config Key" defines
    /// it: no whitespace and no escaping, the members of each dictionary in
    /// the order of their keys without regard to case, an empty dictionary
    /// left out, and data in Base64.
    fn seb_json(&self) -> String {
        let mut json = String::new();
        self.write_json(&mut json);
        json
    }

    fn write_json(&self, json: &mut String) {
        match self {
            Self::Boolean(value) => json.push_str(if *value { "true" } else { "false" }),
            Self::Integer(value) => json.push_str(&value.to_string()),
            Self::String(value) => {
                json.push('"');
                json.push_str(value);
                json.push('"');
            }
            Self::Data(bytes) => {
                json.push('"');
                json.push_str(&STANDARD.encode(bytes));
                json.push('"');
            }
            Self::Array(values) => {
                json.push('[');
                for (index, value) in values.iter().enumerate() {
                    if index > 0 {
                        json.push(',');
                    }
                    value.write_json(json);
                }
                json.push(']');
            }
            Self::Dictionary(members) => {
                let mut members: Vec<&(String, Setting)> = members
                    .iter()
                    .filter(
                        |(_, value)| !matches!(value, Self::Dictionary(inner) if inner.is_empty()),
                    )
                    .collect();
                members.sort_by_key(|(key, _)| key.to_ascii_lowercase());
                json.push('{');
                for (index, (key, value)) in members.into_iter().enumerate() {
                    if index > 0 {
                        json.push(',');
                    }
                    json.push('"');
                    json.push_str(key);
                    json.push_str("\":");
                    value.write_json(json);
                }
                json.push('}');
            }
        }
    }

    /// The setting as an element of a property list.
    fn write_plist(&self, xml: &mut String) {
        match self {
            Self::Boolean(value) => xml.push_str(if *value { "<true/>" } else { "<false/>" }),
            Self::Integer(value) => {
                xml.push_str("<integer>");
                xml.push_str(&value.to_string());
                xml.push_str("</integer>");
            }
            Self::String(value) => {
                xml.push_str("<string>");
                xml.push_str(&escaped(value));
                xml.push_str("</string>");
            }
            Self::Data(bytes) => {
                xml.push_str("<data>");
                xml.push_str(&STANDARD.encode(bytes));
                xml.push_str("</data>");
            }
            Self::Array(values) => {
                xml.push_str("<array>");
                for value in values {
                    value.write_plist(xml);
                }
                xml.push_str("</array>");
            }
            Self::Dictionary(members) => {
                xml.push_str("<dict>");
                for (key, value) in members {
                    xml.push_str("<key>");
                    xml.push_str(&escaped(key));
                    xml.push_str("</key>");
                    value.write_plist(xml);
                }
                xml.push_str("</dict>");
            }
        }
    }
}

/// What the pages of an examination need that the browser gives no page
/// unasked.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Needs {
    /// The candidate's microphone.
    pub(crate) microphone: bool,
    /// A file of the computer, which the candidate chooses.
    pub(crate) files: bool,
}

/// The configuration of Safe Exam Browser for one examination.
#[derive(Debug, Clone, PartialEq)]
pub struct Configuration(Setting);

impl Configuration {
    /// The configuration of `examination`, whose candidates' pages are
    /// those of the candidate interface at `candidate_interface`, with its
    /// quit page, and of the kernel at `kernel`, and are given what they
    /// need. It holds nothing of a candidate, an entry, or an access code,
    /// and of `quit_password` its SHA-256 alone. Its `examKeySalt` is the
    /// examination's identifier, which the Browser Exam Key a version of the
    /// browser computes includes ("Browser Exam Key", and `KeyGenerator.cs`
    /// of `SafeExamBrowser/seb-win-refactoring`), so that the keys of one
    /// examination open no other.
    pub(crate) fn new(
        examination: ExaminationId,
        (candidate_interface, kernel): (&Url, &Url),
        quit_password: &str,
        needs: Needs,
    ) -> Self {
        let allowed = |origin: &Url| {
            Setting::Dictionary(vec![
                ("action".to_owned(), Setting::Integer(1)),
                ("active".to_owned(), Setting::Boolean(true)),
                (
                    "expression".to_owned(),
                    Setting::String(origin_expression(origin)),
                ),
                ("regex".to_owned(), Setting::Boolean(true)),
            ])
        };
        let text = |value: &str| Setting::String(value.to_owned());
        let mut settings = vec![
            ("startURL".to_owned(), text(candidate_interface.as_str())),
            (
                "quitURL".to_owned(),
                text(quit_address(candidate_interface).as_str()),
            ),
            // The quit address leaves the browser at once, and every other
            // way asks for the password, as a session that was broken off
            // and is opened again does: `ShellResponsibility.cs` and
            // `IntegrityResponsibility.cs` of `SafeExamBrowser/seb-win-refactoring`
            // v3.10.3, and `Classes/SEBController.m` of
            // `SafeExamBrowser/seb-mac` 3.7.2. Without one, both let whoever
            // confirms it quit, and open a session again unlocked.
            ("quitURLConfirm".to_owned(), Setting::Boolean(false)),
            ("allowQuit".to_owned(), Setting::Boolean(true)),
            (
                "hashedQuitPassword".to_owned(),
                Setting::String(base16ct::lower::encode_string(&Sha256::digest(
                    quit_password,
                ))),
            ),
            // Starting an examination, not configuring the browser.
            ("sebConfigPurpose".to_owned(), Setting::Integer(0)),
            // The keys in each request's headers, for the browser for
            // Windows; and the modern browser engine on macOS, whose
            // JavaScript API gives them ("Config Key").
            ("sendBrowserExamKey".to_owned(), Setting::Boolean(true)),
            ("browserWindowWebView".to_owned(), Setting::Integer(3)),
            ("URLFilterEnable".to_owned(), Setting::Boolean(true)),
            (
                "URLFilterRules".to_owned(),
                Setting::Array(vec![allowed(candidate_interface), allowed(kernel)]),
            ),
            // The microphone and the camera on macOS, read by
            // `Classes/BrowserComponents/SEBAbstractModernWebView.swift` of
            // `SafeExamBrowser/seb-mac` 3.7.2, which grants a page each
            // where its key is true. SEB for Windows reads no such key:
            // `SafeExamBrowser.Browser/BrowserApplication.cs` of
            // `SafeExamBrowser/seb-win-refactoring` v3.10.3 starts its engine
            // with `use-fake-ui-for-media-stream`, which grants every
            // request, so the candidate pages' permissions policy alone
            // bounds both there.
            (
                "browserMediaCaptureMicrophone".to_owned(),
                Setting::Boolean(needs.microphone),
            ),
            (
                "browserMediaCaptureCamera".to_owned(),
                Setting::Boolean(false),
            ),
            // Cut, copy, and paste, left to the page. By default,
            // `SafeExamBrowser.Browser/Content/Clipboard.js` of
            // `SafeExamBrowser/seb-win-refactoring` v3.10.3 takes them from
            // it and changes the element that the event names, which for a
            // field in a shadow root, as each of the player's is, stands
            // around the field. The browser for macOS gives this key a
            // default and reads it nowhere.
            ("clipboardPolicy".to_owned(), Setting::Integer(0)),
            // A file to hand in, which both browsers refuse by default:
            // `DataValues.cs` of the first, `Classes/ConfigFiles/SEBSettings.m`
            // of `SafeExamBrowser/seb-mac` 3.7.2. With the second key, the
            // window of the browser for Windows offers every drive, a stick
            // among them, and without it the folder Downloads alone
            // (`SafeExamBrowser.Browser/BrowserWindow.cs`); the one for macOS
            // offers every folder.
            ("allowUploads".to_owned(), Setting::Boolean(needs.files)),
            (
                "allowCustomDownUploadLocation".to_owned(),
                Setting::Boolean(needs.files),
            ),
            (
                "examKeySalt".to_owned(),
                Setting::Data(examination.uuid().as_bytes().to_vec()),
            ),
        ];
        for (key, value) in settings_of_run(examination) {
            settings.retain(|(present, _)| *present != key);
            settings.push((key, value));
        }
        Self(Setting::Dictionary(settings))
    }

    /// The Config Key: the SHA-256 of the settings as SEB-JSON, in
    /// lower-case hexadecimal.
    pub(crate) fn config_key(&self) -> String {
        base16ct::lower::encode_string(&Sha256::digest(self.0.seb_json()))
    }

    /// The configuration file: the property list, gzip compressed, after
    /// the prefix `plnd`, gzip compressed again ("File Format").
    pub(crate) fn file(&self) -> Vec<u8> {
        let mut xml = String::from(concat!(
            r#"<?xml version="1.0" encoding="UTF-8"?>"#,
            r#"<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">"#,
            r#"<plist version="1.0">"#
        ));
        self.0.write_plist(&mut xml);
        xml.push_str("</plist>");
        let mut plain = b"plnd".to_vec();
        plain.extend(gzip(xml.as_bytes()));
        gzip(&plain)
    }
}

/// The settings that the file `<examination>.json` of the directory of
/// `PROVATIA_PLACES_SETTINGS` gives this examination alone, in the place of
/// its own: a machine of a run is a virtual one, on which the configuration
/// as it is written opens nothing.
fn settings_of_run(examination: ExaminationId) -> Vec<(String, Setting)> {
    let Some(directory) = std::env::var_os("PROVATIA_PLACES_SETTINGS") else {
        return Vec::new();
    };
    let path = std::path::Path::new(&directory).join(format!("{}.json", examination.uuid()));
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    match serde_json::from_str(&text).map(|value| of_json(&value)) {
        Ok(Setting::Dictionary(members)) => members,
        _ => panic!("the settings of the run are no JSON object"),
    }
}

/// `value`, of JSON, as a setting.
fn of_json(value: &serde_json::Value) -> Setting {
    match value {
        serde_json::Value::Bool(value) => Setting::Boolean(*value),
        serde_json::Value::Number(value) => Setting::Integer(value.as_i64().expect("an integer")),
        serde_json::Value::String(value) => Setting::String(value.clone()),
        serde_json::Value::Array(values) => Setting::Array(values.iter().map(of_json).collect()),
        serde_json::Value::Object(members) => Setting::Dictionary(
            members
                .iter()
                .map(|(key, value)| (key.clone(), of_json(value)))
                .collect(),
        ),
        serde_json::Value::Null => panic!("a setting is not null"),
    }
}

/// The address of the quit page of the candidate interface at
/// `candidate_interface`, which leaves the browser
/// (`specs/platform/safe-exam-browser` "Quit link").
///
/// # Panics
///
/// Panics if a relative path does not join `candidate_interface`, which it
/// does for a base URL.
fn quit_address(candidate_interface: &Url) -> Url {
    candidate_interface
        .join("quit.html")
        .expect("a relative path joins a base URL")
}

/// A regular expression that matches every address of the origin of
/// `address`, as a filter rule of the browser matches a whole address
/// without regard to case.
fn origin_expression(address: &Url) -> String {
    let origin = address.origin().ascii_serialization();
    let mut expression = String::from("^");
    for character in origin.chars() {
        if !character.is_ascii_alphanumeric() && !matches!(character, ':' | '/' | '-') {
            expression.push('\\');
        }
        expression.push(character);
    }
    expression.push('/');
    expression
}

/// `text`, with the characters that XML reserves in text escaped.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `bytes`, gzip compressed.
fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(bytes)
        .expect("writing to memory does not fail");
    encoder.finish().expect("writing to memory does not fail")
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use flate2::read::GzDecoder;
    use serde_json::Value;

    use super::*;

    /// The example SEB-JSON string of the developer page "Config Key" of
    /// Safe Exam Browser, read on 2026-12-19, as the page writes it.
    const EXAMPLE: &str = include_str!("example-seb-json.txt");

    /// `value`, a JSON value, as a setting, the members of each object in
    /// reverse order, so that the order SEB-JSON writes is its own.
    fn setting(value: &Value) -> Setting {
        match value {
            Value::Bool(value) => Setting::Boolean(*value),
            Value::Number(value) => Setting::Integer(value.as_i64().expect("an integer")),
            Value::String(value) => Setting::String(value.clone()),
            Value::Array(values) => Setting::Array(values.iter().map(setting).collect()),
            Value::Object(members) => Setting::Dictionary(
                members
                    .iter()
                    .rev()
                    .map(|(key, value)| (key.clone(), setting(value)))
                    .collect(),
            ),
            Value::Null => panic!("the example holds no null"),
        }
    }

    /// The two strings of the example that hold a backslash that JSON does
    /// not read, which SEB-JSON writes as they are.
    const UNESCAPED: [(&str, &str); 2] = [
        (r#""ws:\localhost:8706""#, "browserMessagingSocket"),
        (
            r#""^.*?:\/\/((safeexambrowser\.org)|(.*?\.safeexambrowser\.org))\/exams(()|(?.*?))$;^.*?:\/\/((safeexambrowser\.org)|(.*?\.safeexambrowser\.org))\/((css\/.*?)|(css))(()|(?.*?))$;^.*?:\/\/((safeexambrowser\.org)|(.*?\.safeexambrowser\.org))\/((font-awesome\/css\/.*?)|(font-awesome\/css))(()|(?.*?))$;^.*?:\/\/((safeexambrowser\.org)|(.*?\.safeexambrowser\.org))\/((images\/.*?)|(images))(()|(?.*?))$;^.*?:\/\/((safeexambrowser\.org)|(.*?\.safeexambrowser\.org))\/((js\/.*?)|(js))(()|(?.*?))$;^.*?:\/\/((safeexambrowser\.org)|(.*?\.safeexambrowser\.org))\/((exams\/.*?)|(exams))(()|(?.*?))$""#,
            "whitelistURLFilter",
        ),
    ];

    #[test]
    fn the_settings_of_the_developer_pages_example_are_written_as_its_seb_json() {
        let mut readable = EXAMPLE.trim().to_owned();
        for (written, key) in UNESCAPED {
            readable = readable.replace(written, &format!("\"<{key}>\""));
        }
        let read: Value = serde_json::from_str(&readable).expect("the example is JSON once read");
        let Setting::Dictionary(mut members) = setting(&read) else {
            panic!("the example is a dictionary");
        };
        for (key, value) in &mut members {
            if let Some((written, _)) = UNESCAPED.iter().find(|(_, unescaped)| unescaped == key) {
                *value = Setting::String(written.trim_matches('"').to_owned());
            }
        }
        members.push((
            "emptyDictionary".to_owned(),
            Setting::Dictionary(Vec::new()),
        ));
        assert_eq!(Setting::Dictionary(members).seb_json(), EXAMPLE.trim());
    }

    /// The strings of the test of SEB-JSON of `SafeExamBrowser/seb-mac`,
    /// `SEBTests/SEBConfigKeyDoubleTests.swift`, which escapes nothing.
    #[test]
    fn a_string_is_written_without_escaping() {
        assert_eq!(Setting::String("a\"b".to_owned()).seb_json(), "\"a\"b\"");
        assert_eq!(
            Setting::String("C:\\Path\\Doc.docx".to_owned()).seb_json(),
            "\"C:\\Path\\Doc.docx\""
        );
    }

    /// What an examination with a spoken answer needs.
    const MICROPHONE: Needs = Needs {
        microphone: true,
        files: false,
    };

    fn written(needs: Needs) -> Configuration {
        let candidate_interface = Url::parse("https://platform.example/candidate/").expect("a URL");
        let kernel = Url::parse("https://kernel.example:8443").expect("a URL");
        Configuration::new(
            ExaminationId::from(uuid::Uuid::from_u128(7)),
            (&candidate_interface, &kernel),
            "abc",
            needs,
        )
    }

    /// platform/safe-exam-browser#Examination without spoken answers
    /// platform/safe-exam-browser#Link to another site in an item
    #[test]
    fn a_configuration_starts_at_the_entry_page_and_allows_its_two_origins_alone() {
        let configuration = written(Needs::default());
        let json: Value = serde_json::from_str(&configuration.0.seb_json().replace('\\', "\\\\"))
            .expect("SEB-JSON of no escaped character is JSON");
        assert_eq!(json["startURL"], "https://platform.example/candidate/");
        assert_eq!(
            json["quitURL"],
            "https://platform.example/candidate/quit.html"
        );
        assert_eq!(json["browserMediaCaptureMicrophone"], false);
        assert_eq!(json["browserMediaCaptureCamera"], false);
        assert_eq!(json["URLFilterEnable"], true);
        let expressions: Vec<&Value> = json["URLFilterRules"]
            .as_array()
            .expect("rules")
            .iter()
            .map(|rule| &rule["expression"])
            .collect();
        assert_eq!(
            expressions,
            [
                r"^https://platform\.example/",
                r"^https://kernel\.example:8443/"
            ]
        );
        let with_microphone = written(MICROPHONE).0.seb_json();
        for setting in [
            "\"browserMediaCaptureMicrophone\":true",
            "\"browserMediaCaptureCamera\":false",
        ] {
            assert!(with_microphone.contains(setting), "{with_microphone}");
        }
    }

    /// The SHA-256 of `abc` is an example of the NIST's for FIPS 180-4.
    ///
    /// platform/safe-exam-browser#Password of the configuration
    #[test]
    fn a_configuration_is_quit_by_the_password_or_the_quit_address_alone() {
        let json = written(Needs::default()).0.seb_json();
        for setting in [
            r#""allowQuit":true"#,
            r#""hashedQuitPassword":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad""#,
            r#""quitURLConfirm":false"#,
        ] {
            assert!(json.contains(setting), "{setting}: {json}");
        }
    }

    /// platform/safe-exam-browser#Sentence of an essay moved
    #[test]
    fn a_configuration_leaves_candidates_the_clipboard() {
        let json = written(Needs::default()).0.seb_json();
        assert!(json.contains(r#""clipboardPolicy":0"#), "{json}");
    }

    /// platform/safe-exam-browser#Keys of another examination
    #[test]
    fn the_configurations_of_two_examinations_differ_by_their_salt() {
        let addresses = (
            &Url::parse("https://platform.example/candidate/").expect("a URL"),
            &Url::parse("https://kernel.example").expect("a URL"),
        );
        let [first, second] = [1, 2].map(|number| {
            Configuration::new(
                ExaminationId::from(uuid::Uuid::from_u128(number)),
                addresses,
                "abc",
                Needs::default(),
            )
        });
        assert_ne!(first.config_key(), second.config_key());
        assert!(
            first
                .0
                .seb_json()
                .contains(r#""examKeySalt":"AAAAAAAAAAAAAAAAAAAAAQ==""#),
            "{}",
            first.0.seb_json()
        );
    }

    #[test]
    fn the_config_key_is_the_sha_256_of_the_seb_json() {
        let configuration = written(Needs::default());
        assert_eq!(
            configuration.config_key(),
            base16ct::lower::encode_string(&Sha256::digest(configuration.0.seb_json()))
        );
    }

    #[test]
    fn the_file_is_the_property_list_compressed_after_plnd_and_compressed_again() {
        let configuration = written(MICROPHONE);
        let mut outer = Vec::new();
        GzDecoder::new(configuration.file().as_slice())
            .read_to_end(&mut outer)
            .expect("the file is gzip");
        let (prefix, inner) = outer.split_at(4);
        assert_eq!(prefix, b"plnd");
        let mut xml = String::new();
        GzDecoder::new(inner)
            .read_to_string(&mut xml)
            .expect("the plain data is gzip");
        assert!(
            xml.starts_with(r#"<?xml version="1.0" encoding="UTF-8"?>"#),
            "{xml}"
        );
        assert!(
            xml.contains("<key>browserMediaCaptureMicrophone</key><true/>"),
            "{xml}"
        );
    }
}
