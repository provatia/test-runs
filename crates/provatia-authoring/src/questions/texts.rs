//! The texts of a question: its own, of blocks such as paragraphs, and the
//! one line of an option, each in the markup of QTI's HTML subset, which is
//! kept as it was sent.

use std::fmt;
use std::str::FromStr;

use provatia_qti::content::FlowStatic;
use provatia_qti::{as_seen, shown};
use serde::{Serialize, Serializer};
use thiserror::Error;
use utoipa::ToSchema;

use super::catalogs;
use super::formulas::{Script, formula_on_one_line};
use super::tree::{Element, Node, Obstacle, every, first_diagnostic, replaced};

/// The characters of a title taken from a text at most.
const MAX_MADE_TITLE_CHARACTERS: usize = 100;

/// The elements that stand on lines of their own.
const BLOCKS: [&str; 26] = [
    "address",
    "article",
    "aside",
    "audio",
    "blockquote",
    "details",
    "div",
    "dl",
    "figure",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "nav",
    "ol",
    "p",
    "pre",
    "section",
    "table",
    "ul",
    "video",
];

/// The elements that hold elements alone, between which white space says
/// nothing.
const HOLDERS: [&str; 15] = [
    "audio", "colgroup", "dl", "math", "object", "ol", "picture", "ruby", "table", "tbody",
    "tfoot", "thead", "tr", "ul", "video",
];

/// Why markup is no text of a question.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TextError {
    /// The markup holds nothing.
    #[error("must not be empty")]
    Empty,
    /// The markup is none, or holds what QTI's HTML subset does not.
    #[error("must be well-formed markup of the HTML that QTI takes: {0}")]
    Markup(String),
    /// The markup holds an element that no text of a question does.
    #[error("must hold no {0}")]
    Element(String),
    /// Words stand before or between blocks, outside each.
    #[error("must hold its words in blocks, such as <p>What is 2 + 2?</p>")]
    LooseWords,
    /// A sound or a video stands inside another element.
    #[error("must hold each audio and video by itself, in no other element")]
    NestedMedia,
    /// A sound or a video names no file, or a video holds what a question
    /// states beside it, such as a track.
    #[error("must name the file of each {0} in its src, and hold nothing in it")]
    Media(String),
    /// An element other than a `span` names help.
    #[error("must name help in the data-catalog-idref of a span, not of a {0}")]
    Help(String),
    /// An option holds more than one line.
    #[error("must be one line, without {0}")]
    NotOneLine(String),
    /// A picture says nothing of itself.
    #[error("must state in alt what picture {0} shows, or alt=\"\" where it only decorates")]
    Picture(usize),
}

impl TextError {
    /// What stands in the way where the element `holder` of an imported
    /// document holds such markup.
    pub(super) fn obstacle(self, holder: &str) -> Obstacle {
        match self {
            Self::Element(name) | Self::NotOneLine(name) | Self::Media(name) => {
                Obstacle::Element(name)
            }
            Self::Help(element) => Obstacle::Attribute {
                element,
                name: catalogs::REFERENCE.to_owned(),
            },
            Self::Empty => Obstacle::Missing(format!("the text of {holder}")),
            Self::LooseWords | Self::Markup(_) | Self::Picture(_) | Self::NestedMedia => {
                Obstacle::Text(holder.to_owned())
            }
        }
    }
}

/// A text, as the markup of its blocks, such as `<p>`, in the HTML that QTI
/// takes; the last of them may be words in no paragraph. An `<img>` states
/// its `alt`, empty where it only decorates. An `<audio>` or a `<video>`
/// stands between the blocks and holds nothing, with its file as its `src`:
/// in the text that asks and in that of a passage, and a video in an
/// explanation too.
#[derive(Debug, Clone, Default, PartialEq, Eq, ToSchema)]
#[schema(
    as = QuestionText,
    value_type = String,
    example = "<p>Which planet is known as the red planet?</p>"
)]
pub struct Text(Vec<Node>);

/// A place of a text that a `span` with an `id` marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark<'a> {
    /// The `id`.
    pub id: &'a str,
    /// The element the `span` stands in, if it stands in one.
    pub holder: Option<&'a str>,
    /// Whether it stands in another place that is marked.
    pub is_nested: bool,
    /// The `span`.
    span: &'a Element,
}

