//! Paths within a package: relative, `/`-separated, without `.` or `..`;
//! and the bases `href`s resolve against.

use std::borrow::{Borrow, Cow};
use std::fmt::{self, Write as _};

use provatia_qti::xml::Element;
use provatia_qti::{
    CappedList, Diagnostic, DocumentError, MAX_DIAGNOSTICS_REPORTED, excerpt,
    visit_asset_references,
};
use unicode_normalization::UnicodeNormalization;

/// The maximum length of an entry's name, and of the path an `href` resolves
/// to, in bytes: the least a file system of the platforms an author works
/// on holds, `PATH_MAX` of `sys/syslimits.h` of macOS. It bounds what each
/// of the many references of a package against one long base takes.
pub(crate) const MAX_PATH_BYTES: usize = 1_024;

/// The path of a file within a package, such as `items/mars.xml`: relative,
/// `/`-separated, without `.`, `..`, or empty segments, and in Unicode
/// Normalization Form C, so that an entry name and an `href` that spell the
/// same characters in different forms name the same file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackagePath(String);

impl PackagePath {
    /// The path as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PackagePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Lets a map keyed by package paths be read with a path held as text.
impl Borrow<str> for PackagePath {
    fn borrow(&self) -> &str {
        &self.0
    }
}

/// The package path an `href` written in the file at `base` refers to, or
/// `None` when `base` is not a package path by the rules of
/// [`package_path`], or the `href` is an absolute URL, an absolute path,
/// leaves the package, or resolves to a path that is not one either.
/// Percent-encoded octets of the `href` are decoded, since an archive
/// entry's name is not encoded.
///
/// ```
/// use provatia_qti_package::resolve_href;
///
/// let image = resolve_href("items/item-1.xml", "../images/mars.png")
///     .expect("the image is in the package");
/// assert_eq!(image.as_str(), "images/mars.png");
/// let spaced = resolve_href("test.xml", "red%20planet.png").expect("the image is in the package");
/// assert_eq!(spaced.as_str(), "red planet.png");
/// assert_eq!(resolve_href("test.xml", "../outside.xml"), None);
/// assert_eq!(resolve_href("test.xml", "https://example.org/a.png"), None);
/// assert_eq!(resolve_href("../test.xml", "mars.png"), None);
/// ```
#[must_use]
pub fn resolve_href(base: &str, href: &str) -> Option<PackagePath> {
    Base::of(&package_path(base)?).resolve(href)
}

/// The package path a name denotes, with `.` segments and empty segments
/// removed, or `None` for a name that is absolute or climbs above the root
/// with `..`, by which a file extracted from the package would lie outside
/// it ("Unsafe archives are rejected", `qti/content-packages`), or that holds
/// a `:`, a `\`, or an ASCII control character, or is longer than 1,024
/// bytes ("Entry names a file system may refuse").
#[must_use]
pub fn package_path(name: &str) -> Option<PackagePath> {
    path_of(&entry_path(name)?)
}

/// What an `href` resolves against: a directory of the package, given as
/// its path without a `/` at its end, empty for the root. It is the
/// directory of the file the `href` is written in, or the one an `xml:base`
/// names (XML Base, section 4.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Base(String);

impl Base {
    /// The root of the package, against which the manifest's `href`s
    /// resolve.
    pub(crate) fn root() -> Self {
        Self(String::new())
    }

    /// The directory of `file`.
    pub(crate) fn of(file: &PackagePath) -> Self {
        Self(parent(&file.0).to_owned())
    }

    /// The base that `xml_base`, an `xml:base` written where this base
    /// applies, names: the directory of the reference it resolves to, or
    /// that reference itself when its last segment is empty, `.`, or `..`,
    /// as RFC 3986, section 5.2, resolves a reference against a base, by
    /// which an empty `xml:base` names this base. `None` when the `xml:base`
    /// is an absolute URL or an absolute path, leaves the package, or names a
    /// directory whose path is too long, so that nothing resolves against it.
    pub(crate) fn with_xml_base(&self, xml_base: &str) -> Option<Self> {
        if xml_base.is_empty() {
            return Some(self.clone());
        }
        let reference = relative_path(xml_base)?;
        let last = decoded(reference.rsplit('/').next()?)?;
        let resolved = joined(&self.0, reference.split('/').map(decoded))?;
        Some(Self(if matches!(last.as_ref(), "" | "." | "..") {
            resolved
        } else {
            parent(&resolved).to_owned()
        }))
    }

