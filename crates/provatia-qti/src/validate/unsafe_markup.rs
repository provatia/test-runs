//! Markup that would run script in the candidate's browser or take the
//! candidate's page elsewhere: an event-handler attribute and a URL with a
//! scripting scheme (interpretation INT-003 of the conformance suite), and,
//! in content kept as written, an element that runs script, opens or
//! navigates a browsing context, or changes where URLs resolve, and a URL
//! with the `data` scheme (interpretation INT-012). Reading rejects them.

use crate::diagnostics::{Diagnostic, excerpt};
use crate::read::FromText;
use crate::srcset;
use crate::xml::{Attribute, Element, Name, XLINK, XML};

/// The schemes of URLs that a browser runs as script when it follows them.
const SCRIPTING_SCHEMES: [&str; 2] = ["javascript", "vbscript"];

/// The schemes content kept as written may not use: the scripting schemes,
/// and `data`, whose URL holds the document a browser renders, script
/// included, where an attribute loads or navigates to it.
const SCHEMES_NOT_KEPT: [&str; 3] = ["javascript", "vbscript", "data"];

/// The attributes of HTML whose value is a URL a browser follows or loads.
const HTML_URL_ATTRIBUTES: [&str; 13] = [
    "action",
    "background",
    "cite",
    "codebase",
    "data",
    "formaction",
    "href",
    "icon",
    "longdesc",
    "manifest",
    "poster",
    "src",
    "usemap",
];

/// The elements that open or navigate a browsing context: each loads a
/// document of its own, or, as `form`, sends the page to one.
const BROWSING_CONTEXT_ELEMENTS: [&str; 5] = ["embed", "form", "frame", "iframe", "object"];

/// The SVG animation elements that set an attribute of another, matched in
/// any case, as [`element_rejection`] matches an element.
const ANIMATION_ELEMENTS: [&str; 2] = ["animate", "set"];

/// The attributes of an SVG animation element that give the values it sets.
const ANIMATION_VALUES: [&str; 3] = ["from", "to", "values"];

/// Whether a browser runs `url` as script when it follows it: whether its
/// scheme, with the whitespace a browser ignores around and inside it left
/// out and in any case, is `javascript` or `vbscript` (interpretation
/// INT-003 of the conformance suite). Reading content rejects such a URL.
///
/// ```
/// use provatia_qti::is_scripting_url;
///
/// assert!(is_scripting_url(" JavaScript:alert(1)"));
/// assert!(is_scripting_url("java\tscript:alert(1)"));
/// assert!(!is_scripting_url("modules/graph.js"));
/// assert!(!is_scripting_url("https://example.org/graph.js"));
/// ```
#[must_use]
pub fn is_scripting_url(url: &str) -> bool {
    has_scheme(url, &SCRIPTING_SCHEMES)
}

/// A URL that the candidate's browser may follow or load: any text except a
/// URL with a scripting scheme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Url(pub(crate) String);

impl FromText for Url {
    const EXPECTED: &'static str = "a URL whose scheme is not javascript or vbscript";

    fn from_text(text: &str) -> Option<Self> {
        (!is_scripting_url(text)).then(|| Self(text.to_owned()))
    }
}

/// A `srcset` that the candidate's browser may load from: any text in which
/// no image candidate's URL has a scripting scheme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Srcset(pub(crate) String);

impl FromText for Srcset {
    const EXPECTED: &'static str =
        "image candidates whose URLs' schemes are not javascript or vbscript";

    fn from_text(text: &str) -> Option<Self> {
        srcset::urls(text)
            .all(|url| !is_scripting_url(url))
            .then(|| Self(text.to_owned()))
    }
}

/// How the element whose attribute is checked was read.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reading {
    /// Against its declaration, which may admit attributes it does not
    /// name.
    Declared,
    /// As written, through a wildcard of the binding.
    AsWritten,
}

/// The diagnostic of `attribute`, which `element` would keep as an
/// extension attribute, when it is an event handler or a URL attribute with
/// a scripting scheme, or, in content kept as written, with the `data`
/// scheme.
pub(crate) fn rejection(
    element: &Element,
    attribute: &Attribute,
    reading: Reading,
) -> Option<Diagnostic> {
    let (schemes, expected): (&[&str], &str) = match reading {
        Reading::Declared => (&SCRIPTING_SCHEMES, Url::EXPECTED),
        Reading::AsWritten => (
            &SCHEMES_NOT_KEPT,
            "a URL whose scheme is not javascript, vbscript, or data",
        ),
    };
    let message = if is_event_handler(&attribute.name) {
        format!(
            "{} does not allow the event-handler attribute {}",
            element.qualified, attribute.qualified
        )
    } else if urls(element, attribute).any(|url| has_scheme(url, schemes)) {
        format!(
            "attribute {} of {} is \"{}\"; expected {expected}",
            attribute.qualified,
            element.qualified,
            excerpt(&attribute.value),
        )
    } else {
        return None;
    };
    Some(Diagnostic::new(attribute.position, message))
}