impl Mark<'_> {
    /// Its first words, cut as those of a [`Text`] that title a question;
    /// `None` when it holds no word.
    #[must_use]
    pub fn title(&self) -> Option<String> {
        first_words(&self.span.content)
    }

    /// Whether it holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.span.content.is_empty()
    }

    /// Whether it holds neither words nor a formula nor a picture with a
    /// description.
    #[must_use]
    pub fn is_silent(&self) -> bool {
        is_silent(&self.span.content)
    }

    /// Whether it has no attribute beside its `id`.
    #[must_use]
    pub fn is_bare(&self) -> bool {
        self.span.attributes.len() == 1
    }
}

/// One line of text, such as an option's, as markup without a line break or
/// a block, such as a table: words, a formula, or a picture that its `alt`
/// describes.
#[derive(Debug, Clone, PartialEq, Eq, ToSchema)]
#[schema(value_type = String, example = "Mars")]
pub struct Line(Vec<Node>);

impl Text {
    /// The text that `nodes` of a document make.
    ///
    /// # Errors
    ///
    /// Refuses what no text of a question holds.
    pub(super) fn of(nodes: &[Node]) -> Result<Self, TextError> {
        markup_of(nodes).parse()
    }

    /// The `id` of each of its elements that has one.
    pub(crate) fn ids(&self) -> impl Iterator<Item = &str> {
        ids(&self.0)
    }

    /// The file of each `audio`, or `video`, of the text, as `media` says.
    pub(crate) fn played(&self, media: &str) -> impl Iterator<Item = &str> {
        let elements = self.0.iter().filter_map(Node::element);
        elements
            .filter(move |element| element.name == media)
            .filter_map(|element| element.attribute("src"))
    }

    /// Whether it holds a file: a picture, a sound, a video, or another object.
    #[must_use]
    pub fn has_files(&self) -> bool {
        let files = ["audio", "img", "object", "picture", "video"];
        every(&self.0).any(|element| files.contains(&element.name.as_str()))
    }

    /// Its nodes: blocks, and after them the words in none, if any.
    pub(super) fn nodes(&self) -> &[Node] {
        &self.0
    }

    /// Whether it holds nothing, as that of a question in parts may.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The places of the text that a `span` with an `id` marks, in order:
    /// its gaps, or its words that can be marked.
    #[must_use]
    pub fn marks(&self) -> Vec<Mark<'_>> {
        let mut marks = Vec::new();
        collect_marks(&self.0, None, false, &mut marks);
        marks
    }

    /// Whether a sound or a video stands after the first place that a `span`
    /// with an `id` marks.
    #[must_use]
    pub fn plays_after_a_mark(&self) -> bool {
        let is_mark =
            |element: &Element| element.name == "span" && element.attribute("id").is_some();
        let mut after = every(&self.0).skip_while(|element| !is_mark(element));
        after.any(is_media)
    }

    /// The nodes with the words that stand in no block in a paragraph.
    pub(super) fn blocks(&self) -> Vec<Node> {
        let start = start_of_loose_words(&self.0);
        let mut blocks = self.0[..start].to_vec();
        if start < self.0.len() {
            let words = Element::new("p").children(self.0[start..].iter().cloned());
            blocks.push(Node::Element(words));
        }
        blocks
    }

    /// The nodes before what a candidate is asked, and those that ask it,
    /// which name the answers to a screen reader: from the last paragraph
    /// or heading that holds a word, or the words in none. None ask where
    /// a sound or a video follows, which cannot be part of a name.
    pub(super) fn question(&self) -> (&[Node], &[Node]) {
        let asks = |node: &Node| match node {
            Node::Text(_) => true,
            Node::Element(element) => {
                matches!(
                    element.name.as_str(),
                    "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
                ) && element.characters().contains(char::is_alphanumeric)
            }
        };
        let loose = start_of_loose_words(&self.0);
        let start = if loose < self.0.len() {
            loose
        } else {
            self.0.iter().rposition(asks).unwrap_or(0)
        };
        let (before, question) = self.0.split_at(start);
        if question.iter().filter_map(Node::element).any(is_media) {
            (&self.0, &[])
        } else {
            (before, question)
        }
    }

    /// The first words of the text, cut after a word at 100 characters at
    /// most, which title a question that states no title; `None` when the
    /// text holds no word.
    #[must_use]
    pub fn title(&self) -> Option<String> {
        first_words(&self.0)
    }
}