    /// The package path `href` resolves to against this base, or `None`
    /// when it is an absolute URL or an absolute path, leaves the package, or
    /// resolves to a path that is too long.
    pub(crate) fn resolve(&self, href: &str) -> Option<PackagePath> {
        path_of(&joined(
            &self.0,
            relative_path(href)?.split('/').map(decoded),
        )?)
    }

    /// The relative reference that names `path` from a file in this
    /// directory, which [`Base::resolve`] resolves back to `path`: a `..`
    /// for each segment of the directory below the directories it shares
    /// with `path`, then the rest of `path`, each segment encoded as
    /// [`href`] encodes it.
    pub(crate) fn href_to(&self, path: &PackagePath) -> String {
        let own: Vec<&str> = self.0.split('/').filter(|own| !own.is_empty()).collect();
        let directories = parent(&path.0).split('/');
        let shared = own
            .iter()
            .zip(directories)
            .take_while(|(own, other)| **own == *other)
            .count();
        let climbs = std::iter::repeat_n("..".to_owned(), own.len() - shared);
        let rest = path.0.split('/').skip(shared).map(encoded);
        climbs.chain(rest).collect::<Vec<_>>().join("/")
    }
}

/// Whether a file system may refuse `name` ("Entry names a file system may
/// refuse", `qti/content-packages`): it is longer than [`MAX_PATH_BYTES`], as
/// written or in Normalization Form C, or holds a `:`, a `\`, or a control
/// character of ASCII, C0 or DEL. A Windows file system reads a `:` as a
/// drive or a stream of another file, and a `\` as a separator, which ZIP
/// writes `/` (PKWARE APPNOTE, section 4.4.17.1), and refuses a name holding
/// a C0 control.
pub(crate) fn is_unportable(name: &str) -> bool {
    name.len() > MAX_PATH_BYTES
        || name.nfc().map(char::len_utf8).sum::<usize>() > MAX_PATH_BYTES
        || name
            .chars()
            .any(|character| matches!(character, ':' | '\\') || character.is_ascii_control())
}

/// `url` as the basic URL parser of the WHATWG URL Standard reads it:
/// without the C0 controls and spaces around it, and the tabs and newlines
/// wherever they are, and with a `/` for each `\`.
pub(crate) fn as_browsers_read(url: &str) -> String {
    url.trim_matches(|character: char| character <= ' ')
        .chars()
        .filter(|character| !matches!(character, '\t' | '\n' | '\r'))
        .map(|character| if character == '\\' { '/' } else { character })
        .collect()
}

/// Whether a browser reads `reference` as an absolute URL, one that begins
/// with a scheme, as `https:` is (RFC 3986, section 3.1), or as a reference
/// to another host, which begins with `//` (section 4.2), so that it names no
/// file of the package.
pub(crate) fn is_absolute_url(reference: &str) -> bool {
    let reference = as_browsers_read(reference);
    let has_scheme = reference.split_once(':').is_some_and(|(scheme, _)| {
        scheme.starts_with(|first: char| first.is_ascii_alphabetic())
            && scheme.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
            })
    });
    has_scheme || reference.starts_with("//")
}

/// Checks that `document`, a QTI document as a tree, names each of its
/// assets as a file, and none by an absolute URL, as a package must
/// (`specs/qti/content-packages` "Assets are files of the package"). A module
/// location is no such reference: one that is an absolute URL counts as
/// absent.
///
/// ```
/// use provatia_qti::xml;
/// use provatia_qti_package::require_asset_files;
///
/// let body = |src: &str| {
///     format!(
///         r#"<qti-item-body xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0">
///   <img src="{src}" alt="Mars"/>
/// </qti-item-body>"#
///     )
/// };
/// assert!(require_asset_files(&xml::parse(&body("images/mars.png"))?).is_ok());
/// let error = require_asset_files(&xml::parse(&body("//other.example/mars.png"))?).unwrap_err();
/// let diagnostic = &error.diagnostics()[0];
/// assert_eq!(diagnostic.position().line(), 2);
/// assert!(diagnostic.message().contains("//other.example/mars.png"));
/// # Ok::<(), provatia_qti::DocumentError>(())
/// ```
///
/// # Errors
///
/// Returns a diagnostic for each absolute URL, where it is written.
pub fn require_asset_files(document: &Element) -> Result<(), DocumentError> {
    let mut external = CappedList::new(MAX_DIAGNOSTICS_REPORTED);
    visit_asset_references(document, &mut |position, reference| {
        if is_absolute_url(reference) {
            let url = excerpt(reference);
            external.push(Diagnostic::new(
                position,
                format!("the asset {url} is named by an absolute URL, and must be a file named from the document"),
            ));
        }
    });
    if external.is_empty() {
        Ok(())
    } else {
        Err(DocumentError::new(external))
    }
}

