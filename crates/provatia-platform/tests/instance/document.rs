//! A document read as a PDF reader reads it: the text of each structure
//! element in the order of the structure tree, the text of a marked-content
//! sequence being its replacement text where it has one (ISO 32000-1, 14.9.4),
//! and otherwise its glyphs through the `ToUnicode` map of their font (9.10.3).

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use hayro_syntax::Pdf;
use hayro_syntax::content::ops::TypedInstruction;
use hayro_syntax::object::{Array, Dict, Name, Number, Object, ObjectIdentifier, Stream};
use hayro_syntax::page::Page;

/// What a reader finds on a page of a document.
#[derive(Debug)]
pub(crate) struct Read {
    /// The title of the document (14.3.3).
    pub(crate) title: String,
    pub(crate) media_box: [f32; 4],
    /// The language of the document (14.9.2.1).
    pub(crate) language: Option<String>,
    /// Whether its catalog says that it is tagged (14.7.1).
    pub(crate) is_marked: bool,
    /// The structure elements, in the order of the structure tree, those
    /// that hold content with their text.
    pub(crate) elements: Vec<Element>,
    /// Each font drawn, by its name, and the bytes of its embedded file.
    pub(crate) fonts: BTreeSet<(String, usize)>,
    /// The strokes of its QR code: the row of each, and its columns.
    pub(crate) code: Vec<(usize, Range<usize>)>,
}

/// A structure element: its type, its language and alternate description
/// where it has them, and the text of the content it holds.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Element {
    pub(crate) kind: String,
    pub(crate) language: Option<String>,
    pub(crate) alt: Option<String>,
    pub(crate) text: String,
}

impl Read {
    /// What a reader finds on the one page of `bytes`.
    pub(crate) fn of(bytes: &[u8]) -> Self {
        let [page] = <[Self; 1]>::try_from(Self::each(bytes)).expect("one page");
        page
    }

    /// What a reader finds on each page of `bytes`, whose structure it reaches
    /// from the page.
    pub(crate) fn each(bytes: &[u8]) -> Vec<Self> {
        let pdf = Pdf::new(bytes.to_vec()).expect("a PDF document");
        let xref = pdf.xref();
        let catalog: Dict<'_> = xref.get(xref.root_id()).expect("a catalog");
        let title = pdf.metadata().title.as_deref().map(text_string);
        let title = title.expect("a title");
        let tree: Dict<'_> = catalog.get(b"StructTreeRoot").expect("a structure tree");
        let roots: Array<'_> = tree.get(b"K").expect("the roots of the structure");
        let roots: Vec<Dict<'_>> = roots.iter().collect();
        assert_eq!(roots.len(), pdf.pages().len());
        let pages = pdf.pages().iter().zip(roots);
        pages
            .map(|(page, root)| {
                assert_leads_to(&tree, page.raw(), &root);
                Self::on(page, &root, &catalog, title.clone())
            })
            .collect()
    }

    /// What a reader finds on `page`, the root of whose structure is `root`.
    fn on(page: &Page<'_>, root: &Dict<'_>, catalog: &Dict<'_>, title: String) -> Self {
        let rect = page.media_box();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a page's size has two decimals"
        )]
        let media_box = [rect.x0, rect.y0, rect.x1, rect.y1].map(|value| value as f32);
        let mut contents = Contents::default();
        let mut operations = page.typed_operations();
        while let Some(operation) = operations.next() {
            contents.apply(page.resources(), operation);
        }
        let mut elements = Vec::new();
        walk(&Object::Dict(root.clone()), &contents.texts, &mut elements);
        Self {
            title,
            media_box,
            language: catalog
                .get::<hayro_syntax::object::String<'_>>(b"Lang")
                .map(|lang| text_string(lang.as_bytes())),
            is_marked: catalog
                .get::<Dict<'_>>(b"MarkInfo")
                .and_then(|info| info.get::<bool>(b"Marked"))
                .unwrap_or(false),
            elements,
            fonts: contents.fonts.into_values().collect::<BTreeSet<_>>(),
            code: contents.code,
        }
    }
}

