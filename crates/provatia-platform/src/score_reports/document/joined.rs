//! One PDF document of many pages, joined of documents of one page each as
//! they are drawn and sent, so that an instance holds one page of it and never
//! the whole: krilla holds every page of a document until its last.
//!
//! The objects of each document follow those of the ones before it under
//! numbers of their own (ISO 32000-1, 7.3.10), all but the two that every page
//! hangs from, the tree of the pages and that of the structure, which end the
//! whole. A section of the cross-reference table is written after some
//! thousands of objects, each leading to the one before it (7.5.6), so that of
//! a page sent a few numbers alone are kept.

use std::fmt::Write as _;
use std::mem::take;

/// The numbers of the tree of the pages and of that of the structure, here and
/// in each document that krilla writes.
const PAGES: usize = 1;
const STRUCTURE: usize = 2;
/// What a document has one of, which krilla numbers last: its information, its
/// metadata, and its catalog.
const ENDS: usize = 3;
/// The objects after which a section of the table is written, those of some
/// 70 reports, so that a reader has few sections to follow.
const OBJECTS_A_SECTION: usize = 4_096;
/// How many pages the metadata of a document of one says it has.
const ONE_PAGE: &[u8] = b"<xmpTPg:NPages>1</xmpTPg:NPages>";
/// The bytes of a line of the table (7.5.4).
const LINE: usize = 20;

/// A document that is being written.
#[derive(Debug, Default)]
pub(crate) struct Joined {
    /// The bytes and the pages written.
    length: usize,
    count: usize,
    /// The number of the next object, and the lines of the table for those
    /// before it that no section holds yet.
    next: usize,
    lines: String,
    /// What each trailer says: the catalog and the information of the whole,
    /// and where the last section of the table begins.
    ends: String,
    previous: String,
    /// The pages, and the roots of their structure, those that lead before the
    /// others, and the parents of the marked content of each.
    pages: [String; 2],
    roots: [String; 2],
    parents: String,
}

impl Joined {
    /// Whether no page was added.
    pub(crate) fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Adds `document`, of one page, which stands before every page that does
    /// not `lead`, and returns the bytes that the whole goes on with. The
    /// first one added gives the whole its title and its language.
    pub(crate) fn add(&mut self, document: &[u8], leads: bool) -> Vec<u8> {
        self.join(document, usize::from(!leads))
            .expect("krilla writes a document of one tagged page as this reads it")
    }

    fn join(&mut self, document: &[u8], part: usize) -> Option<Vec<u8>> {
        let (head, objects, trailer) = read(document)?;
        let [catalog, information] = [referred(trailer, b"/Root")?, referred(trailer, b"/Info")?];
        let root = objects.get(catalog - 1)?;
        let ends = [catalog, information, referred(root, b"/Metadata")?];
        if referred(root, b"/Pages")? != PAGES
            || referred(root, b"/StructTreeRoot")? != STRUCTURE
            || ends.iter().any(|number| number + ENDS <= objects.len())
        {
            return None;
        }
        let is_first = self.is_empty();
        if is_first {
            self.next = STRUCTURE + 1;
        }
        let next = self.next;
        let place = |number: usize| match number {
            PAGES | STRUCTURE => number,
            _ => next + number - STRUCTURE - 1,
        };
        let mut out = Vec::with_capacity(document.len());
        if self.lines.len() >= LINE * OBJECTS_A_SECTION {
            self.list(next, &mut out);
        }
        if is_first {
            out.extend_from_slice(head);
            let [catalog, information] = [catalog, information].map(place);
            self.ends = format!("/Root {catalog} 0 R/Info {information} 0 R");
        }
        let kept = objects.len() - if is_first { 0 } else { ENDS };
        for object in objects.get(STRUCTURE..kept)? {
            self.line(out.len());
            out.extend_from_slice(format!("{} 0 obj", self.next).as_bytes());
            copy(object, place, self.count, &mut out)?;
            self.next += 1;
        }
        if is_first {
            // Its metadata becomes that of the whole, which is sent before its
            // pages are counted. Spaces mean nothing between the elements, and
            // keep the length that the stream states.
            let mut parts = out.windows(ONE_PAGE.len());
            let at = parts.rposition(|part| part == ONE_PAGE)?;
            out[at..at + ONE_PAGE.len()].fill(b' ');
        }
        let page = place(referred(objects[PAGES - 1], b"/Kids")?);
        let root = place(referred(objects[STRUCTURE - 1], b"/K")?);
        let parents = place(referred(objects[STRUCTURE - 1], b"/Nums")?);
        let _ = write!(self.pages[part], "{page} 0 R ");
        let _ = write!(self.roots[part], "{root} 0 R ");
        let _ = write!(self.parents, "{} {parents} 0 R ", self.count);
        self.count += 1;
        self.length += out.len();
        Some(out)
    }

