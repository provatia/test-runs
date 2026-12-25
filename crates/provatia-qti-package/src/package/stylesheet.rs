//! The URLs by which a stylesheet of a package makes a browser request
//! something from another host, found by the tokens of CSS Syntax Module
//! Level 3.

use std::str::Chars;

use bytes::Bytes;

use crate::path::as_browsers_read;

/// Passes to `found` each URL in the stylesheet `bytes` by which a browser may
/// request something from another host, its escapes resolved: that of each
/// `url()`, and that of each string, by which an `@import` or a function
/// such as `image-set()` names a file. A string counts wherever it stands,
/// since a custom property may carry it into such a function; those of
/// `@namespace`, whose URL names no file, are left out.
pub(super) fn urls_of_other_hosts(bytes: &Bytes, mut found: impl FnMut(&str)) {
    let text = decoded(bytes);
    let mut stylesheet = Tokens(text.chars());
    let mut in_namespace = false;
    while let Some(character) = stylesheet.0.next() {
        let url = match character {
            '/' if stylesheet.skip("*") => {
                stylesheet.skip_comment();
                continue;
            }
            // The `<!--` a stylesheet may hold is no part of the name after it.
            '<' if stylesheet.skip("!--") => continue,
            ';' | '{' => {
                in_namespace = false;
                continue;
            }
            '@' => {
                in_namespace = stylesheet.name().eq_ignore_ascii_case("namespace");
                continue;
            }
            '"' | '\'' => stylesheet.string(character),
            _ => {
                let Some(first) = stylesheet.name_character(character) else {
                    continue;
                };
                let name = format!("{first}{}", stylesheet.name());
                if !name.eq_ignore_ascii_case("url") || !stylesheet.skip("(") {
                    continue;
                }
                stylesheet.skip_whitespace();
                if stylesheet.0.as_str().starts_with(['"', '\'']) {
                    continue;
                }
                stylesheet.unquoted_url()
            }
        };
        if !in_namespace && reaches_another_host(&url) {
            found(&url);
        }
    }
}

/// The encoding that the `@charset` of the stylesheet `bytes` names, unless
/// it is UTF-8. In another, such as ISO-2022-JP or Shift JIS, a browser may
/// read the name of another host where UTF-8 holds none. CSS Syntax Module
/// Level 3, section 3.2, looks for these very bytes in the first 1,024.
pub(super) fn encoding_other_than_utf_8(bytes: &[u8]) -> Option<String> {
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
fn decoded(bytes: &Bytes) -> String {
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

/// Whether `url` may make a browser request something from another host than
/// the one it loaded the stylesheet from. A `data:` URL does when it is
/// itself a stylesheet, whose imports a browser follows, and which counts as
/// one whatever they name.
fn reaches_another_host(url: &str) -> bool {
    let url = as_browsers_read(url);
    let (scheme, rest) = url.split_once(':').unwrap_or_default();
    match scheme.to_ascii_lowercase().as_str() {
        "http" | "https" | "ftp" => true,
        "data" => rest
            .split([';', ','])
            .next()
            .is_some_and(|media_type| media_type.trim().eq_ignore_ascii_case("text/css")),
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

    fn skip_whitespace(&mut self) {
        self.0 = self.0.as_str().trim_start_matches(is_whitespace).chars();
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

    /// The URL of a `url(` written without quotes, up to its `)`.
    fn unquoted_url(&mut self) -> String {
        let mut url = String::new();
        while let Some(character) = self.0.next() {
            match character {
                ')' => break,
                '\\' => url.push(self.escaped()),
                _ => url.push(character),
            }
        }
        url
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The URLs found in the stylesheet `bytes`.
    fn found(bytes: impl AsRef<[u8]>) -> Vec<String> {
        let mut urls = Vec::new();
        let bytes = Bytes::copy_from_slice(bytes.as_ref());
        urls_of_other_hosts(&bytes, |url| urls.push(url.to_owned()));
        urls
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
            "@namespace url(http://www.w3.org/1999/xhtml); p { background: url(https://other.example/a.css) }",
            "@namespace svg url(http://www.w3.org/2000/svg); @import 'https://other.example/a.css';",
        ] {
            assert_eq!(found(text), ["https://other.example/a.css"], "{text}");
        }
        for (text, url) in [
            ("@import '//other.example/a.css';", "//other.example/a.css"),
            (
                r"p { background: url('\\\\other.example/a.png') }",
                r"\\other.example/a.png",
            ),
            (
                "p { background: url('/\\9 /other.example/a.png') }",
                "/\t/other.example/a.png",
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
        ] {
            assert_eq!(found(text), [url], "{text}");
        }
    }

    #[test]
    fn what_requests_nothing_from_another_host_is_left_out() {
        for text in [
            "p { background: url(../images/mars.png) }",
            "p { background: url(data:image/png;base64,AAAA) }",
            "@import 'data:,@import%20url(https://other.example/a.css)';",
            "p { background: url(#halo) }",
            "@import 'planets.css';",
            "@namespace url(http://www.w3.org/1999/xhtml);",
            "@namespace svg 'http://www.w3.org/2000/svg';",
            "/* url(https://other.example/a.png) */",
            "p::before { content: '// ' }",
            "p::before { content: 'Note: see https://other.example' }",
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