impl Line {
    /// What a candidate reads of it, the same of two that read the same.
    pub(crate) fn as_read(&self) -> String {
        let markup = markup_of(&self.0);
        let shown = shown(&markup);
        shown.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Whether it holds neither words nor a formula nor a picture with a
    /// description.
    pub(crate) fn is_silent(&self) -> bool {
        is_silent(&self.0)
    }

    /// The `id` of each of its elements that has one.
    pub(crate) fn ids(&self) -> impl Iterator<Item = &str> {
        ids(&self.0)
    }

    /// Its first words, cut as those of a [`Text`] that title a question;
    /// `None` when it holds no word.
    #[must_use]
    pub fn title(&self) -> Option<String> {
        first_words(&self.0)
    }

    /// The line that `nodes` of a document make.
    ///
    /// # Errors
    ///
    /// Refuses what no line of a question holds.
    pub(super) fn of(nodes: &[Node]) -> Result<Self, TextError> {
        markup_of(nodes).parse()
    }

    /// Its nodes.
    pub(super) fn nodes(&self) -> &[Node] {
        &self.0
    }
}

impl FromStr for Text {
    type Err = TextError;

    fn from_str(markup: &str) -> Result<Self, TextError> {
        let mut nodes = read(markup)?;
        let mut loose = nodes.split_off(start_of_loose_words(&nodes));
        // White space between blocks says nothing.
        nodes.retain(|node| !node.is_white_space());
        trim(&mut loose);
        let elements = || nodes.iter().chain(&loose).filter_map(Node::element);
        // QTI takes this one inside another block alone.
        if elements().any(|element| element.name == "details") {
            return Err(TextError::Element(
                "details outside another block".to_owned(),
            ));
        }
        for element in elements() {
            if every(&element.content).any(is_media) {
                return Err(TextError::NestedMedia);
            }
            let is_empty = element.content.iter().all(Node::is_white_space);
            let is_played = element.attribute("src").is_some();
            if is_media(element) && !(is_played && (is_empty || element.name == "audio")) {
                return Err(TextError::Media(element.name.clone()));
            }
        }
        // A formula may stand between blocks as one of them does.
        let is_formula = |node: &Node| node.element().is_some_and(|element| element.name == "math");
        if !nodes.iter().all(|node| is_block(node) || is_formula(node)) {
            return Err(TextError::LooseWords);
        }
        nodes.append(&mut loose);
        if nodes.is_empty() {
            return Err(TextError::Empty);
        }
        Ok(Self(nodes))
    }
}

impl FromStr for Line {
    type Err = TextError;

    fn from_str(markup: &str) -> Result<Self, TextError> {
        let mut nodes = read(markup)?;
        let is_break = |name: &str| name == "br" || BLOCKS.contains(&name);
        if let Some(element) = every(&nodes).find(|element| is_break(&element.name)) {
            return Err(TextError::NotOneLine(element.name.clone()));
        }
        trim(&mut nodes);
        if nodes.is_empty() {
            return Err(TextError::Empty);
        }
        Ok(Self(nodes))
    }
}

/// The nodes of `markup`, of which `provatia-qti` reads each.
fn read(markup: &str) -> Result<Vec<Node>, TextError> {
    let described = Element::parse_content(markup)
        .map_err(|error| TextError::Markup(first_diagnostic(&error)))?;
    for element in every(&described) {
        // One of QTI itself, or a document included.
        if element.name.starts_with("qti-") || element.name == "include" {
            return Err(TextError::Element(element.name.clone()));
        }
        if element.name != "span" && element.attribute(catalogs::REFERENCE).is_some() {
            return Err(TextError::Help(element.name.clone()));
        }
    }
    let mut pictures = every(&described).filter(|element| element.name == "img");
    if let Some(index) = pictures.position(|picture| picture.attribute("alt").is_none()) {
        return Err(TextError::Picture(index + 1));
    }
    let content = FlowStatic::read_all(markup)
        .map_err(|error| TextError::Markup(first_diagnostic(&error)))?;
    let mut nodes = Element::parse_content(&FlowStatic::write_all(&content))
        .map_err(|error| TextError::Markup(first_diagnostic(&error)))?;
    for node in &mut nodes {
        join_elements(node);
    }
    Ok(nodes)
}

/// The markup of `nodes`.
fn markup_of(nodes: &[Node]) -> String {
    nodes.iter().map(ToString::to_string).collect()
}

/// The `span` that marks the place `id` of a text.
pub(super) fn mark(id: &str) -> Element {
    Element::new("span").with("id", id)
}

/// Adds each `span` with an `id` of `nodes`, which `holder` holds, to
/// `marks`; they stand in another where `is_nested`.
fn collect_marks<'a>(
    nodes: &'a [Node],
    holder: Option<&'a str>,
    is_nested: bool,
    marks: &mut Vec<Mark<'a>>,
) {
    for element in nodes.iter().filter_map(Node::element) {
        let id = element.attribute("id").filter(|_| element.name == "span");
        marks.extend(id.map(|id| Mark {
            id,
            holder,
            is_nested,
            span: element,
        }));
        let is_nested = is_nested || id.is_some();
        collect_marks(&element.content, Some(&element.name), is_nested, marks);
    }
}

