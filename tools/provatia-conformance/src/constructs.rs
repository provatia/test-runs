//! The features that a document uses: those of which it holds a construct
//! that `conformance/feature-constructs.tsv` names, in the notation that
//! `conformance/README.md#feature-constructs` describes.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::LazyLock;

use provatia_qti::xml::Element;

use crate::QTI;
use crate::certification::Identifier;

/// The constructs of each feature that a document can use.
static CONSTRUCTS: LazyLock<BTreeMap<Identifier, Vec<&str>>> = LazyLock::new(|| {
    let rows = include_str!("../../../conformance/feature-constructs.tsv").lines();
    rows.skip(1)
        .map(|row| {
            let (feature, constructs) = row.split_once('\t').expect("a row of two columns");
            let feature = Identifier::parse(feature).expect("an identifier of the guide");
            (feature, constructs.split(", ").collect())
        })
        .collect()
});

/// Whether a document can use `feature`.
pub(crate) fn is_usable(feature: Identifier) -> bool {
    CONSTRUCTS.contains_key(&feature)
}

/// The features that the document of the root `root` uses.
pub(crate) fn features_used(root: &Element) -> BTreeSet<Identifier> {
    let mut held = HashSet::new();
    hold(root, &[":root"], &mut held);
    // A set names a support without its parameters, which are those that the
    // document assigns it, or else their defaults.
    let is_offered = ["activate-at-initialization-set", "activate-as-option-set"]
        .iter()
        .any(|set| held.contains(&format!("{set} > spoken")));
    if is_offered && !held.contains("access-for-all-pnp > spoken") {
        held.insert("reading-type=screen-reader".to_owned());
    }
    let used = CONSTRUCTS.iter();
    let used = used.filter(|(_, constructs)| constructs.iter().any(|it| held.contains(*it)));
    used.map(|(feature, _)| *feature).collect()
}

/// Adds to `held` the constructs of `element`, which stands in elements of the
/// names `path`, the outermost first, and of what it holds.
fn hold(element: &Element, path: &[&str], held: &mut HashSet<String>) {
    let name = name(element);
    let parent = path.last().unwrap_or(&"");
    held.extend([
        name.to_owned(),
        format!("{parent} > {name}"),
        format!("{parent} > *"),
    ]);
    held.extend(path.iter().map(|outer| format!("{outer} {name}")));
    if element.name.is(Some(QTI), name) && !name.starts_with("qti-") {
        held.insert("html".to_owned());
    }
    let is_interaction = |name: &&str| name.ends_with("-interaction");
    if is_interaction(&name) && !held.insert("interaction".to_owned()) {
        held.insert("interaction ~ interaction".to_owned());
    }
    let path = [path, &[name]].concat();
    let within = if path.iter().any(is_interaction) {
        "interaction "
    } else {
        ""
    };
    let is_empty = element.elements().next().is_none();
    if is_empty {
        held.insert(format!("{name}={}", element.text().trim()));
    }
    for attribute in &element.attributes {
        let (attribute, value) = (attribute.name.local.as_str(), attribute.value.trim());
        if value.is_empty() {
            continue;
        }
        held.extend([
            format!("[{attribute}]"),
            format!("{within}[{attribute}]"),
            format!("{name}[{attribute}]"),
            format!("{name}[{attribute}={value}]"),
        ]);
        if is_empty {
            held.insert(format!("{name}[{attribute}]:empty"));
        }
        match attribute {
            "class" => {
                for class in value.split_whitespace() {
                    held.insert(format!(".{class}"));
                    if class.starts_with("qti-") {
                        held.insert(format!("{within}.qti-*"));
                    }
                }
            }
            "support" if name == "qti-card" => {
                held.insert(value.to_owned());
            }
            _ if attribute.starts_with("aria-") => {
                let named = format!("[{attribute}]");
                if !CONSTRUCTS.values().flatten().any(|it| *it == named) {
                    held.insert("[aria-*]".to_owned());
                }
            }
            _ => {}
        }
    }
    // Nobody is offered what a prohibit set names, and what a vendor defines
    // is kept as written.
    if matches!(name, "prohibit-set" | "qti-custom-interaction") {
        return;
    }
    let mut before = BTreeSet::new();
    for child in element.elements() {
        let sibling = self::name(child).trim_end_matches("-ref");
        held.extend(before.iter().map(|it| format!("{name} > {it} ~ {sibling}")));
        before.insert(sibling);
        hold(child, &path, held);
    }
}

