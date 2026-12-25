//! The texts of a question: its own, of blocks such as paragraphs, and the
//! one line of an option, each in the markup of QTI's HTML subset, which is
//! kept as it was sent.

use std::fmt;
use std::slice;
use std::str::FromStr;

use provatia_qti::content::FlowStatic;
use serde::{Serialize, Serializer};
use thiserror::Error;
use utoipa::ToSchema;

use super::tree::{Element, Node, Obstacle, replaced};

/// The characters of a title taken from a text at most.
const MAX_TITLE_CHARACTERS: usize = 100;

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
            Self::Element(name) | Self::NotOneLine(name) => Obstacle::Element(name),
            Self::Empty => Obstacle::Missing(format!("the text of {holder}")),
            Self::LooseWords | Self::Markup(_) | Self::Picture(_) | Self::NestedMedia => {
                Obstacle::Text(holder.to_owned())
            }
        }
    }
}

/// The text of a question, as the markup of its blocks. The last of them
/// may be words in no paragraph.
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
    /// Whether it holds nothing.
    pub is_empty: bool,
    /// Whether it has no attribute beside its `id`.
    pub is_bare: bool,
    /// Whether it stands in another place that is marked.
    pub is_nested: bool,
}

/// One line of text, such as an option's, as markup.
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

    /// The file that each sound of the text names in its `src`, if it does.
    pub fn sounds(&self) -> impl Iterator<Item = Option<&str>> {
        let elements = self.0.iter().filter_map(Node::element);
        elements
            .filter(|element| element.name == "audio")
            .map(|audio| audio.attribute("src"))
    }

    /// The file that each video of the text names in its `src`, if it does and
    /// holds nothing, such as a track, of its own.
    pub fn videos(&self) -> impl Iterator<Item = Option<&str>> {
        let elements = self.0.iter().filter_map(Node::element);
        elements
            .filter(|element| element.name == "video")
            .map(|video| {
                let file = video.attribute("src")?;
                video
                    .content
                    .iter()
                    .all(Node::is_white_space)
                    .then_some(file)
            })
    }

    /// Whether it holds a file: a picture, a sound, a video, or another object.
    #[must_use]
    pub fn has_files(&self) -> bool {
        let mut elements = self.0.iter().filter_map(Node::element);
        elements.any(|element| {
            ["audio", "img", "object", "picture", "video"]
                .iter()
                .any(|name| element.find(name).is_some())
        })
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
        let marks = |node: &Node| {
            let mut marks = Vec::new();
            collect_marks(slice::from_ref(node), None, false, &mut marks);
            !marks.is_empty()
        };
        let after = self.0.iter().skip_while(|node| !marks(node));
        after.filter_map(Node::element).any(plays)
    }

    /// The nodes with the words that stand in no block in a paragraph.
    pub(super) fn blocks(&self) -> Vec<Node> {
        let start = self.loose_words();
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
        let loose = self.loose_words();
        let start = if loose < self.0.len() {
            loose
        } else {
            self.0.iter().rposition(asks).unwrap_or(0)
        };
        let (before, question) = self.0.split_at(start);
        if question.iter().filter_map(Node::element).any(plays) {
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
        let mut words = String::new();
        collect_words(&self.0, &mut words);
        let mut title = String::new();
        for word in words.split_whitespace() {
            let room = MAX_TITLE_CHARACTERS.saturating_sub(title.chars().count());
            let separated = usize::from(!title.is_empty());
            if word.chars().count() + separated > room {
                if title.is_empty() {
                    // One word, or a text in a script without spaces.
                    title = word.chars().take(MAX_TITLE_CHARACTERS).collect();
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

    /// Where the words in no block begin: after the last block.
    fn loose_words(&self) -> usize {
        self.0.iter().rposition(is_block).map_or(0, |last| last + 1)
    }
}

impl Line {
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
        // White space around a block says nothing, and that around words
        // in none does not either.
        let blocks: Vec<bool> = nodes.iter().map(is_block).collect();
        let mut index = 0;
        nodes.retain(|node| {
            let beside_block =
                index == 0 || blocks[index - 1] || blocks.get(index + 1).copied().unwrap_or(true);
            index += 1;
            !(node.is_white_space() && beside_block)
        });
        // QTI takes this one inside another block alone.
        let mut elements = nodes.iter().filter_map(Node::element);
        if elements.any(|element| element.name == "details") {
            return Err(TextError::Element(
                "details outside another block".to_owned(),
            ));
        }
        let text = Self(nodes);
        let loose = text.loose_words();
        // A formula may stand between blocks as one of them does.
        let is_formula = |node: &Node| node.element().is_some_and(|element| element.name == "math");
        let nested = |node: &Node| {
            node.element()
                .is_some_and(|element| element.elements().any(plays))
        };
        if text.0.iter().any(nested) {
            return Err(TextError::NestedMedia);
        }
        if !text.0[..loose]
            .iter()
            .all(|node| is_block(node) || is_formula(node))
        {
            return Err(TextError::LooseWords);
        }
        let mut nodes = text.0;
        trim(&mut nodes[loose..]);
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
        if let Some(name) = nodes.iter().find_map(break_of_line) {
            return Err(TextError::NotOneLine(name.to_owned()));
        }
        trim(&mut nodes);
        nodes.retain(|node| !matches!(node, Node::Text(text) if text.is_empty()));
        if nodes.iter().all(Node::is_white_space) {
            return Err(TextError::Empty);
        }
        Ok(Self(nodes))
    }
}

/// The nodes of `markup`, of which `provatia-qti` reads each.
fn read(markup: &str) -> Result<Vec<Node>, TextError> {
    let described = Element::parse_content(markup)
        .map_err(|error| TextError::Markup(first_diagnostic(&error)))?;
    if let Some(name) = described.iter().find_map(foreign) {
        return Err(TextError::Element(name.to_owned()));
    }
    let mut pictures = 0;
    if let Some(picture) = described
        .iter()
        .find_map(|node| undescribed(node, &mut pictures))
    {
        return Err(TextError::Picture(picture));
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

/// What is wrong with markup, by the first diagnostic of `error`, without
/// its position, which counts the characters of a document around it.
fn first_diagnostic(error: &provatia_qti::DocumentError) -> String {
    error
        .diagnostics()
        .first()
        .map_or_default(|diagnostic| diagnostic.message().to_owned())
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
            is_empty: element.content.is_empty(),
            is_bare: element.attributes.len() == 1,
            is_nested,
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

/// Whether `node` stands on lines of its own.
fn is_block(node: &Node) -> bool {
    node.element()
        .is_some_and(|element| BLOCKS.contains(&element.name.as_str()))
}

/// Whether `element` is or holds a sound or a video.
fn plays(element: &Element) -> bool {
    element.find("audio").is_some() || element.find("video").is_some()
}

/// The name of the first element of `node` that no text of a question
/// holds: one of QTI itself, or a document included.
fn foreign(node: &Node) -> Option<&str> {
    let element = node.element()?;
    if element.name.starts_with("qti-") || element.name == "include" {
        return Some(&element.name);
    }
    element.content.iter().find_map(foreign)
}

/// The name of the first element of `node` that takes more than one line.
fn break_of_line(node: &Node) -> Option<&str> {
    let element = node.element()?;
    if element.name == "br" || BLOCKS.contains(&element.name.as_str()) {
        return Some(&element.name);
    }
    element.content.iter().find_map(break_of_line)
}

/// The number of the first picture of `node` that has no description, the
/// `pictures` before it counted.
fn undescribed(node: &Node, pictures: &mut usize) -> Option<usize> {
    let element = node.element()?;
    if element.name == "img" {
        *pictures += 1;
        return element.attribute("alt").is_none().then_some(*pictures);
    }
    element
        .content
        .iter()
        .find_map(|node| undescribed(node, pictures))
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
fn trim(nodes: &mut [Node]) {
    if let Some(Node::Text(text)) = nodes.first_mut() {
        *text = text.trim_start().to_owned();
    }
    if let Some(Node::Text(text)) = nodes.last_mut() {
        *text = text.trim_end().to_owned();
    }
}

/// Adds the words of `nodes` to `words`, those of two blocks apart, without
/// the annotations over them.
fn collect_words(nodes: &[Node], words: &mut String) {
    for node in nodes {
        match node {
            Node::Text(text) => words.push_str(text),
            Node::Element(element) if matches!(element.name.as_str(), "rt" | "rp") => {}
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
        let spaced: Text = " <p>One</p>\n <ul> <li>Two</li>\n</ul> Three? "
            .parse()
            .expect("a text");
        assert_eq!(spaced.to_string(), "<p>One</p><ul><li>Two</li></ul>Three?");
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