/// The body in which `interaction` holds the blocks of `text` from the
/// first with a mark on, each `span` replaced by what `replacement` gives
/// for it, after `choices`. What comes before asks, or precedes it.
pub(super) fn around_marks(
    text: &Text,
    mut interaction: Element,
    choices: impl IntoIterator<Item = Node>,
    mut replacement: impl FnMut(&Element) -> Option<Element>,
) -> Vec<Node> {
    let mut blocks = text.blocks();
    let mut is_marked = |node: &Node| {
        let mut found = false;
        replaced(vec![node.clone()], &mut |element| {
            let mark = replacement(element).filter(|_| element.name == "span");
            found |= mark.is_some();
            mark
        });
        found
    };
    let first = blocks.iter().position(&mut is_marked).unwrap_or(0);
    let marked = blocks.split_off(first);
    let mut body = Vec::new();
    if !blocks.is_empty() {
        let before = Text(blocks);
        let (preceding, asks) = before.question();
        body.extend(preceding.iter().cloned());
        if !asks.is_empty() {
            let prompt = Element::new("qti-prompt").children(asks.iter().cloned());
            interaction = interaction.child(prompt);
        }
    }
    let marked = replaced(marked, &mut |element| {
        replacement(element).filter(|_| element.name == "span")
    });
    body.push(Node::Element(
        interaction.children(choices).children(marked),
    ));
    body
}

/// Where the words of `nodes` in no block begin: after the last block.
fn start_of_loose_words(nodes: &[Node]) -> usize {
    nodes.iter().rposition(is_block).map_or(0, |last| last + 1)
}

/// The `id` of each element of `nodes` that has one.
fn ids(nodes: &[Node]) -> impl Iterator<Item = &str> {
    every(nodes).filter_map(|element| element.attribute("id"))
}

/// Whether `nodes` show no words, those of a formula included, and hold no
/// picture that says in words what it shows.
fn is_silent(nodes: &[Node]) -> bool {
    nodes.iter().all(|node| match node {
        Node::Text(text) => as_seen(text).is_empty(),
        Node::Element(element) => {
            let description = element.attribute("alt").filter(|_| element.name == "img");
            description.is_none_or(|description| as_seen(description).is_empty())
                && is_silent(&element.content)
        }
    })
}

/// Whether `node` stands on lines of its own.
fn is_block(node: &Node) -> bool {
    node.element()
        .is_some_and(|element| BLOCKS.contains(&element.name.as_str()))
}

/// Whether `element` is a sound or a video.
fn is_media(element: &Element) -> bool {
    matches!(element.name.as_str(), "audio" | "video")
}

/// Leaves out the white space between the elements of each element of
/// `node` that holds elements alone.
fn join_elements(node: &mut Node) {
    let Node::Element(element) = node else {
        return;
    };
    if HOLDERS.contains(&element.name.as_str()) {
        element.content.retain(|node| !node.is_white_space());
    }
    for node in &mut element.content {
        join_elements(node);
    }
}

/// Leaves out the white space at both ends of `nodes`.
fn trim(nodes: &mut Vec<Node>) {
    let said = |node: &Node| !node.is_white_space();
    nodes.truncate(nodes.iter().rposition(said).map_or(0, |last| last + 1));
    nodes.drain(..nodes.iter().position(said).unwrap_or(0));
    if let Some(Node::Text(text)) = nodes.first_mut() {
        *text = text.trim_start().to_owned();
    }
    if let Some(Node::Text(text)) = nodes.last_mut() {
        *text = text.trim_end().to_owned();
    }
}