/// The name of `element`, or that of its vocabulary, where no construct names
/// an element of it.
fn name(element: &Element) -> &str {
    match element.name.namespace.as_deref() {
        Some("http://www.w3.org/1998/Math/MathML") => "mathml",
        Some("http://www.w3.org/2001/10/synthesis") => "ssml",
        Some("http://www.w3.org/2001/XInclude") => "xinclude",
        _ => &element.name.local,
    }
}

#[cfg(test)]
mod tests {
    use provatia_qti::xml;

    use super::*;
    use crate::PNP;

    /// The identifiers of the features that a document of the root `root` of
    /// `namespace` uses, holding `content`.
    fn used(namespace: &str, root: &str, content: &str) -> String {
        let text = format!(
            r#"<{root} xmlns="{namespace}" xmlns:xi="http://www.w3.org/2001/XInclude">{content}</{root}>"#
        );
        let used = features_used(&xml::parse(&text).expect("a document"));
        let used: Vec<String> = used.iter().map(Identifier::to_string).collect();
        used.join(" ")
    }

    #[test]
    fn an_item_uses_the_features_whose_constructs_it_holds() {
        let choice = "<qti-choice-interaction/>";
        for (content, features) in [
            (
                r#"<qti-response-processing template="match_correct"/>"#,
                "I-0 I-9b",
            ),
            (
                r#"<qti-response-processing template="match_correct"><qti-exit-response/></qti-response-processing>"#,
                "I-0 I-9a",
            ),
            (choice, "I-0 Q-2"),
            (&format!("{choice}<p>{choice}</p>"), "I-0 I-8 I-17 Q-2"),
            (
                r#"<p class="qti-bordered">Mars</p><qti-choice-interaction/>"#,
                "I-0 I-8 I-20 Q-2",
            ),
            (
                r#"<qti-choice-interaction><p class="qti-bordered">Mars</p></qti-choice-interaction>"#,
                "I-0 I-8 I-19 Q-2",
            ),
            (
                r#"<qti-choice-interaction data-prompt="Choose"/>"#,
                "I-0 I-19 Q-2",
            ),
            (
                r#"<qti-custom-interaction><p class="qti-bordered">Mars</p></qti-custom-interaction>"#,
                "I-0 Q-31",
            ),
            (r#"<p aria-label="Mars">M</p>"#, "I-0 I-8 A-2a"),
            (r#"<p aria-level="2">M</p>"#, "I-0 I-8 A-2b"),
            (r#"<qti-card support="calculator-on-screen"/>"#, "I-0 A-12"),
        ] {
            assert_eq!(
                used(QTI, "qti-assessment-item", content),
                features,
                "{content}"
            );
        }
    }

    #[test]
    fn a_test_uses_the_features_whose_constructs_it_holds() {
        for (part, features) in [
            ("<qti-assessment-section/>", "T-4 T-7"),
            (
                "<qti-assessment-section/><qti-assessment-section-ref/>",
                "T-4 T-7 T-12 S-9",
            ),
            (
                "<qti-assessment-section><xi:include/><qti-assessment-section/><qti-assessment-section/></qti-assessment-section>",
                "T-4 T-7 S-6 S-8",
            ),
            (
                "<qti-rubric-block><xi:include/></qti-rubric-block>",
                "T-4 T-7 T-13",
            ),
        ] {
            let part = format!("<qti-test-part>{part}</qti-test-part>");
            assert_eq!(used(QTI, "qti-assessment-test", &part), features, "{part}");
        }
        assert_eq!(used(QTI, "qti-assessment-section", ""), "S-0");
    }

    #[test]
    fn a_pnp_document_uses_the_features_of_the_supports_it_assigns_or_offers() {
        let spoken = "<spoken><reading-type>computer-read-aloud</reading-type></spoken>";
        let offered = "<activate-as-option-set><spoken/><captions/></activate-as-option-set>";
        for (content, features) in [
            ("<captions/>", "A-13a"),
            ("<prohibit-set><captions/></prohibit-set>", "A-34"),
            ("<environment><breaks>true</breaks></environment>", "A-11"),
            ("<environment><breaks>false</breaks></environment>", ""),
            (offered, "A-13a A-40a A-46"),
            (&format!("{spoken}{offered}"), "A-13a A-40b A-46"),
        ] {
            assert_eq!(
                used(PNP, "access-for-all-pnp", content),
                features,
                "{content}"
            );
        }
    }
}
