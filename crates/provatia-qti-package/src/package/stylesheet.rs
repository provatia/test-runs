//! The URLs by which a stylesheet has a browser load files, and those that
//! make it request something from another host, found by the tokens of CSS
//! Syntax Module Level 3.

use std::collections::BTreeSet;
use std::str::Chars;

use provatia_qti::excerpt;
use provatia_qti::xml::{Element, Node};

use crate::archive::PackagedFile;
use crate::path::{Base, PackagePath, as_browsers_read, package_path};
use crate::rejection::PackageFailure;

/// The bytes of a stylesheet at most, 2 MiB. Reading one takes ten times as
/// many of memory, since a byte that is no UTF-8 becomes three, and a long name
/// or URL is copied twice.
pub const MAX_STYLESHEET_BYTES: u64 = 2 * 1024 * 1024;

/// Passes to `found` what [`read_urls`] finds in the stylesheet `file`, whether
/// a document or a module applies it, or why no package may hold it at all.
pub(super) fn read(file: &PackagedFile, mut found: impl FnMut(Result<&str, PackageFailure>)) {
    if file.size() > MAX_STYLESHEET_BYTES {
        return found(Err(PackageFailure::StylesheetTooLarge));
    }
    let bytes = file.bytes();
    match encoding_other_than_utf_8(&bytes) {
        Some(encoding) => found(Err(PackageFailure::StylesheetEncoding {
            encoding: excerpt(&encoding),
        })),
        None => read_urls(&bytes, found),
    }
}

/// The paths of the files that the stylesheet `bytes` at `path` names, each
/// once, whether or not a file is there: what a browser that applies the
/// stylesheet loads by a path from it. `None` when it names more than `most`,
/// or `path` is not a package path by the rules of [`package_path`].
///
/// ```
/// use provatia_qti_package::stylesheet_files;
///
/// let css = b"@import 'print.css'; h1 { background: url(../images/mars.png) }";
/// let named = stylesheet_files("styles/planets.css", css, 2).expect("two files are named");
/// assert!(named.iter().map(|file| file.as_str()).eq(["images/mars.png", "styles/print.css"]));
/// assert_eq!(stylesheet_files("styles/planets.css", css, 1), None);
/// ```
#[must_use]
pub fn stylesheet_files(path: &str, bytes: &[u8], most: usize) -> Option<BTreeSet<PackagePath>> {
    let base = Base::of(&package_path(path)?);
    let mut named = BTreeSet::new();
    read_urls(bytes, |url| {
        if named.len() <= most {
            named.extend(url.ok().and_then(|url| base.resolve(url)));
        }
    });
    (named.len() <= most).then_some(named)
}

/// The attributes that hold CSS: `style`, and those of SVG that may name a
/// file.
const STYLE_ATTRIBUTES: [&str; 10] = [
    "clip-path",
    "cursor",
    "fill",
    "filter",
    "marker-end",
    "marker-mid",
    "marker-start",
    "mask",
    "stroke",
    "style",
];

/// Passes to `reject` why no package may hold a style that `element` or an
/// element inside it holds, as content kept as written may.
pub(super) fn check_styles(element: &Element, reject: &mut impl FnMut(PackageFailure)) {
    for attribute in &element.attributes {
        let name = &attribute.name.local;
        if STYLE_ATTRIBUTES
            .iter()
            .any(|style| name.eq_ignore_ascii_case(style))
        {
            check_urls(attribute.value.as_bytes(), reject);
        }
    }
    for node in &element.content {
        match node {
            Node::Element(child) => check_styles(child, reject),
            Node::Text { text, .. } if element.name.local.eq_ignore_ascii_case("style") => {
                check_urls(text.as_bytes(), reject);
            }
            Node::Text { .. } => {}
        }
    }
}

/// Passes to `reject` each failure that [`read_urls`] finds in `bytes`.
fn check_urls(bytes: &[u8], reject: &mut impl FnMut(PackageFailure)) {
    read_urls(bytes, |url| {
        if let Err(failure) = url {
            reject(failure);
        }
    });
}