/// Fails unless the key of `page` in the parent tree of `tree` leads to
/// elements that hold content of that page and hang from `root` (14.7.4.4).
fn assert_leads_to(tree: &Dict<'_>, page: &Dict<'_>, root: &Dict<'_>) {
    let key: i64 = page.get(b"StructParents").expect("the key of the page");
    let parents: Dict<'_> = tree.get(b"ParentTree").expect("a parent tree");
    let parents: Array<'_> = parents.get(b"Nums").expect("its numbers");
    let parents: Vec<Object<'_>> = parents.iter().collect();
    let parents = parents.chunks(2).find_map(|pair| match pair {
        [Object::Number(number), Object::Array(parents)] if number.as_i64() == key => Some(parents),
        _ => None,
    });
    let parents: Vec<Dict<'_>> = parents.expect("the parents of the page").iter().collect();
    assert_ne!(parents.len(), 0);
    let identified = |dict: &Dict<'_>| dict.obj_id().expect("an object of its own");
    for mut element in parents {
        let on = element.get_ref(b"Pg").map(ObjectIdentifier::from);
        assert_eq!(on, Some(identified(page)));
        while let Some(parent) = element
            .get::<Dict<'_>>(b"P")
            .filter(|on| on.contains_key(b"S"))
        {
            element = parent;
        }
        assert_eq!(identified(&element), identified(root));
    }
}

/// The structure elements of `kids`, and of theirs, in order, with the
/// text of the marked content each holds by its MCID in `texts`.
fn walk(kids: &Object<'_>, texts: &HashMap<i64, String>, elements: &mut Vec<Element>) {
    match kids {
        Object::Array(array) => {
            for kid in array.iter::<Object<'_>>() {
                walk(&kid, texts, elements);
            }
        }
        Object::Dict(element) if element.contains_key(b"S") => {
            let kind = element
                .get::<Name<'_>>(b"S")
                .expect("a type")
                .as_str()
                .to_owned();
            let string = |key: &[u8]| {
                element
                    .get::<hayro_syntax::object::String<'_>>(key)
                    .map(|text| text_string(text.as_bytes()))
            };
            let index = elements.len();
            elements.push(Element {
                kind,
                language: string(b"Lang"),
                alt: string(b"Alt"),
                text: String::new(),
            });
            let mut held = String::new();
            if let Some(children) = element.get::<Object<'_>>(b"K") {
                let before = elements.len();
                content(&children, texts, &mut held);
                walk_elements(&children, texts, elements);
                // An element that holds only other elements is a group,
                // which a reader does not read as text of its own.
                if elements.len() > before && held.is_empty() {
                    elements.remove(index);
                    return;
                }
            }
            elements[index].text = held;
        }
        _ => {}
    }
}

/// The elements among `kids`.
fn walk_elements(kids: &Object<'_>, texts: &HashMap<i64, String>, elements: &mut Vec<Element>) {
    match kids {
        Object::Array(array) => {
            for kid in array.iter::<Object<'_>>() {
                walk_elements(&kid, texts, elements);
            }
        }
        Object::Dict(_) => walk(kids, texts, elements),
        _ => {}
    }
}

/// Appends to `held` the text of the marked content among `kids`: an MCID,
/// or a marked-content reference (14.7.4.2).
fn content(kids: &Object<'_>, texts: &HashMap<i64, String>, held: &mut String) {
    let mcid = match kids {
        Object::Array(array) => {
            for kid in array.iter::<Object<'_>>() {
                content(&kid, texts, held);
            }
            return;
        }
        Object::Number(number) => Some(number.as_i64()),
        Object::Dict(reference) if !reference.contains_key(b"S") => reference.get::<i64>(b"MCID"),
        _ => None,
    };
    if let Some(text) = mcid.and_then(|mcid| texts.get(&mcid)) {
        held.push_str(text);
    }
}