    /// The bytes that end the whole, which has a page.
    pub(crate) fn finish(mut self) -> Vec<u8> {
        let mut out = Vec::new();
        self.list(self.next, &mut out);
        let (count, parents) = (self.count, take(&mut self.parents));
        let trees = [
            format!("/Pages/Count {count}/Kids[{}]", self.pages.concat()),
            format!(
                "/StructTreeRoot/K[{}]/ParentTree<</Nums[{parents}]>>/ParentTreeNextKey {count}",
                self.roots.concat()
            ),
        ];
        self.lines.push_str("0000000000 65535 f\r\n");
        for (tree, number) in trees.iter().zip(PAGES..) {
            self.line(out.len());
            let tree = format!("{number} 0 obj\n<</Type{tree}>>\nendobj\n");
            out.extend_from_slice(tree.as_bytes());
        }
        self.list(STRUCTURE + 1, &mut out);
        out
    }

    /// Adds the line of the object that begins `after` the bytes written.
    fn line(&mut self, after: usize) {
        let _ = write!(self.lines, "{:010} 00000 n\r\n", self.length + after);
    }

    /// Writes to `out` the section of the table that holds the lines not
    /// written yet, of the objects before `next`, with its trailer.
    fn list(&mut self, next: usize, out: &mut Vec<u8>) {
        let start = self.length + out.len();
        let lines = take(&mut self.lines);
        let count = lines.len() / LINE;
        let trailer = format!("<</Size {}{}{}>>", self.next, self.ends, self.previous);
        let first = next - count;
        let section = format!("xref\n{first} {count}\n{lines}trailer\n{trailer}\n");
        out.extend_from_slice(section.as_bytes());
        out.extend_from_slice(format!("startxref\n{start}\n%%EOF\n").as_bytes());
        self.previous = format!("/Prev {start}");
    }
}

/// What stands before the first object of a document, its objects in the order
/// of their numbers, from 1, each from its word `obj` on, and its trailer.
type Parts<'a> = (&'a [u8], Vec<&'a [u8]>, &'a [u8]);

/// The parts of `document`.
fn read(document: &[u8]) -> Option<Parts<'_>> {
    let end = document.windows(9).rposition(|word| word == b"startxref")?;
    let start = integer(Tokens(&document[end..]).nth(2)?)?;
    let mut table = Tokens(document.get(start..)?);
    // `xref`, `0`, and how many lines follow, after white space each.
    let count = integer(table.nth(4)?)?;
    table.next()?;
    let (lines, trailer) = table.0.split_at_checked(LINE * count)?;
    // The first line is of no object.
    let offsets = lines.as_chunks::<LINE>().0.iter().skip(1);
    let offsets: Vec<usize> = offsets
        .map(|line| integer(&line[..10]))
        .collect::<Option<_>>()?;
    let objects = offsets.iter().map(|&offset| {
        let mut object = Tokens(document.get(offset..)?);
        // `12 0 obj`, with its white space.
        object.nth(4)?;
        Some(object.0)
    });
    let head = document.get(..*offsets.iter().min()?)?;
    Some((head, objects.collect::<Option<_>>()?, trailer))
}

/// Copies `object`, from its word `obj` on, to `out`: each object it refers to
/// at its `place`, and, of a page, `page` as the key of the parents of its
/// marked content (14.7.4.4).
fn copy(
    object: &[u8],
    place: impl Fn(usize) -> usize,
    page: usize,
    out: &mut Vec<u8>,
) -> Option<()> {
    let mut tokens = Tokens(object);
    let mut length = 0;
    loop {
        if let Some(number) = tokens.reference() {
            out.extend_from_slice(format!("{} 0 R", place(number)).as_bytes());
            continue;
        }
        let token = tokens.next()?;
        out.extend_from_slice(token);
        match token {
            b"/Length" => length = integer(tokens.clone().nth(1)?)?,
            b"/StructParents" => {
                tokens.nth(1)?;
                out.extend_from_slice(format!(" {page}").as_bytes());
            }
            b"stream" => {
                // Its bytes stand after the end of the line.
                let (held, rest) = tokens.0.split_at_checked(1 + length)?;
                out.extend_from_slice(held);
                tokens.0 = rest;
            }
            b"endobj" => {
                out.push(b'\n');
                return Some(());
            }
            _ => {}
        }
    }
}