/// The first words of `nodes`, cut after a word at 100 characters at most;
/// `None` when they hold no word.
fn first_words(nodes: &[Node]) -> Option<String> {
    let mut words = String::new();
    collect_words(nodes, &mut words);
    let mut title = String::new();
    for word in words.split_whitespace() {
        let room = MAX_MADE_TITLE_CHARACTERS.saturating_sub(title.chars().count());
        let separated = usize::from(!title.is_empty());
        if word.chars().count() + separated > room {
            if title.is_empty() {
                // One word, or a text in a script without spaces.
                title = word.chars().take(MAX_MADE_TITLE_CHARACTERS).collect();
            }
            break;
        }
        if separated == 1 {
            title.push(' ');
        }
        title.push_str(word);
    }
    title.chars().any(char::is_alphanumeric).then_some(title)
}

/// Adds the words of `nodes` to `words`, those of two blocks apart, with an
/// ellipsis for a gap, without the annotations over them.
fn collect_words(nodes: &[Node], words: &mut String) {
    for node in nodes {
        match node {
            Node::Text(text) => words.push_str(text),
            Node::Element(element) if matches!(element.name.as_str(), "rt" | "rp") => {}
            Node::Element(element) if element.name == "math" => {
                words.push_str(&formula_on_one_line(element));
            }
            Node::Element(element) if element.name == "span" && element.content.is_empty() => {
                words.push('\u{2026}');
            }
            Node::Element(element) if matches!(element.name.as_str(), "sup" | "sub") => {
                let before = words.chars().last();
                let start = words.len();
                collect_words(&element.content, words);
                let script = words.split_off(start);
                let place = if element.name == "sup" {
                    Script::Above
                } else {
                    Script::Below
                };
                words.push_str(&place.on_one_line(&script, before));
            }
            Node::Element(element) => {
                let apart =
                    is_block(node) || matches!(element.name.as_str(), "li" | "td" | "th" | "br");
                collect_words(&element.content, words);
                if apart {
                    words.push(' ');
                }
            }
        }
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&markup_of(&self.0))
    }
}

impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&markup_of(&self.0))
    }
}

impl Serialize for Text {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl Serialize for Line {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    /// The title of the text `markup`.
    fn title(markup: &str) -> Option<String> {
        markup.parse::<Text>().expect("a text").title()
    }

    #[test]
    fn a_text_is_titled_by_its_first_words_cut_after_one_at_100_characters() {
        assert_eq!(
            title("<p>Look at\n the <b>s</b>ky.</p> <ul><li>One</li><li>Two</li></ul>Which?")
                .as_deref(),
            Some("Look at the sky. One Two Which?")
        );
        assert_eq!(
            title("<ruby>漢<rp>(</rp><rt>かん</rt><rp>)</rp></ruby>字").as_deref(),
            Some("漢字")
        );
        let words = "planet ".repeat(20);
        assert_eq!(
            title(&format!("<p>{words}</p>")),
            Some("planet ".repeat(14).trim().to_owned())
        );
        let unbroken = "火".repeat(120);
        assert_eq!(title(&format!("<p>{unbroken}</p>")), Some("火".repeat(100)));
        assert_eq!(title("<p> … ?</p>"), None);
        assert_eq!(title("<p><img src=\"mars.png\" alt=\"Mars\"/></p>"), None);
    }

    /// platform/questions#Gap in the title
    #[test]
    fn a_gap_stands_in_a_title_as_an_ellipsis() {
        assert_eq!(
            title("<p>Water boils at <span id=\"G1\"/> and freezes at <span id=\"G2\"/>.</p>"),
            Some("Water boils at \u{2026} and freezes at \u{2026}.".to_owned())
        );
    }

    /// platform/questions#Formula in the title
    /// platform/questions#Power in the title
    #[test]
    fn a_formula_and_a_script_stand_in_a_title_on_one_line() {
        let formulas: Vec<HashMap<String, String>> =
            serde_json::from_str(include_str!("../../tests/formulas.json")).expect("the formulas");
        for stated in &formulas {
            let text = format!("<p>Look at {}.</p>", stated["formula"]);
            assert_eq!(title(&text), Some(format!("Look at {}.", stated["line"])));
        }
    }