/// The text of the page's marked content, by MCID, as its operators draw
/// it, and the fonts they draw with.
#[derive(Default)]
struct Contents {
    texts: HashMap<i64, String>,
    fonts: HashMap<String, (String, usize)>,
    /// The `ToUnicode` map of each font, by its resource name, and the bytes
    /// of a code.
    maps: HashMap<String, (usize, HashMap<u32, String>)>,
    font: String,
    /// The marked-content sequences open, innermost last: each one's MCID,
    /// or its parent's, and its replacement text.
    open: Vec<(Option<i64>, Option<String>)>,
    /// The strokes drawn, which are those of the QR code alone.
    code: Vec<(usize, Range<usize>)>,
}

impl Contents {
    fn apply(
        &mut self,
        resources: &hayro_syntax::page::Resources<'_>,
        operation: TypedInstruction<'_, '_>,
    ) {
        match operation {
            TypedInstruction::TextFont(font) => {
                let name = font.0.as_str().to_owned();
                if !self.maps.contains_key(&name) {
                    let dict = resources.get_font(font.0).expect("a font of the page");
                    self.maps.insert(name.clone(), to_unicode(&dict));
                    self.fonts.insert(name.clone(), embedded(&dict));
                }
                self.font = name;
            }
            TypedInstruction::BeginMarkedContentWithProperties(marked) => {
                let parent = self.open.last().and_then(|(mcid, _)| *mcid);
                let (mcid, actual) = match marked.1 {
                    Object::Dict(properties) => (
                        properties.get::<i64>(b"MCID").or(parent),
                        properties
                            .get::<hayro_syntax::object::String<'_>>(b"ActualText")
                            .map(|text| text_string(text.as_bytes())),
                    ),
                    _ => (parent, None),
                };
                self.open.push((mcid, actual));
            }
            TypedInstruction::BeginMarkedContent(_) => {
                let parent = self.open.last().and_then(|(mcid, _)| *mcid);
                self.open.push((parent, None));
            }
            TypedInstruction::EndMarkedContent(_) => {
                let (mcid, actual) = self.open.pop().expect("an open sequence");
                let replaced = self.open.iter().any(|(_, actual)| actual.is_some());
                if let (Some(mcid), Some(actual), false) = (mcid, actual, replaced) {
                    self.texts.entry(mcid).or_default().push_str(&actual);
                }
            }
            TypedInstruction::MoveTo(from) => {
                self.code.push((module(from.1), module(from.0)..0));
            }
            TypedInstruction::LineTo(to) => {
                let (_, stroke) = self.code.last_mut().expect("a stroke begun");
                stroke.end = module(to.0);
            }
            TypedInstruction::ShowText(shown) => self.show(shown.0.as_bytes()),
            TypedInstruction::ShowTexts(shown) => {
                for item in shown.0.iter::<Object<'_>>() {
                    if let Object::String(text) = item {
                        self.show(text.as_bytes());
                    }
                }
            }
            _ => {}
        }
    }

    /// Adds the text of the codes `bytes` to the sequence open, unless a
    /// sequence around it gives its replacement text.
    fn show(&mut self, bytes: &[u8]) {
        if self.open.iter().any(|(_, actual)| actual.is_some()) {
            return;
        }
        let mcid = self
            .open
            .last()
            .and_then(|(mcid, _)| *mcid)
            .expect("text in marked content");
        let (width, map) = &self.maps[&self.font];
        let text: String = bytes
            .chunks(*width)
            .map(|code| {
                let code = code
                    .iter()
                    .fold(0, |code, byte| code << 8 | u32::from(*byte));
                map.get(&code)
                    .cloned()
                    .unwrap_or_else(|| panic!("code {code:x} has no text"))
            })
            .collect();
        self.texts.entry(mcid).or_default().push_str(&text);
    }
}