/// The diagnostic of `attribute` of `element`, an element read against its
/// declaration and kept as written, when it is a URL attribute with the
/// `data` scheme: [`rejection`] has checked the attribute as the
/// declaration's reading requires, and content kept as written also
/// excludes that scheme.
pub(crate) fn data_url_rejection(element: &Element, attribute: &Attribute) -> Option<Diagnostic> {
    urls(element, attribute)
        .any(|url| has_scheme(url, &["data"]))
        .then(|| {
            Diagnostic::new(
                attribute.position,
                format!(
                    "attribute {} of {} is \"{}\"; expected a URL whose scheme is not data",
                    attribute.qualified,
                    element.qualified,
                    excerpt(&attribute.value),
                ),
            )
        })
}

/// The diagnostic of `element`, kept as written, when it runs script, opens
/// or navigates a browsing context, or changes where the URLs of the page
/// resolve. Its name is matched in any case and any namespace, since the
/// namespace a renderer gives it cannot be known.
pub(crate) fn element_rejection(element: &Element) -> Option<Diagnostic> {
    let local = element.name.local.to_ascii_lowercase();
    let held = match local.as_str() {
        "script" => "no script element",
        "base" => "no base element, which changes where the URLs of the page resolve",
        "meta"
            if attribute_is(element, "http-equiv", |value| {
                value.trim().eq_ignore_ascii_case("refresh")
            }) =>
        {
            "no meta element that refreshes the page"
        }
        "link"
            if attribute_is(element, "rel", |value| {
                value
                    .split_ascii_whitespace()
                    .any(|token| token.eq_ignore_ascii_case("import"))
            }) =>
        {
            "no link element that imports a document"
        }
        _ if BROWSING_CONTEXT_ELEMENTS.contains(&local.as_str()) => {
            "no element that opens or navigates a browsing context"
        }
        _ => return None,
    };
    Some(Diagnostic::new(
        element.position,
        format!(
            "{} is not allowed: content kept as written holds {held}",
            element.qualified
        ),
    ))
}

/// Whether `element` carries the unqualified attribute `local`, in any
/// case, with a value `matches` accepts.
fn attribute_is(element: &Element, local: &str, matches: impl Fn(&str) -> bool) -> bool {
    element.attributes.iter().any(|attribute| {
        attribute.name.namespace.is_none()
            && attribute.name.local.eq_ignore_ascii_case(local)
            && matches(&attribute.value)
    })
}

/// Whether a browser would find in `url` one of `schemes`. The scheme is
/// found as the basic URL parser of the WHATWG URL Standard finds it:
/// leading and trailing C0 controls and spaces are removed, tabs and
/// newlines are removed wherever they are, and case is ignored.
fn has_scheme(url: &str, schemes: &[&str]) -> bool {
    let url: String = url
        .trim_matches(|character: char| character <= ' ')
        .chars()
        .filter(|character| !matches!(character, '\t' | '\n' | '\r'))
        .collect();
    url.split_once(':').is_some_and(|(scheme, _)| {
        schemes
            .iter()
            .any(|listed| scheme.eq_ignore_ascii_case(listed))
    })
}

/// Whether an attribute is an HTML event handler: an unqualified attribute
/// whose name begins with `on`, which is how HTML names every one.
fn is_event_handler(name: &Name) -> bool {
    name.namespace.is_none()
        && name
            .local
            .get(..2)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("on"))
}

/// The URLs a browser follows or loads from `attribute` of `element`: the
/// value of an HTML URL attribute, of `xlink:href`, and of `xml:base`,
/// against which relative URLs resolve; the URL of each candidate of a
/// `srcset`; and each value an SVG `animate` or `set` gives an `href`.
fn urls<'a>(element: &Element, attribute: &'a Attribute) -> Box<dyn Iterator<Item = &'a str> + 'a> {
    let name = &attribute.name;
    let local = name.local.to_ascii_lowercase();
    let whole = match name.namespace.as_deref() {
        None => HTML_URL_ATTRIBUTES.contains(&local.as_str()),
        Some(XLINK) => name.local == "href",
        Some(XML) => name.local == "base",
        Some(_) => false,
    };
    if whole {
        return Box::new(std::iter::once(attribute.value.as_str()));
    }
    if name.namespace.is_none() && local == "srcset" {
        return Box::new(srcset::urls(&attribute.value));
    }
    let animates_href = ANIMATION_ELEMENTS
        .iter()
        .any(|animation| element.name.local.eq_ignore_ascii_case(animation))
        && attribute_is(element, "attributeName", |value| {
            // A document binds what prefix it likes to the namespace of XLink.
            value.trim().rsplit(':').next() == Some("href")
        });
    if animates_href && name.namespace.is_none() && ANIMATION_VALUES.contains(&local.as_str()) {
        return Box::new(attribute.value.split(';'));
    }
    Box::new(std::iter::empty())
}
