//! The citations of the QTI 3.0.1 information model, checked against the
//! document that `conformance/fetch-sources.sh` downloads: each names a
//! section by its number and title, and quotes what that section says.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::fixtures::Fixture;

/// The document's name in the Public sources table of the conformance
/// README.
pub(crate) const NAME: &str = "QTI 3.0.1 information model";

/// How the interpretation record begins a citation of a section.
const CITATION: &str = "QTI 3.0.1 information model, section ";

/// The fewest characters, spaces left out, that a quotation gives in one
/// piece: shorter ones stand in any document, and nobody could look them up.
const SHORTEST_QUOTATION: usize = 10;

/// The sections of the information model, by number.
pub(crate) struct InformationModel(BTreeMap<String, Section>);

/// The title and the text of a section, up to the heading of the next, both
/// [`squeezed`].
struct Section {
    title: String,
    text: String,
}

impl InformationModel {
    /// The sections of `page`, the document in HTML. A heading without a
    /// number, such as that of an example, is text of the section before it.
    pub(crate) fn new(page: &str) -> Self {
        let mut sections: BTreeMap<String, Section> = BTreeMap::new();
        let mut current = None;
        // The contents repeat the headings as links, not as headings.
        for piece in page.split("<h").skip(1) {
            let Some((heading, content)) = piece
                .starts_with(|level: char| level.is_ascii_digit())
                .then(|| piece.split_once('>'))
                .flatten()
                .and_then(|(_, rest)| rest.split_once("</h"))
            else {
                if let Some(section) = current.as_ref().and_then(|it| sections.get_mut(it)) {
                    section.text += &squeezed(&text(&format!("<h{piece}")));
                }
                continue;
            };
            let heading = text(heading);
            let content = squeezed(&text(&format!("</h{content}")));
            if let Some((number, title)) = numbered(&heading) {
                let section = Section {
                    title: unquoted(title),
                    text: content,
                };
                sections.insert(number.to_owned(), section);
                current = Some(number.to_owned());
            } else if let Some(section) = current.as_ref().and_then(|it| sections.get_mut(it)) {
                section.text += &content;
            }
        }
        Self(sections)
    }

    /// Each citation of the document in `fixture` that it does not bear out,
    /// prefixed with the fixture's identifier.
    pub(crate) fn fixture_problems(&self, fixture: &Fixture) -> Vec<String> {
        let member = |source: &Value, name| source.get(name)?.as_str().map(str::to_owned);
        fixture
            .document
            .get("sources")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|source| member(source, "document").as_deref() == Some(NAME))
            .filter_map(|source| {
                let cited = member(source, "section")?;
                let (number, title) = numbered(&cited).unwrap_or((&cited, ""));
                let quotes: Vec<String> = member(source, "quote").into_iter().collect();
                self.problem(number, title, &quotes)
            })
            .map(|problem| format!("{}: {problem}", fixture.id))
            .collect()
    }

    /// Each citation in `record`, the interpretation record, that the
    /// document does not bear out, prefixed with the line it stands on.
    pub(crate) fn record_problems(&self, record: &str) -> Vec<String> {
        let mut problems = Vec::new();
        for (index, line) in record.lines().enumerate() {
            for (start, _) in line.match_indices(CITATION) {
                // Further sections follow the first after a semicolon.
                let mut rest = Some(&line[start + CITATION.len()..]);
                while let Some(cited) = rest {
                    let (number, title, quotes, after) = citation(cited);
                    problems.extend(
                        self.problem(number, title, &quotes)
                            .map(|problem| format!("line {}: {problem}", index + 1)),
                    );
                    rest = after;
                }
            }
        }
        problems
    }

    /// What is wrong with a citation of the section `number`, whose title
    /// begins with `title`, and which holds one of `quotes`, the readings of
    /// its quotation, of which it needs one. A quotation may leave text out
    /// where it writes `...`.
    fn problem(&self, number: &str, title: &str, quotes: &[String]) -> Option<String> {
        let Some(section) = self.0.get(number) else {
            return Some(format!("the information model has no section {number}"));
        };
        let title_cited = unquoted(title);
        if title_cited.is_empty() {
            return Some(format!(
                "section {number} of the information model is cited without its title"
            ));
        }
        if !section.title.starts_with(&title_cited) {
            return Some(format!(
                "section {number} of the information model has another title than {title}"
            ));
        }
        let Some(quote) = quotes.last() else {
            return Some(format!(
                "section {number} of the information model is cited without a quotation of what it says"
            ));
        };
        (!quotes.iter().any(|quote| says(&section.text, quote))).then(|| {
            format!(
                "section {number} of the information model does not say \"{quote}\", or it is too short to look up"
            )
        })
    }
}