    #[test]
    fn a_text_is_kept_as_it_was_sent_but_for_white_space_between_blocks() {
        for markup in [
            "<p>Is 1 &lt; 2 &amp; 3?</p><p/>",
            "Which planet?",
            "<p xml:lang=\"ja\">これは <em>本</em> <b>です</b>。</p>Which?",
            "<blockquote class=\"qti-bordered\"><p>Mars</p></blockquote>",
            "<ul><li>One</li><li><p>Two</p> <p>Three</p></li></ul>",
            "<table><tbody><tr><th scope=\"row\">Mars</th><td>4</td></tr></tbody></table>",
            "<p>Solve <math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mfrac><mn>1</mn><mn>2</mn></mfrac></math></p>",
            "<audio src=\"mars.mp3\" controls=\"controls\"/><p>What was said?</p>",
        ] {
            let text: Text = markup.parse().expect(markup);
            assert_eq!(text.to_string(), markup);
        }
        let formula = "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mn>1</mn></math>";
        for [spaced, kept] in [
            [
                " <p>One</p>\n <ul> <li>Two</li>\n</ul> Three? ",
                "<p>One</p><ul><li>Two</li></ul>Three?",
            ],
            [
                "<p>One</p> F\n F <p>Two</p> F  F ",
                "<p>One</p>FF<p>Two</p>F  F",
            ],
        ] {
            let text: Text = spaced.replace('F', formula).parse().expect("a text");
            assert_eq!(text.to_string(), kept.replace('F', formula));
        }
        let line: Line = " <i>Mars</i> \n".parse().expect("a line");
        assert_eq!(line.to_string(), "<i>Mars</i>");
    }

    #[test]
    fn what_no_text_holds_is_named() {
        let element = |name: &str| TextError::Element(name.to_owned());
        for (markup, expected) in [
            ("", TextError::Empty),
            (" \n", TextError::Empty),
            ("Look: <p>Which planet?</p>", TextError::LooseWords),
            (
                "<figure><video src=\"mars.mp4\"/></figure>",
                TextError::NestedMedia,
            ),
            (
                "<p>Which?</p><qti-gap identifier=\"G\"/>",
                element("qti-gap"),
            ),
            (
                "<p><img src=\"a.png\" alt=\"\"/><img src=\"b.png\"/></p>",
                TextError::Picture(2),
            ),
        ] {
            assert_eq!(markup.parse::<Text>(), Err(expected), "{markup}");
        }
        for markup in [
            "<p>Which planet?</p><script>alert(1)</script>",
            "<p onclick=\"alert(1)\">Which planet?</p>",
            "<img src=\"mars.png\" alt=\"\" onerror=\"alert(1)\"/>",
            "<p>Which planet?",
            "<p>Which planet?</p></qti-prompt><qti-prompt>",
            "a < b",
        ] {
            let refused = markup.parse::<Text>();
            assert!(matches!(refused, Err(TextError::Markup(_))), "{refused:?}");
        }
        let long = |name: &str| TextError::NotOneLine(name.to_owned());
        for (markup, expected) in [
            (" ", TextError::Empty),
            ("<p>Mars</p>", long("p")),
            ("Ma<br/>rs", long("br")),
            ("<audio src=\"mars.mp3\"/>", long("audio")),
        ] {
            assert_eq!(markup.parse::<Line>(), Err(expected), "{markup}");
        }
    }

    #[test]
    fn what_asks_is_the_last_paragraph_with_a_word_and_what_follows_it() {
        let asks = |markup: &str| {
            let text: Text = markup.parse().expect("a text");
            let (before, question) = text.question();
            (markup_of(before), markup_of(question))
        };
        for (before, question) in [
            ("", "<p>Which?</p>"),
            ("<p>Look.</p>", "<p>Which?</p>"),
            ("<p>Look.</p>", "Which <i>one</i>?"),
            (
                "<p>Look.</p>",
                "<p>Which?</p><p><img src=\"a.png\" alt=\"A\"/></p>",
            ),
            ("", "<p><img src=\"a.png\" alt=\"A\"/></p>"),
            ("<p>Which?</p><audio src=\"a.mp3\"/>", ""),
        ] {
            assert_eq!(
                asks(&format!("{before}{question}")),
                (before.to_owned(), question.to_owned())
            );
        }
    }
}