/// Passes to `found` each URL in the stylesheet `bytes` that names a file, its
/// escapes resolved, as a browser reads it, or the failure of one by which a
/// browser may request something from another host. The URLs are that of each
/// `url()`, and that of each string, by which an `@import` or a function such
/// as `image-set()` names a file. A string counts even outside of these, since
/// a custom property may carry it into such a function, but for one that an
/// attribute selector compares, one that `content` shows, and that of
/// `@namespace`, whose URL names no file.
fn read_urls(bytes: &[u8], mut found: impl FnMut(Result<&str, PackageFailure>)) {
    let text = decoded(bytes);
    let mut stylesheet = Tokens(text.chars());
    // The property, or the at-rule with its `@`, whose value comes next.
    let mut property = String::new();
    // Each `(` and `[` that is yet to be closed.
    let mut open = Vec::new();
    while let Some(character) = stylesheet.0.next() {
        let (url, is_string, opens_part) = match character {
            '/' if stylesheet.skip("*") => {
                stylesheet.skip_comment();
                continue;
            }
            // The `<!--` a stylesheet may hold is no part of the name after it.
            '<' if stylesheet.skip("!--") => continue,
            ';' | '{' | '}' => {
                property.clear();
                continue;
            }
            '@' => {
                property = format!("@{}", stylesheet.name().to_ascii_lowercase());
                continue;
            }
            '(' | '[' => {
                open.push(character);
                continue;
            }
            // One that closes nothing means nothing.
            ')' | ']' => {
                let opening = if character == ')' { '(' } else { '[' };
                open.pop_if(|innermost| *innermost == opening);
                continue;
            }
            // `image-set()` takes a string for a URL.
            '"' | '\'' => {
                let string = stylesheet.string(character);
                if open.last() == Some(&'[') || open.is_empty() && property == "content" {
                    continue;
                }
                let opens_part = property.starts_with("--") || property.contains("mask");
                (string, true, opens_part)
            }
            _ => {
                let Some(first) = stylesheet.name_character(character) else {
                    continue;
                };
                let name = format!("{first}{}", stylesheet.name()).to_ascii_lowercase();
                if name != "url" || !stylesheet.skip("(") {
                    if property.is_empty() {
                        property = name;
                    }
                    continue;
                }
                open.push('(');
                (stylesheet.url(), false, opens_parts(&property))
            }
        };
        if property == "@namespace" {
            continue;
        }
        let read = as_browsers_read(&url);
        let (file, part) = read.split_once('#').unzip();
        // The name of a file has a dot, written or escaped, and a `data:` URL
        // a colon, unlike a string such as `Question #1`.
        let is_name = file.unwrap_or(&read).contains(['.', '%', ':']);
        if reaches_another_host(&read) {
            found(Err(PackageFailure::ExternalAsset { url: excerpt(&url) }));
        } else if opens_part && part.is_some() && is_name {
            found(Err(PackageFailure::PartOfImage { url: excerpt(&url) }));
        } else if is_name || !is_string {
            found(Ok(&read));
        }
    }
}

/// Whether a browser may open the file as a document of which `property`
/// names a part, as `filter: url(halo.svg#soft)` does. Firefox does so for a
/// filter, a mask, or a shape, and follows the imports of the stylesheets
/// that the file holds. An at-rule and the properties here take an image, a
/// font, or a stylesheet, which loads nothing itself.
fn opens_parts(property: &str) -> bool {
    let shows = ["@", "background", "border-image", "list-style"];
    !shows.iter().any(|start| property.starts_with(start))
        && !matches!(property, "content" | "cursor" | "src")
}