/// Whether `text`, [`squeezed`], says `quote`, which may leave text out where
/// it writes `...`, and gives [`SHORTEST_QUOTATION`] or more in one piece.
pub(crate) fn says(text: &str, quote: &str) -> bool {
    let parts: Vec<String> = quote.split("...").map(squeezed).collect();
    let mut left = text;
    parts
        .iter()
        .any(|part| part.chars().count() >= SHORTEST_QUOTATION)
        && parts.iter().all(|part| {
            let found = left.split_once(part.as_str());
            left = found.map_or("", |(_, after)| after);
            found.is_some()
        })
}

/// The number and the title of `heading`, such as `7.9 Coords Class
/// Description`, or `None` for one without a number.
fn numbered(heading: &str) -> Option<(&str, &str)> {
    let (number, title) = heading.trim().split_once(char::is_whitespace)?;
    let number = number.trim_end_matches('.');
    number
        .split('.')
        .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        .then_some((number, title))
}

/// The section that `cited`, the record's text after [`CITATION`], cites:
/// its number, or what is written where it has none, as an appendix; its
/// title; each reading of the quotation that follows them; and the text after
/// the number of a further section cited.
fn citation(cited: &str) -> (&str, &str, Vec<String>, Option<&str>) {
    let end = cited
        .find(|it: char| !it.is_ascii_digit() && it != '.')
        .filter(|end| *end > 0)
        .or_else(|| cited.find(" \""))
        .unwrap_or(cited.len());
    let number = cited[..end].trim_end_matches('.');
    let after = &cited[end..];
    let (title, after) = after
        .strip_prefix(" \"")
        .and_then(|title| title.split_once('"'))
        .unwrap_or(("", after));
    // `Class Description:`, `, states that`, and the like may stand between
    // the title and its quotation, but no other citation and no end of the
    // sentence.
    let Some((between, following)) = after.split_once('"') else {
        return (number, title, Vec::new(), None);
    };
    if ["section ", ". ", ";", ")"]
        .iter()
        .any(|end| between.contains(end))
    {
        return (number, title, Vec::new(), None);
    }
    // A quotation may hold quotation marks, so each that ends one is tried,
    // up to the next citation.
    let next = ["\"; section ", "\"; its "]
        .iter()
        .filter_map(|further| Some((following.find(further)?, further.len())))
        .min();
    let reach = &following[..next.map_or(following.len(), |(next, _)| next + 1)];
    let quotes = reach
        .match_indices('"')
        .filter(|(at, _)| {
            reach[at + 1..]
                .chars()
                .next()
                .is_none_or(|it| ".,;:) ".contains(it))
        })
        .map(|(at, _)| reach[..at].to_owned())
        .filter(|quote| quote.contains(' '))
        .collect();
    let further = next.map(|(next, length)| &following[next + length..]);
    (number, title, quotes, further)
}

/// The text of `html`, without its tags and comments.
pub(crate) fn text(html: &str) -> String {
    let mut text = String::new();
    let mut left = html;
    while let Some((before, tag)) = left.split_once('<') {
        text += before;
        let end = if tag.starts_with("!--") { "-->" } else { ">" };
        left = tag.split_once(end).map_or("", |(_, after)| after);
    }
    text += left;
    [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&apos;", "'"),
        ("&#39;", "'"),
        ("&nbsp;", " "),
        ("&amp;", "&"),
    ]
    .into_iter()
    .fold(text, |text, (entity, character)| {
        text.replace(entity, character)
    })
}

/// `text` without its whitespace, which the markup of the page adds and
/// leaves out, without the marks of code a quotation adds, and without its
/// hyphens, since the documentation of an XSD divides words at a line's end.
pub(crate) fn squeezed(text: &str) -> String {
    text.chars()
        .filter(|it| !it.is_whitespace() && !matches!(it, '`' | '-'))
        .collect()
}