/// The module of a QR code that `at` is in.
fn module(at: Number) -> usize {
    usize::try_from(at.as_i64()).expect("a place in the code")
}

/// The name and the bytes of the embedded file of the font `font`, of its
/// descendant font where it is composite (9.7).
fn embedded(font: &Dict<'_>) -> (String, usize) {
    let name = font
        .get::<Name<'_>>(b"BaseFont")
        .map_or_else(String::new, |name| name.as_str().to_owned());
    let descriptor = font
        .get::<Array<'_>>(b"DescendantFonts")
        .and_then(|fonts| fonts.iter::<Dict<'_>>().next())
        .unwrap_or_else(|| font.clone())
        .get::<Dict<'_>>(b"FontDescriptor")
        .expect("a font descriptor");
    let file = [b"FontFile2".as_slice(), b"FontFile3", b"FontFile"]
        .iter()
        .find_map(|key| descriptor.get::<Stream<'_>>(key))
        .expect("an embedded font");
    (name, file.decoded().expect("a decoded font").len())
}

/// The `ToUnicode` map of `font` (9.10.3): the bytes of a code, from its
/// code space, and the text of each code, from its `bfchar` and `bfrange`
/// entries.
fn to_unicode(font: &Dict<'_>) -> (usize, HashMap<u32, String>) {
    let stream = font
        .get::<Stream<'_>>(b"ToUnicode")
        .expect("a ToUnicode map");
    let map = String::from_utf8_lossy(&stream.decoded().expect("a decoded map")).into_owned();
    let hex = |text: &str| -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&text[at..at + 2], 16).expect("hexadecimal"))
            .collect()
    };
    let code = |text: &str| {
        hex(text)
            .iter()
            .fold(0, |code, byte| code << 8 | u32::from(*byte))
    };
    let utf16 = |text: &str| {
        let units: Vec<u16> = hex(text)
            .chunks(2)
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        String::from_utf16(&units).expect("UTF-16")
    };
    let strings = |section: &str| -> Vec<Vec<String>> {
        map.split(&format!("begin{section}"))
            .skip(1)
            .flat_map(|block| {
                block
                    .split(&format!("end{section}"))
                    .next()
                    .expect("a block")
                    .lines()
                    .map(|line| {
                        line.split(['<', '>', '[', ']', ' '])
                            .filter(|part| !part.is_empty())
                            .map(str::to_owned)
                            .collect::<Vec<_>>()
                    })
                    .filter(|parts| !parts.is_empty())
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    let width = strings("codespacerange")
        .first()
        .map_or(2, |range| range[0].len() / 2);
    let mut codes = HashMap::new();
    for entry in strings("bfchar") {
        codes.insert(code(&entry[0]), utf16(&entry[1]));
    }
    for entry in strings("bfrange") {
        let (low, high) = (code(&entry[0]), code(&entry[1]));
        for (offset, source) in (low..=high).enumerate() {
            let text = if entry.len() > 3 {
                utf16(&entry[2 + offset])
            } else {
                let first = utf16(&entry[2]);
                let mut units: Vec<u16> = first.encode_utf16().collect();
                let last = units.last_mut().expect("a unit");
                *last += u16::try_from(offset).expect("a small range");
                String::from_utf16(&units).expect("UTF-16")
            };
            codes.insert(source, text);
        }
    }
    (width, codes)
}

/// A text string (7.9.2.2): UTF-16BE after its byte order mark, or
/// otherwise in `PDFDocEncoding`, whose printable ASCII is ASCII.
fn text_string(bytes: &[u8]) -> String {
    match bytes {
        [0xFE, 0xFF, rest @ ..] => {
            let units: Vec<u16> = rest
                .chunks(2)
                .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                .collect();
            String::from_utf16(&units).expect("UTF-16")
        }
        _ => bytes.iter().map(|byte| char::from(*byte)).collect(),
    }
}