/// The encoding that the `@charset` of the stylesheet `bytes` names, unless
/// it is UTF-8. In another, such as ISO-2022-JP or Shift JIS, a browser may
/// read the name of another host where UTF-8 holds none. CSS Syntax Module
/// Level 3, section 3.2, looks for these very bytes in the first 1,024.
fn encoding_other_than_utf_8(bytes: &[u8]) -> Option<String> {
    let declared = bytes
        .get(..1_024)
        .unwrap_or(bytes)
        .strip_prefix(b"@charset \"")?;
    let end = declared.windows(2).position(|pair| pair == b"\";")?;
    let name = String::from_utf8_lossy(declared.get(..end)?);
    let label = name.trim_matches(|character: char| character.is_ascii_whitespace());
    let is_utf_8 = ["utf-8", "utf8"]
        .iter()
        .any(|utf_8| label.eq_ignore_ascii_case(utf_8));
    (!is_utf_8).then(|| name.into_owned())
}

/// The text of a stylesheet: UTF-16 where a byte order mark says so, which a
/// browser follows before anything else, and otherwise UTF-8.
fn decoded(bytes: &[u8]) -> String {
    let unit: fn([u8; 2]) -> u16 = match bytes.get(..2) {
        Some([0xfe, 0xff]) => u16::from_be_bytes,
        Some([0xff, 0xfe]) => u16::from_le_bytes,
        _ => return String::from_utf8_lossy(bytes).into_owned(),
    };
    let units = bytes.as_chunks().0.iter().map(|pair| unit(*pair));
    char::decode_utf16(units)
        .map(|character| character.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// Whether `url`, as a browser reads it, may make it request something from
/// another host than the one it loaded the stylesheet from. A `data:` URL
/// does when it is itself a stylesheet, whose imports a browser follows.
/// Browsers take other types than `text/css` for one, such as `*/*`, so every
/// type counts but those of images and fonts, and the plain text that a URL
/// without a type is.
fn reaches_another_host(url: &str) -> bool {
    let (scheme, rest) = url.split_once(':').unwrap_or_default();
    match scheme.to_ascii_lowercase().as_str() {
        "http" | "https" | "ftp" => true,
        "data" => {
            let media_type = rest.split([';', ',']).next().unwrap_or_default();
            let media_type = media_type.trim().to_ascii_lowercase();
            media_type.split_once('/').is_some_and(|(kind, name)| {
                // Fonts had such names before they had a kind of their own.
                let is_font =
                    kind == "application" && (name.contains("font") || name == "octet-stream");
                !(is_font || matches!(kind, "image" | "font"))
            })
        }
        _ => url.strip_prefix("//").is_some_and(|host| !host.is_empty()),
    }
}

/// Whether CSS counts `character` as a newline.
fn is_newline(character: char) -> bool {
    matches!(character, '\n' | '\r' | '\x0c')
}

/// Whether CSS counts `character` as whitespace.
fn is_whitespace(character: char) -> bool {
    is_newline(character) || matches!(character, '\t' | ' ')
}

/// What is left of a stylesheet to read.
struct Tokens<'c>(Chars<'c>);

impl Tokens<'_> {
    /// Passes over `text` if it comes next. Returns whether it did.
    fn skip(&mut self, text: &str) -> bool {
        let rest = self.0.as_str().strip_prefix(text);
        if let Some(rest) = rest {
            self.0 = rest.chars();
        }
        rest.is_some()
    }

    /// Passes over the rest of a comment, to the end of a stylesheet that does
    /// not close it.
    fn skip_comment(&mut self) {
        let rest = self.0.as_str().split_once("*/");
        self.0 = rest.map_or("", |(_, rest)| rest).chars();
    }

    /// The character of a name that `character`, just read, is or, as `\`,
    /// begins the escape of; `None` for one no name holds.
    fn name_character(&mut self, character: char) -> Option<char> {
        match character {
            '\\' if !self.0.as_str().starts_with(is_newline) => Some(self.escaped()),
            '-' | '_' | '\0' => Some(character),
            _ => (character.is_ascii_alphanumeric() || !character.is_ascii()).then_some(character),
        }
    }

    /// The name, or the rest of one, that comes next, which may be empty.
    fn name(&mut self) -> String {
        let mut name = String::new();
        loop {
            let before = self.0.clone();
            let next = self.0.next();
            let Some(character) = next.and_then(|next| self.name_character(next)) else {
                self.0 = before;
                return name;
            };
            name.push(character);
        }
    }

    /// The character an escape stands for, its `\` read.
    fn escaped(&mut self) -> char {
        let rest = self.0.as_str();
        let length = rest
            .bytes()
            .take(6)
            .take_while(u8::is_ascii_hexdigit)
            .count();
        let (digits, after) = rest.split_at(length);
        if digits.is_empty() {
            return self.0.next().unwrap_or(char::REPLACEMENT_CHARACTER);
        }
        self.0 = after.chars();
        if !self.skip("\r\n") && self.0.as_str().starts_with(is_whitespace) {
            self.0.next();
        }
        u32::from_str_radix(digits, 16)
            .ok()
            .and_then(char::from_u32)
            .unwrap_or(char::REPLACEMENT_CHARACTER)
    }

    /// The value of the string that `quote`, just read, begins, up to the
    /// quote or the newline that ends it.
    fn string(&mut self, quote: char) -> String {
        let mut value = String::new();
        while let Some(character) = self.0.next() {
            match character {
                _ if character == quote || is_newline(character) => break,
                '\\' if self.skip("\r\n") => {}
                '\\' if self.0.as_str().starts_with(is_newline) => {
                    self.0.next();
                }
                '\\' => value.push(self.escaped()),
                _ => value.push(character),
            }
        }
        value
    }

    /// The URL of the `url(` just read, up to the quote that ends it or before
    /// the `)`.
    fn url(&mut self) -> String {
        self.0 = self.0.as_str().trim_start_matches(is_whitespace).chars();
        for (quote, written) in [('"', "\""), ('\'', "'")] {
            if self.skip(written) {
                return self.string(quote);
            }
        }
        let mut url = String::new();
        while !self.0.as_str().starts_with(')')
            && let Some(character) = self.0.next()
        {
            url.push(if character == '\\' {
                self.escaped()
            } else {
                character
            });
        }
        url
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The URLs for which the stylesheet `bytes` is rejected.
    fn found(bytes: impl AsRef<[u8]>) -> Vec<String> {
        let mut urls = Vec::new();
        read_urls(bytes.as_ref(), |url| match url {
            Ok(_) => {}
            Err(PackageFailure::ExternalAsset { url }) => urls.push(url),
            Err(PackageFailure::PartOfImage { url }) => urls.push(format!("part {url}")),
            Err(other) => panic!("{other} is no failure of a URL"),
        });
        urls
    }

    #[test]
    fn a_stylesheet_names_the_file_of_each_url_and_of_each_string_with_a_dot() {
        for (text, files) in [
            ("@import 'print.css';", &["styles/print.css"][..]),
            ("@import url(print.css) print;", &["styles/print.css"]),
            ("p { background: url(../mars) }", &["mars"]),
            (
                "p { background: url('../red%20planet.png?v=2#north') }",
                &["red planet.png"],
            ),
            (
                "p { background: image-set('mars.png' 1x, \"mars%2Epng\" 2x, url(phobos.png) 3x) }",
                &["styles/mars.png", "styles/phobos.png"],
            ),
            (
                "p { --picture: 'mars.png'; background: image-set(var(--picture) 1x) }",
                &["styles/mars.png"],
            ),
            (
                "@font-face { font-family: 'Red Planet'; src: local('Mars'), url(mars.woff2) format('woff2') }",
                &["styles/mars.woff2"],
            ),
            ("p::before { content: '\\f101'; }", &[]),
            ("p { background: url(data:image/png;base64,AAAA) }", &[]),
            ("p { background: url(../../mars.png), url(/mars.png) }", &[]),
            ("@import 'https://other.example/mars.css';", &[]),
        ] {
            let named = stylesheet_files("styles/planets.css", text.as_bytes(), 2)
                .expect("at most two files are named");
            let named: Vec<&str> = named.iter().map(PackagePath::as_str).collect();
            assert_eq!(named, files, "{text}");
        }
    }

    #[test]
    fn each_form_by_which_css_names_a_file_at_another_host_is_found() {
        for text in [
            "@import 'https://other.example/a.css';",
            "@import url(https://other.example/a.css) print;",
            "p { background: url( \"https://other.example/a.css\" ) }",
            "p { background: URL(https://other.example/a.css) }",
            "p { background: image-set('https://other.example/a.css' 1x) }",
            "p { --picture: 'https://other.example/a.css'; background: image-set(var(--picture) 1x) }",
            "p { background: \\75 rl(https://other.example/a.css) }",
            "p { background: url(\\68 ttps://other.example/a.css) }",
            "p { background: url('ht\\\ntps://other.example/a.css') }",
            "<!--url(https://other.example/a.css)-->",
            "p { width: 5%url(https://other.example/a.css) }",
            "/* a \" quote */ p { background: url(https://other.example/a.css) }",
            "p { content: \"a\n} p { background: url(https://other.example/a.css) }",
            "p { font: 1em/2 serif; background: url(https://other.example/a.css) }",
            "p { background: \\000075rl(https://other.example/a.css) }",
            "p { background: \\\nurl(https://other.example/a.css) }",
            "p { background: url('ht\\\r\ntps://other.example/a.css') }",
            "p { background: url(\t\"https://other.example/a.css\"\t) }",
            "p { background: url(\n\"https://other.example/a.css\"\n) }",
            "p { background: \\75\trl(https://other.example/a.css) }",
            "p { content: \"a\x0c} p { background: url(https://other.example/a.css) }",
            "@namespace url(http://www.w3.org/1999/xhtml); p { background: url(https://other.example/a.css) }",
            "@namespace svg url(http://www.w3.org/2000/svg); @import 'https://other.example/a.css';",
            "p { & b { @namespace } background: url(https://other.example/a.css) }",
            "p { content: image-set('https://other.example/a.css' 1x) }",
            "p { content: url(a.png) image-set(url('b.png' c()) 1x, 'https://other.example/a.css' 2x) }",
            "p[a='(' ] { background: image-set(url(a\\).png) 1x, 'https://other.example/a.css' 2x) }",
            "p { background: image-set( ] 'https://other.example/a.css' 1x) }",
            "@property --a { syntax: '<image>'; initial-value: 'https://other.example/a.css' }",
        ] {
            assert_eq!(found(text), ["https://other.example/a.css"], "{text}");
        }
        for (text, url) in [
            ("@import '//other.example/a.css';", "//other.example/a.css"),
            (
                "@import 'ftp://other.example/a.css';",
                "ftp://other.example/a.css",
            ),
            (
                r"p { background: url('\\\\other.example/a.png') }",
                r"\\other.example/a.png",
            ),
            (
                "p { background: url('/\\9 /other.example/a.png') }",
                "/\t/other.example/a.png",
            ),
            (
                "p { background: url('/\\d /other.example/a.png') }",
                "/\r/other.example/a.png",
            ),
            (
                "p { background: url('\\1 https://other.example/a.png') }",
                "\u{1}https://other.example/a.png",
            ),
            (
                "p { background: url(' HTTP:other.example') }",
                " HTTP:other.example",
            ),
            (
                "@import url(data:text/css;base64,QGltcG9ydA==);",
                "data:text/css;base64,QGltcG9ydA==",
            ),
            (
                "@import ' DATA: Text/CSS ;charset=utf-8,p{}';",
                " DATA: Text/CSS ;charset=utf-8,p{}",
            ),
            ("@import 'data:text/\\9 css,p{}';", "data:text/\tcss,p{}"),
            ("@import 'data:*/*,p{}';", "data:*/*,p{}"),
            (
                "@import 'data:application/x-unknown-content-type,p{}';",
                "data:application/x-unknown-content-type,p{}",
            ),
        ] {
            assert_eq!(found(text), [url], "{text}");
        }
    }

    #[test]
    fn a_part_of_an_image_is_found_where_a_browser_opens_the_image() {
        for text in [
            "p { filter: url(halo.svg#soft) }",
            "p { color: red; -webkit-mask-image: linear-gradient(red, blue), url( 'halo.svg#soft' ) }",
            "p { background: red } p { clip-path: url(halo.svg#soft) }",
            "p { & b { @media print { } } Offset-Path: url(halo.svg#soft) }",
            "p { --halo: url(halo.svg#soft); filter: var(--halo) }",
            "p { mask-image: image-set('halo.svg#soft' 1x) }",
            "p { --halo: 'halo.svg#soft'; mask-image: image-set(var(--halo) 1x) }",
        ] {
            assert_eq!(found(text), ["part halo.svg#soft"], "{text}");
        }
        assert_eq!(
            found("p { mask: url(\"data:image/svg+xml,%3Csvg/%3E#soft\") }"),
            ["part data:image/svg+xml,%3Csvg/%3E#soft"]
        );
    }

    #[test]
    fn what_requests_nothing_from_another_host_is_left_out() {
        for text in [
            "p { background: url(../images/mars.png) }",
            "p { background: url(data:image/png;base64,AAAA) }",
            "@import 'data:,@import%20url(https://other.example/a.css)';",
            "p { background: url(data:font/woff2;base64,AAAA) }",
            "p { background: url(data:application/x-font-ttf;base64,AAAA) }",
            "p { background: url(data:application/octet-stream;base64,AAAA) }",
            "p { filter: url(#halo) }",
            "p { filter: url( '#halo' ) }",
            "p { mask: url(halo.svg) }",
            "p { background: url(planets.svg#mars) }",
            "li { list-style-image: url(planets.svg#mars) }",
            "@font-face { src: url(planets.svg#planets) format('svg') }",
            "a[href='planets.html#mars'] { color: red }",
            "p { --label: 'Question #1' }",
            "@import 'planets.css';",
            "@namespace url(http://www.w3.org/1999/xhtml);",
            "@namespace svg 'http://www.w3.org/2000/svg';",
            "/* url(https://other.example/a.png) */",
            "p::before { content: '// ' }",
            "p::before { content: 'Note: see https://other.example' }",
            "a[href^=\"https://\"] { color: red }",
            "a:not([href^='http:'], [href*='//other.example']) { color: red }",
            "a::after { content: url(a.png) ' // other' }",
            "a::after { content: '//other.example' / 'https://other.example' }",
            "p { my-url: curl(https) }",
            "p { background: my-url(https://other.example/a.png) }",
            "p { background: url(",
            "p { content: '\\",
        ] {
            assert_eq!(found(text), Vec::<String>::new(), "{text}");
        }
    }

    #[test]
    fn an_encoding_is_declared_by_the_first_bytes_alone() {
        for (text, encoding) in [
            ("@charset \"iso-2022-jp\";", Some("iso-2022-jp")),
            ("@charset \" Shift_JIS \"; p {}", Some(" Shift_JIS ")),
            ("@charset \"UTF-8\";", None),
            ("@charset \" utf8\";", None),
            // Each of these declares nothing to a browser.
            (" @charset \"iso-2022-jp\";", None),
            ("@charset 'iso-2022-jp';", None),
            ("@charset \"iso-2022-jp\" ;", None),
            ("@charset \"iso-2022-jp", None),
        ] {
            assert_eq!(
                encoding_other_than_utf_8(text.as_bytes()).as_deref(),
                encoding,
                "{text}"
            );
        }
    }

    #[test]
    fn a_stylesheet_in_utf_16_is_read_by_its_byte_order_mark() {
        let text = "\u{feff}@import '//other.example/a.css';";
        let little: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let big: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
        for bytes in [little, big] {
            assert_eq!(found(bytes), ["//other.example/a.css"]);
        }
    }
}