/// [`squeezed`] `title` without its quotation marks, which a citation of a
/// section writes around all of it or leaves out.
fn unquoted(title: &str) -> String {
    squeezed(title).replace('"', "")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_material::fixture;

    const PAGE: &str = r##"<p class="toc">5.1 <a href="#a">Coords</a></p>
        <h2><a name="a">5.1. Coords Class Description</a></h2>
        <p>An ordered list of <b>lengths</b>. When the radius is a
        percentage<!-- of what? -->, the smaller value. "default": none &lt;0&gt;.</p>
        <h4>Example</h4><p>Ten.</p><hr/><p>Twenty.</p>
        <h3>5.1.1 "target" Characteristic Description</h3><p>Where it leads.</p>"##;

    /// qti/conformance-suite#Citation that the information model does not bear out
    #[test]
    fn a_citation_holds_the_section_its_title_and_what_it_says() {
        let model = InformationModel::new(PAGE);
        let problems = |section: &str, quote: &str| {
            let source = json!({ "document": NAME, "section": section, "quote": quote });
            model.fixture_problems(&fixture(json!({ "sources": [source] })))
        };
        for (section, quote) in [
            (
                "5.1 Coords Class Description",
                "An ordered list of lengths.",
            ),
            ("5.1 \"Coords\"", "An ordered list ... the smaller value."),
            ("5.1 Coords", "\"default\": none <0>."),
            ("5.1 Coords", "Ten. Twenty."),
            ("5.1.1 \"target\"", "Where it leads."),
        ] {
            assert_eq!(problems(section, quote), [""; 0], "{section}: {quote}");
        }
        assert_eq!(
            [
                problems("5.2 Coords", "An ordered list"),
                problems("5.1 Shape", "An ordered list"),
                problems("5.1 Coords", "An ordered list of widths."),
                problems("5.1 Coords", "the smaller value ... An ordered list"),
                problems("5.1 Coords", "Where it leads."),
                problems("5.1", "An ordered list of lengths."),
                problems("5.1 Coords", "..."),
                problems("5.1 Coords", "e ... e"),
                model.fixture_problems(&fixture(json!({ "sources": [
                    { "document": NAME, "section": "5.1 Coords" },
                ]}))),
            ]
            .concat(),
            [
                "runtime/example: the information model has no section 5.2",
                "runtime/example: section 5.1 of the information model has another title than Shape",
                "runtime/example: section 5.1 of the information model does not say \"An ordered list of widths.\", or it is too short to look up",
                "runtime/example: section 5.1 of the information model does not say \"the smaller value ... An ordered list\", or it is too short to look up",
                "runtime/example: section 5.1 of the information model does not say \"Where it leads.\", or it is too short to look up",
                "runtime/example: section 5.1 of the information model is cited without its title",
                "runtime/example: section 5.1 of the information model does not say \"...\", or it is too short to look up",
                "runtime/example: section 5.1 of the information model does not say \"e ... e\", or it is too short to look up",
                "runtime/example: section 5.1 of the information model is cited without a quotation of what it says",
            ]
        );
    }

    #[test]
    fn each_citation_of_the_record_is_checked() {
        let model = InformationModel::new(PAGE);
        let record = "\n\
            - The QTI 3.0.1 information model, section 5.1 \"Coords\" Class Description: \"\"default\": none <0>.\" No passage says more.\n\
            - The QTI 3.0.1 information model, section 5.1 \"Coords\": \"An ordered list\"; section 5.1.1 \"target\": \"Where it `leads`\".\n\
            - The QTI 3.0.1 information model, section 5.1 \"Coords\": \"An ordered list\"; section 5.1.1 \"aim\": \"Where\".\n\
            - The QTI 3.0.1 information model, section 5.1 \"Coords\": \"An ordered pair\", and section 6.\n\
            - The QTI 3.0.1 information model, section 5.3, says nothing.\n\
            - The QTI 3.0.1 information model, section 5.1 \"Coords\", states that \"a pair\".\n\
            - The QTI 3.0.1 information model, section 5.1.1 \"target\" gives where it leads.\n\
            - The QTI 3.0.1 information model, section 5.1 \"Coords\": \"An ordered list\"; its Appendix A \"Terms\": \"Ten\".\n";
        assert_eq!(
            model.record_problems(record),
            [
                "line 4: section 5.1.1 of the information model has another title than aim",
                "line 5: section 5.1 of the information model does not say \"An ordered pair\", or it is too short to look up",
                "line 6: the information model has no section 5.3",
                "line 7: section 5.1 of the information model does not say \"a pair\", or it is too short to look up",
                "line 8: section 5.1.1 of the information model is cited without a quotation of what it says",
                "line 9: the information model has no section Appendix A",
            ]
        );
    }
}