/// Whether `name`, the name of an archive entry that is a directory, stays
/// inside the package by the rules of [`package_path`]; the root itself,
/// such as `./`, does.
pub(crate) fn is_inside_package(name: &str) -> bool {
    entry_path(name).is_some()
}

/// The `href` that names `path` from a file at the root of the package:
/// the path with each `%` percent-encoded, each `#` and `?`, which
/// [`resolve_href`] reads as the end of the path, and each other character of
/// ASCII that the path of a URI cannot hold (RFC 3986, section 3.3), so that
/// the `href` is an `xs:anyURI`. A package path holds no `:`, which could make
/// a first segment a scheme (section 4.2), no `\`, and no control character.
pub(crate) fn href(path: &PackagePath) -> String {
    Base::root().href_to(path)
}

/// A segment of a package path encoded for an `href`, as [`href`] states.
fn encoded(segment: &str) -> String {
    let mut encoded = String::with_capacity(segment.len());
    for character in segment.chars() {
        if matches!(
            character,
            '%' | '#' | '?' | ' ' | '"' | '<' | '>' | '[' | ']' | '^' | '`' | '{' | '|' | '}'
        ) {
            let _ = write!(encoded, "%{:02X}", u32::from(character));
        } else {
            encoded.push(character);
        }
    }
    encoded
}

/// The path an entry's `name` denotes, empty for the root, or `None` for a
/// name that [`package_path`] refuses.
fn entry_path(name: &str) -> Option<String> {
    if name.starts_with('/') || is_unportable(name) {
        return None;
    }
    joined(
        "",
        name.split('/').map(|segment| Some(Cow::Borrowed(segment))),
    )
}

/// The path of `reference`, a relative reference, without its query and
/// fragment; `None` when it is empty, an absolute path, or holds a `:`,
/// which a reference with a scheme holds and a package path does not.
fn relative_path(reference: &str) -> Option<&str> {
    let path = reference.split(['#', '?']).next()?;
    (!path.is_empty() && !path.starts_with('/') && !path.contains(':')).then_some(path)
}

/// A segment of an `href` with its percent-encoded octets decoded, or
/// `None` when an escape is malformed or the result is not UTF-8 or holds
/// what no archive entry's segment does, a `/` or what [`is_unportable`]
/// names.
fn decoded(segment: &str) -> Option<Cow<'_, str>> {
    let text = if segment.contains('%') {
        Cow::Owned(percent_decoded(segment)?)
    } else {
        Cow::Borrowed(segment)
    };
    (!text.contains('/') && !is_unportable(&text)).then_some(text)
}

/// `segment` with its percent-encoded octets decoded, or `None` when an
/// escape is malformed or the result is not UTF-8.
fn percent_decoded(segment: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(segment.len());
    let mut rest = segment.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        if byte == b'%' {
            let hex = tail
                .get(..2)
                .filter(|hex| hex.iter().all(u8::is_ascii_hexdigit))?;
            bytes.push(u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?);
            rest = tail.get(2..)?;
        } else {
            bytes.push(byte);
            rest = tail;
        }
    }
    String::from_utf8(bytes).ok()
}

/// The path of `directory` followed by `segments`, without `.` and empty
/// segments, each `..` removing the segment before it; `None` when a segment
/// is `None`, `..` climbs above the root, or the path is longer than
/// [`MAX_PATH_BYTES`].
fn joined<'s>(
    directory: &str,
    segments: impl Iterator<Item = Option<Cow<'s, str>>>,
) -> Option<String> {
    let mut path = directory.to_owned();
    for segment in segments {
        match segment?.as_ref() {
            "" | "." => {}
            ".." if path.is_empty() => return None,
            ".." => path.truncate(parent(&path).len()),
            segment => {
                if !path.is_empty() {
                    path.push('/');
                }
                path.push_str(segment);
            }
        }
    }
    (path.len() <= MAX_PATH_BYTES).then_some(path)
}