/// The first object that `object` refers to after its name `key`.
fn referred(object: &[u8], key: &[u8]) -> Option<usize> {
    let mut tokens = Tokens(object);
    tokens.find(|&token| token == key)?;
    loop {
        if let Some(number) = tokens.reference() {
            return Some(number);
        }
        tokens.next()?;
    }
}

/// The whole number that `token` is.
fn integer(token: &[u8]) -> Option<usize> {
    std::str::from_utf8(token).ok()?.parse().ok()
}

/// The tokens of PDF objects (7.2 and 7.3). A string is one, whatever it holds,
/// and so is the white space between two others.
#[derive(Clone)]
struct Tokens<'a>(&'a [u8]);

impl Tokens<'_> {
    /// Goes past the reference that comes next, such as `12 0 R` (7.3.10), and
    /// returns the number of its object.
    fn reference(&mut self) -> Option<usize> {
        let mut ahead = self.clone();
        let number = integer(ahead.next()?)?;
        let [_, generation, _, last] = [(); 4].map(|()| ahead.next());
        if generation != Some(b"0") || last != Some(b"R") {
            return None;
        }
        *self = ahead;
        Some(number)
    }
}

impl<'a> Iterator for Tokens<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        let bytes = self.0;
        let is_regular = |byte: &&u8| !b"\0\t\n\x0c\r ()<>[]{}/%".contains(byte);
        let length = match bytes {
            [b'(', ..] => string(bytes)?,
            [b'<', b'<', ..] | [b'>', b'>', ..] => 2,
            [b'<', ..] => 1 + bytes.iter().position(|&byte| byte == b'>')?,
            [b'/', name @ ..] => 1 + name.iter().take_while(is_regular).count(),
            _ => {
                let spaces = bytes.iter().take_while(|byte| byte.is_ascii_whitespace());
                let regular = bytes.iter().take_while(is_regular);
                spaces.count().max(regular.count()).max(1)
            }
        };
        let (token, rest) = bytes.split_at_checked(length)?;
        self.0 = rest;
        Some(token)
    }
}

/// The length of the string that `bytes` begin with, from its parenthesis to
/// the one that closes it: it holds pairs of others, and any after a backslash
/// (7.3.4.2).
fn string(bytes: &[u8]) -> Option<usize> {
    let mut open = 0;
    let mut is_escaped = false;
    for (index, byte) in bytes.iter().enumerate() {
        match byte {
            _ if is_escaped => is_escaped = false,
            b'\\' => is_escaped = true,
            b'(' => open += 1,
            b')' => open -= 1,
            _ => {}
        }
        if open == 0 {
            return Some(index + 1);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What an object refers to stands outside its strings, its names, and the
    /// bytes of its stream.
    #[test]
    fn a_reference_is_led_to_its_place_and_what_only_looks_like_one_stays() {
        let object = br"
<</T(12 0 R (3 0 R) \) \\\( 4 0 R endobj) /A[<31 20302052>7 0 R 8 0 R/N0 9 0 R]
/StructParents 0/Length 24/W[1 0 0 5 0 R]>>
stream
 6 0 R endstream endobj
endstream
endobj
7 0 obj";
        let mut out = Vec::new();

        copy(object, |number| 100 + number, 5, &mut out).expect("an object");

        let expected = br"
<</T(12 0 R (3 0 R) \) \\\( 4 0 R endobj) /A[<31 20302052>107 0 R 108 0 R/N0 109 0 R]
/StructParents 5/Length 24/W[1 0 0 105 0 R]>>
stream
 6 0 R endstream endobj
endstream
endobj
";
        assert_eq!(
            String::from_utf8_lossy(&out),
            String::from_utf8_lossy(expected)
        );
    }
}