/// The path of the directory that holds `path`, empty for the root.
fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(directory, _)| directory)
}

/// The package path `path` is in Normalization Form C, or `None` for the
/// root, which is no file, and for one longer than [`MAX_PATH_BYTES`] in
/// that form, which may be longer than `path` is.
fn path_of(path: &str) -> Option<PackagePath> {
    let path: String = path.nfc().collect();
    (1..=MAX_PATH_BYTES)
        .contains(&path.len())
        .then_some(PackagePath(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(name: &str) -> Option<String> {
        package_path(name).map(|path| path.0)
    }

    #[test]
    fn a_reference_whose_colon_ends_no_scheme_is_no_absolute_url() {
        for reference in ["1:a.png", "mars (1):a.png", "images/a:b.png", "#a:b"] {
            assert!(!is_absolute_url(reference), "{reference}");
        }
    }

    fn resolved(base: &str, href: &str) -> Option<String> {
        resolve_href(base, href).map(|path| path.0)
    }

    /// The package path `href` resolves to against the root with the
    /// `xml:base`s of `bases`, outermost first.
    fn against_bases(bases: &[&str], href: &str) -> Option<String> {
        let mut base = Base::root();
        for xml_base in bases {
            base = base.with_xml_base(xml_base)?;
        }
        base.resolve(href).map(|path| path.0)
    }

    /// qti/content-packages#Entry named in another normalization form
    #[test]
    fn package_paths_are_in_normalization_form_c() {
        let decomposed = "images/Pe\u{0301}tanque.png";
        assert_eq!(
            path(decomposed).as_deref(),
            Some("images/P\u{e9}tanque.png")
        );
        assert_eq!(
            resolved("item.xml", "images/P%C3%A9tanque.png"),
            path(decomposed)
        );
    }

    /// U+0958 is composed as two characters, which take twice its bytes.
    #[test]
    fn a_path_is_as_long_as_its_normalization_form_c() {
        let name = "\u{958}".repeat(300);
        assert_eq!(name.len(), 900);
        assert!(is_unportable(&name));
        assert_eq!(path(&name), None);
        assert_eq!(resolved("item.xml", &name), None);
        assert_eq!(path(&"\u{915}".repeat(300)).map(|it| it.len()), Some(900));
    }

    #[test]
    fn an_href_resolves_to_no_path_a_file_system_may_refuse() {
        for href in ["ratio%201%3A2.png", "line%0Afeed.png", "line\nfeed.png"] {
            assert_eq!(resolved("item.xml", href), None, "{href:?}");
        }
    }

    #[test]
    fn package_paths_stay_inside_the_package() {
        assert_eq!(
            path("items/item-1.xml").as_deref(),
            Some("items/item-1.xml")
        );
        assert_eq!(
            path("./items/./item-1.xml").as_deref(),
            Some("items/item-1.xml")
        );
        assert_eq!(path("../etc/passwd"), None);
        assert_eq!(path("items/../../etc/passwd"), None);
        assert_eq!(path("/etc/passwd"), None);
        assert_eq!(path("items\\item.xml"), None);
    }

    #[test]
    fn package_paths_hold_no_colon_or_control_character() {
        assert_eq!(path("C:/Windows/win.ini"), None);
        assert_eq!(path("images/ratio 1:2.png"), None);
        assert_eq!(path("images/a\nb.png"), None);
        assert_eq!(path("images/a\u{7f}b.png"), None);
        assert!(!is_inside_package("items\t/"));
        assert_eq!(
            path("images/caf\u{e9}.png").as_deref(),
            Some("images/caf\u{e9}.png")
        );
    }

    #[test]
    fn package_paths_are_at_most_1024_bytes_long() {
        let longest = format!("{}/a.png", "d".repeat(1_018));
        assert_eq!(path(&longest).as_deref(), Some(longest.as_str()));
        assert_eq!(
            resolved("item.xml", &longest).as_deref(),
            Some(longest.as_str())
        );
        assert_eq!(path(&format!("d{longest}")), None);
        assert_eq!(resolved("d/item.xml", &longest), None);
        assert_eq!(against_bases(&[&"d/".repeat(600)], "a.png"), None);
    }

    #[test]
    fn directories_inside_the_package_include_its_root() {
        assert!(is_inside_package("items/"));
        assert!(is_inside_package("./"));
        assert!(!is_inside_package("../../etc/"));
        assert!(!is_inside_package("/etc/"));
    }

    #[test]
    fn hrefs_are_percent_decoded_per_segment() {
        assert_eq!(
            resolved("items/item.xml", "my%20image%2epng").as_deref(),
            Some("items/my image.png")
        );
        assert_eq!(
            resolved("items/item.xml", "%2E%2E/a.png").as_deref(),
            Some("a.png")
        );
        assert_eq!(resolved("items/item.xml", "a%2Fb.png"), None);
        assert_eq!(resolved("items/item.xml", "a%5Cb.png"), None);
        assert_eq!(resolved("items/item.xml", "a\\b.png"), None);
        assert_eq!(resolved("items/item.xml", "\\\\cdn.example\\a.png"), None);
        assert_eq!(resolved("items/item.xml", "a%2.png"), None);
        assert_eq!(resolved("items/item.xml", "a%FF.png"), None);
        assert_eq!(resolved("items/item.xml", "%2E%2E/%2E%2E/a.png"), None);
    }

    #[test]
    fn the_href_of_a_path_resolves_back_to_it() {
        for name in ["images/mars.png", "a b/100%#1?.png"] {
            let path = package_path(name).expect("the name is a package path");
            assert_eq!(
                resolve_href("imsmanifest.xml", &href(&path)),
                Some(path.clone()),
                "{}",
                href(&path)
            );
        }
        let spaced = package_path("a b/100%.png").expect("the name is a package path");
        assert_eq!(href(&spaced), "a%20b/100%25.png");
        let unsafe_in_a_uri = package_path("map [1] \"<é>^`{|}.png").expect("a package path");
        assert_eq!(
            href(&unsafe_in_a_uri),
            "map%20%5B1%5D%20%22%3Cé%3E%5E%60%7B%7C%7D.png"
        );
    }

    #[test]
    fn the_href_to_a_path_resolves_back_to_it_from_any_directory() {
        let directories = [
            Base::root(),
            Base::of(&PackagePath("items/mars.xml".to_owned())),
            Base::of(&PackagePath("items/mars/phobos.xml".to_owned())),
        ];
        for name in ["images/mars.png", "items/mars.png", "a b/100%#1?.png"] {
            let path = PackagePath(name.to_owned());
            for directory in &directories {
                let href = directory.href_to(&path);
                assert_eq!(directory.resolve(&href), Some(path.clone()), "{href}");
            }
        }
        let fragments = Base::of(&PackagePath("fragments/passage.xml".to_owned()));
        let image = PackagePath("images/mars.png".to_owned());
        assert_eq!(fragments.href_to(&image), "../images/mars.png");
        assert_eq!(directories[2].href_to(&image), "../../images/mars.png");
        assert_eq!(
            directories[1].href_to(&PackagePath("items/a.png".to_owned())),
            "a.png"
        );
    }

    #[test]
    fn an_href_resolves_only_against_a_package_path() {
        assert_eq!(
            resolved("./items//item.xml", "a.png").as_deref(),
            Some("items/a.png")
        );
        assert_eq!(resolved("../item.xml", "a.png"), None);
        assert_eq!(resolved("/items/item.xml", "a.png"), None);
        assert_eq!(resolved("items\\item.xml", "a.png"), None);
    }

    #[test]
    fn an_xml_base_names_a_directory_or_the_directory_of_a_file() {
        assert_eq!(
            against_bases(&["items/"], "a.xml").as_deref(),
            Some("items/a.xml")
        );
        assert_eq!(
            against_bases(&["items/", "mars/"], "a.xml").as_deref(),
            Some("items/mars/a.xml")
        );
        assert_eq!(
            against_bases(&["items/index.xml"], "a.xml").as_deref(),
            Some("items/a.xml")
        );
        assert_eq!(
            against_bases(&["items/mars/", ".."], "a.xml").as_deref(),
            Some("items/a.xml")
        );
        assert_eq!(against_bases(&["items"], "a.xml").as_deref(), Some("a.xml"));
        assert_eq!(against_bases(&["items/", "../.."], "a.xml"), None);
        assert_eq!(
            against_bases(&["https://example.org/items/"], "a.xml"),
            None
        );
        assert_eq!(against_bases(&["/items/"], "a.xml"), None);
    }
}
