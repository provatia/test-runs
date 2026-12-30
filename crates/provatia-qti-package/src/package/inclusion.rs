//! The inclusions of XInclude 1.0 in QTI documents, replaced by what they
//! include before a document is read, as "Included fragments" in
//! `qti/content-packages` requires: in the documents of a package, and in a
//! document given with the files it may include.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::xml::{self, Element, Node, XSI};
use provatia_qti::{Diagnostic, IncludeParse, Position, excerpt, rewrite_file_references};

use super::memory::{self, Counted, Memory, Weights};
use super::text_of;
use crate::archive::{Limits, PackagedFile};
use crate::path::{self, Base, PackagePath};
use crate::rejection::{Found, InclusionFailure, PackageError, PackageFailure, Rejections};

/// The namespace of XInclude 1.0.
const XINCLUDE: &str = "http://www.w3.org/2001/XInclude";

/// The files the `xi:include`s of `root`, the tree of the document or
/// fragment at `path`, name, with how each is included, those inside a
/// fallback among them: each `href` resolved as [`resolve_inclusions`]
/// resolves it, through the `xml:base` of the `xi:include` and of the
/// elements that hold it. An inclusion of the file that holds it, of part of
/// a file, or of no package path names none. These, and the files that each
/// file included as XML names, are the files that resolving the inclusions
/// of a document reads, so that a caller finds them before it reads any.
#[must_use]
pub fn included_files(root: &Element, path: &PackagePath) -> BTreeSet<(PackagePath, IncludeParse)> {
    let mut included = BTreeSet::new();
    let base = based(root, Some(Base::of(path)));
    collect_included(root, base.as_ref(), &mut included);
    included
}

/// Replaces each `xi:include` of `root`, the tree of the document at
/// `path`, by what it includes, as [`Package::read`] replaces those of a
/// packaged document, each of `files` being a file it may include: the root
/// element of the file its `href` names, that file's text with
/// `parse="text"`, or else the content of its `xi:fallback`. Each reference
/// to a file that content under an `xml:base`, or included from another
/// directory, holds is rewritten to name that file from the document, and
/// each `xml:base` is emptied, so that none applies twice. What the document
/// includes may expand it to the limit `limits` sets on one file, and, with
/// `files`, to the limit on a package, and may take the memory it allows.
///
/// [`Package::read`]: crate::Package::read
///
/// # Errors
///
/// Returns each inclusion that cannot be resolved, in the ways
/// [`InclusionFailure`] lists, and each file included that does not parse,
/// each located in its file.
pub fn resolve_inclusions(
    root: &mut Element,
    path: &PackagePath,
    files: &BTreeMap<PackagePath, PackagedFile>,
    limits: Limits,
) -> Result<(), PackageError> {
    let declared = files.keys().cloned().collect();
    let memory = Memory::new(limits.document_memory_bytes);
    let mut fragments = Fragments::new(files, &declared, limits, memory);
    let mut rejections = Rejections::new();
    fragments
        .resolve(root, path, std::iter::empty(), &mut rejections)
        .map(|_| ())
        .ok_or_else(|| rejections.into())
}

/// The fragments of a package, which inclusions may name, and the limits on
/// how far inclusions expand one document and the package.
pub(super) struct Fragments<'p> {
    files: &'p BTreeMap<PackagePath, PackagedFile>,
    /// The files that resources of type `imsqti_fragment_xmlv3p0` declare.
    declared: &'p BTreeSet<PackagePath>,
    limits: Limits,
    /// The bytes of the package's files.
    unpacked: u64,
    /// The bytes reading the package has expanded again so far.
    expanded_again: u64,
    /// Whether what reading expanded again has passed the limit on a
    /// package, which is reported once.
    package_passed: bool,
    /// The memory that the documents take.
    pub(super) memory: Memory,
}

impl<'p> Fragments<'p> {
    /// The fragments `declared` among `files`, which documents include
    /// within `limits` and `memory`.
    pub(super) fn new(
        files: &'p BTreeMap<PackagePath, PackagedFile>,
        declared: &'p BTreeSet<PackagePath>,
        limits: Limits,
        memory: Memory,
    ) -> Self {
        let unpacked = files
            .values()
            .map(PackagedFile::size)
            .fold(0, u64::saturating_add);
        Self {
            files,
            declared,
            limits,
            unpacked,
            expanded_again: 0,
            package_passed: false,
            memory,
        }
    }

    /// The fragments `declared` among `files`, to read a document again that
    /// was read within the limits.
    pub(super) fn again(
        files: &'p BTreeMap<PackagePath, PackagedFile>,
        declared: &'p BTreeSet<PackagePath>,
    ) -> Self {
        Self {
            files,
            declared,
            limits: Limits::NONE,
            unpacked: 0,
            expanded_again: 0,
            package_passed: false,
            memory: Memory::new(Limits::NONE.document_memory_bytes),
        }
    }

    /// Counts `bytes` of files that reading expands again, as it does what a
    /// document includes, against what remains of the limit on a package.
    /// Returns the limit when they first pass it, and `Err(None)` for any
    /// after them, which are not reported again.
    pub(super) fn count_again(&mut self, bytes: u64) -> Result<(), Option<u64>> {
        if self.package_passed {
            return Err(None);
        }
        self.expanded_again = self.expanded_again.saturating_add(bytes);
        let expanded = self.unpacked.saturating_add(self.expanded_again);
        if expanded > self.limits.package_bytes {
            self.package_passed = true;
            return Err(Some(self.limits.package_bytes));
        }
        Ok(())
    }

    /// Replaces each `xi:include` in `root`, the tree of the document at
    /// `path` whose resource declares `own_files`, by what it includes: the
    /// root element of the file its `href` names, resolved against its base
    /// URI as XInclude 1.0, section 4.1, does, so through each `xml:base` of
    /// the `xi:include` and the elements that hold it, or with
    /// `parse="text"` that file's text, a fragment or one of `own_files`;
    /// or else by the content of its `xi:fallback`. The `xsi:schemaLocation`
    /// of the root element of a file included as XML, which addresses a
    /// validator of that file, is dropped (interpretation INT-055). Each
    /// node the document includes takes the position of the `xi:include`
    /// in `root` that leads to it, so that a problem of included content is
    /// located in the document, and each reference to a file that content
    /// included from another directory holds is rewritten to name, from the
    /// document, the file it names from where it is written. Returns the
    /// bytes of the files it included, or records in `rejections` each
    /// inclusion that cannot be resolved and returns `None`.
    pub(super) fn resolve(
        &mut self,
        root: &mut Element,
        path: &'p PackagePath,
        own_files: impl IntoIterator<Item = &'p PackagePath>,
        rejections: &mut Rejections,
    ) -> Option<u64> {
        let mut resolution = Resolution {
            fragments: self,
            own_files: own_files.into_iter().collect(),
            document: path,
            document_directory: Base::of(path),
            chain: vec![path.clone()],
            open: 0,
            included_bytes: 0,
            file_passed: false,
            nodes_left: xml::MAX_NODES.checked_sub(held_by(root)),
            rejections,
            resolved: true,
            too_deep: false,
        };
        let base = resolution.enter(root, path, Some(Base::of(path)));
        let content = std::mem::take(&mut root.content);
        root.content = resolution.nodes(content, path, base.as_ref(), 2, None);
        resolution.resolved.then_some(resolution.included_bytes)
    }
}

/// The resolution of the inclusions of one document.
struct Resolution<'r, 'p> {
    fragments: &'r mut Fragments<'p>,
    /// The files an inclusion may name besides the fragments declared.
    own_files: BTreeSet<&'p PackagePath>,
    /// The document whose inclusions are resolved.
    document: &'p PackagePath,
    /// The directory of the document.
    document_directory: Base,
    /// The document, then each file the inclusions being resolved include,
    /// in the order they include one another.
    chain: Vec<PackagePath>,
    /// The inclusions being resolved, whether a file or an `xi:fallback`
    /// stands for each. Resolving one recurses, and a file or a fallback
    /// that is an `xi:include` adds no element, so the depth of the elements
    /// alone does not bound the stack.
    open: usize,
    /// The bytes of the files the document includes so far, counted once
    /// for each inclusion.
    included_bytes: u64,
    /// Whether an inclusion has passed the limit on one file, which is
    /// reported once.
    file_passed: bool,
    /// What the document holds so far leaves of [`xml::MAX_NODES`] elements
    /// and attributes; `None` once it holds more, which is reported once.
    nodes_left: Option<usize>,
    rejections: &'r mut Rejections,
    /// Whether every inclusion has been resolved so far.
    resolved: bool,
    /// Whether included content has been found to nest too deep, which is
    /// reported once.
    too_deep: bool,
}

/// Where an `xi:include` stands.
struct Inclusion<'f> {
    /// The document or the file that holds it.
    file: &'f PackagePath,
    /// Its position there.
    position: Position,
    /// Its depth in the document.
    depth: usize,
    /// The position of the `xi:include` of the document that leads to it,
    /// which is its own in the document, and which the nodes that stand for
    /// it take.
    included: Position,
}

impl Resolution<'_, '_> {
    /// The nodes that stand for `nodes`, the content of an element of
    /// `file` whose base URI is `base` and whose children lie at `depth` in
    /// the document, the root at 1, with each inclusion replaced. A `base`
    /// of `None`, which an `xml:base` that names no directory of the
    /// package leaves, resolves no inclusion. In content `file` includes,
    /// `included` is the position of the `xi:include` of the document that
    /// leads to it, which each node takes.
    fn nodes(
        &mut self,
        nodes: Vec<Node>,
        file: &PackagePath,
        base: Option<&Base>,
        depth: usize,
        included: Option<Position>,
    ) -> Vec<Node> {
        let mut resolved = Vec::with_capacity(nodes.len());
        for node in nodes {
            match node {
                Node::Element(element) if element.name.is(Some(XINCLUDE), "include") => {
                    for node in self.include(element, file, base, depth, included) {
                        push_merging_text(&mut resolved, node);
                    }
                }
                Node::Element(element) if element.name.is(Some(XINCLUDE), "fallback") => {
                    let position = element.position;
                    self.reject_inclusion(file, position, InclusionFailure::StrayFallback);
                }
                Node::Element(mut element) => {
                    if !self.count_nodes(held_by(&element), included.unwrap_or(element.position)) {
                        return Vec::new();
                    }
                    if let Some(position) = included {
                        if depth > xml::MAX_DEPTH {
                            self.reject_once_too_deep(position);
                            continue;
                        }
                        element.position = position;
                        for attribute in &mut element.attributes {
                            attribute.position = position;
                        }
                    }
                    let base = self.enter(&mut element, file, base.cloned());
                    let content = std::mem::take(&mut element.content);
                    element.content = self.nodes(content, file, base.as_ref(), depth + 1, included);
                    resolved.push(Node::Element(element));
                }
                Node::Text { text, position } => push_merging_text(
                    &mut resolved,
                    Node::Text {
                        text,
                        position: included.unwrap_or(position),
                    },
                ),
            }
        }
        resolved
    }

    /// Whether an inclusion may name `target`: a fragment, or a file of the
    /// document's own resource.
    fn is_includable(&self, target: &PackagePath) -> bool {
        self.fragments.declared.contains(target) || self.own_files.contains(target)
    }

    /// Whether `include`, an `xi:include` in `file`, includes its target as
    /// text rather than as XML, by its `parse` attribute; none, rejecting
    /// `file`, when the attribute holds another value.
    fn parses_as_text(&mut self, include: &Element, file: &PackagePath) -> Option<bool> {
        match include
            .attribute(None, "parse")
            .map(|parse| parse.value.as_str())
        {
            None | Some("xml") => Some(false),
            Some("text") => Some(true),
            Some(other) => {
                let other = excerpt(other);
                let message =
                    format!("attribute parse of xi:include is \"{other}\"; expected xml or text");
                let failure = PackageFailure::Invalid(Diagnostic::new(include.position, message));
                self.reject(file, failure);
                None
            }
        }
    }

    /// The nodes that stand for `include`, an `xi:include` of `file` at
    /// `depth` within an element whose base URI is `base`, none when it
    /// cannot be resolved, or once the document holds as many nodes as it
    /// may.
    fn include(
        &mut self,
        include: Element,
        file: &PackagePath,
        base: Option<&Base>,
        depth: usize,
        included: Option<Position>,
    ) -> Vec<Node> {
        let position = include.position;
        if self.nodes_left.is_none() {
            return Vec::new();
        }
        if self.open == xml::MAX_DEPTH {
            self.reject_once_too_deep(included.unwrap_or(position));
            return Vec::new();
        }
        if include.attribute(None, "xpointer").is_some() {
            self.reject_inclusion(file, position, InclusionFailure::Partial);
            return Vec::new();
        }
        let Some(as_text) = self.parses_as_text(&include, file) else {
            return Vec::new();
        };
        if let Some(failure) = misplaced_xinclude_child(&include) {
            self.reject_inclusion(file, position, failure);
            return Vec::new();
        }
        let href = include
            .attribute(None, "href")
            .map_or("", |href| href.value.as_str())
            .to_owned();
        // An inclusion of the file that holds it as XML would need an
        // `xpointer`, which is rejected above (XInclude 1.0, sections 3.1
        // and 4.2.7).
        if href.is_empty() && !as_text {
            self.reject_inclusion(file, position, InclusionFailure::MissingHref);
            return Vec::new();
        }
        if href.contains('#') {
            let href = excerpt(&href);
            let failure = InclusionFailure::FragmentIdentifier { href };
            self.reject_inclusion(file, position, failure);
            return Vec::new();
        }
        // The `xml:base` of the `xi:include` applies to its `href` (XML
        // Base, section 4.3) and to the content of its `xi:fallback`, which
        // it holds (section 4.2).
        let include_base = based(&include, base.cloned());
        // An empty `href` names the file that holds it (XInclude 1.0,
        // section 3.1).
        let target = if href.is_empty() {
            Some(file.clone())
        } else {
            include_base
                .as_ref()
                .and_then(|base| base.resolve(&href))
                .filter(|target| self.is_includable(target))
        };
        let found = target.and_then(|target| {
            let found = self.fragments.files.get(&target)?;
            Some((target, found))
        });
        match (found, fallback(include.content)) {
            (Some((target, found)), _) => {
                let at = Inclusion {
                    file,
                    position,
                    depth,
                    included: included.unwrap_or(position),
                };
                self.include_file(&href, as_text, &target, found, &at)
            }
            (None, Some(fallback)) => {
                let fallback_base = based(&fallback, include_base);
                let base = fallback_base.as_ref();
                self.open += 1;
                let nodes = self.nodes(fallback.content, file, base, depth, included);
                self.open -= 1;
                nodes
            }
            (None, None) => {
                let href = excerpt(&href);
                self.reject_inclusion(file, position, InclusionFailure::Unresolved { href });
                Vec::new()
            }
        }
    }

    /// The nodes that stand for the inclusion at `at`, whose `href` names
    /// `target`, the file `found`, included as text when `as_text` is set:
    /// its text, or its root element; none when it cannot be included.
    fn include_file(
        &mut self,
        href: &str,
        as_text: bool,
        target: &PackagePath,
        found: &PackagedFile,
        at: &Inclusion<'_>,
    ) -> Vec<Node> {
        if !as_text && self.chain.contains(target) {
            let href = excerpt(href);
            self.reject_inclusion(at.file, at.position, InclusionFailure::Loop { href });
            return Vec::new();
        }
        match self.count(found.size()) {
            Ok(()) => {}
            Err(Some(failure)) => {
                self.reject_inclusion(at.file, at.position, failure);
                return Vec::new();
            }
            Err(None) => {
                self.resolved = false;
                return Vec::new();
            }
        }
        let counted = self.fragments.memory.expand(found.size());
        if !self.count_memory(counted) {
            return Vec::new();
        }
        let bytes = found.bytes();
        let text = match text_of(&bytes) {
            Ok(text) => text,
            Err(failure) => {
                self.reject(target, failure);
                return Vec::new();
            }
        };
        let counted = self.fragments.memory.include(text, Weights::DOCUMENT);
        if !self.count_memory(counted) {
            return Vec::new();
        }
        if as_text {
            if let Some(character) = text.chars().find(|it| !xml::is_char(*it)) {
                let href = excerpt(href);
                let failure = InclusionFailure::NotXmlCharacter { href, character };
                self.reject_inclusion(at.file, at.position, failure);
                return Vec::new();
            }
            return vec![Node::Text {
                text: text.to_owned(),
                position: at.included,
            }];
        }
        let Some(root) = self.included_root(target, text) else {
            return Vec::new();
        };
        let directory = Base::of(target);
        let root = vec![Node::Element(root)];
        self.chain.push(target.clone());
        self.open += 1;
        let nodes = self.nodes(root, target, Some(&directory), at.depth, Some(at.included));
        self.open -= 1;
        self.chain.pop();
        nodes
    }

    /// The root element of `text`, the file at `target` included as XML,
    /// without the `xsi:schemaLocation` that addresses a validator of the
    /// file (interpretation INT-055); `None` when the file does not parse,
    /// which is recorded.
    fn included_root(&mut self, target: &PackagePath, text: &str) -> Option<Element> {
        match xml::parse(text) {
            Ok(mut root) => {
                root.attributes
                    .retain(|attribute| !attribute.name.is(Some(XSI), "schemaLocation"));
                Some(root)
            }
            Err(error) => {
                self.rejections.push_invalid(target.as_str(), error);
                self.resolved = false;
                None
            }
        }
    }

    /// The base URI of `element`, an element of `file` in the place of an
    /// element whose base URI is `base`. Rewrites each reference to a file
    /// that `element` holds to the reference from the document to the file
    /// it names against its base URI, keeping its query and fragment, and
    /// empties the `xml:base` this applies, which then names the document's
    /// own base URI. Content keeps the base URI of the file that holds it
    /// wherever it is included (XInclude 1.0, section 4.5.5, "Base URI
    /// Fixup"). Each reference that names no package path is rejected in
    /// `file`, and an absolute URL is kept.
    fn enter(
        &mut self,
        element: &mut Element,
        file: &PackagePath,
        base: Option<Base>,
    ) -> Option<Base> {
        let base = based(element, base);
        for attribute in &mut element.attributes {
            if attribute.name.is(Some(xml::XML), "base") {
                attribute.value.clear();
            }
        }
        if base.as_ref() == Some(&self.document_directory) {
            return base;
        }
        rewrite_file_references(element, |reference| {
            if path::is_absolute_url(reference) {
                return reference.to_owned();
            }
            let Some(target) = base.as_ref().and_then(|base| base.resolve(reference)) else {
                let href = excerpt(reference);
                let found = Found::Nothing;
                self.reject(file, PackageFailure::UnresolvedAsset { href, found });
                return reference.to_owned();
            };
            let suffix = reference
                .find(['?', '#'])
                .and_then(|at| reference.get(at..))
                .unwrap_or_default();
            format!("{}{suffix}", self.document_directory.href_to(&target))
        });
        base
    }

    /// Counts `bytes` more included against the limit on one file, for
    /// this document, and against what remains of the limit on a package,
    /// for every document. Returns the failure of the inclusion that first
    /// passes either, and `Err(None)` for any inclusion after it, which is
    /// not expanded and not reported again.
    fn count(&mut self, bytes: u64) -> Result<(), Option<InclusionFailure>> {
        let limit_bytes = self.fragments.limits.file_bytes;
        if self.file_passed || self.fragments.package_passed {
            return Err(None);
        }
        self.included_bytes = self.included_bytes.saturating_add(bytes);
        if self.included_bytes > limit_bytes {
            self.file_passed = true;
            return Err(Some(InclusionFailure::FileTooLarge { limit_bytes }));
        }
        self.fragments.count_again(bytes).map_err(|passed| {
            passed.map(|limit_bytes| InclusionFailure::PackageTooLarge { limit_bytes })
        })
    }

    /// Rejects the document when counting the memory of a file it includes,
    /// `counted`, first passed the limit. Returns whether it is within the
    /// limit.
    fn count_memory(&mut self, counted: Counted) -> bool {
        let is_within = memory::is_within(counted, self.document.as_str(), self.rejections);
        self.resolved &= is_within;
        is_within
    }

    /// Counts `nodes` more elements and attributes of the document, which the
    /// `xi:include` at `position` leads to, and returns whether it may hold
    /// them, recording once that it may not.
    fn count_nodes(&mut self, nodes: usize, position: Position) -> bool {
        let Some(nodes_left) = self.nodes_left else {
            return false;
        };
        self.nodes_left = nodes_left.checked_sub(nodes);
        if self.nodes_left.is_none() {
            let document = self.document;
            self.reject_inclusion(document, position, InclusionFailure::TooManyNodes);
        }
        self.nodes_left.is_some()
    }

    /// Records that the content the `xi:include` of the document at
    /// `position` leads to nests too deep, unless that is recorded already.
    fn reject_once_too_deep(&mut self, position: Position) {
        if !self.too_deep {
            self.too_deep = true;
            let document = self.document;
            self.reject_inclusion(document, position, InclusionFailure::TooDeep);
        }
    }

    /// Records that the `xi:include` of `file` at `position` cannot be
    /// resolved, as `failure` states.
    fn reject_inclusion(
        &mut self,
        file: &PackagePath,
        position: Position,
        failure: InclusionFailure,
    ) {
        self.reject(file, PackageFailure::Inclusion { position, failure });
    }

    /// Records the problem `failure` of `file`.
    fn reject(&mut self, file: &PackagePath, failure: PackageFailure) {
        self.rejections.push(Some(file.as_str()), failure);
        self.resolved = false;
    }
}

/// The failure of an `xi:include` holding more than one `xi:fallback`, or
/// another element of the XInclude namespace, each a fatal error under
/// XInclude 1.0, section 3.1.
fn misplaced_xinclude_child(include: &Element) -> Option<InclusionFailure> {
    let mut fallbacks = 0_usize;
    for child in include.elements() {
        if child.name.is(Some(XINCLUDE), "fallback") {
            fallbacks += 1;
            if fallbacks > 1 {
                return Some(InclusionFailure::SecondFallback);
            }
        } else if child.name.namespace.as_deref() == Some(XINCLUDE) {
            return Some(InclusionFailure::XIncludeChild);
        }
    }
    None
}

/// Adds to `included` the file that each `xi:include` among the descendants
/// of `element`, whose base URI is `base`, names, with how it is included.
fn collect_included(
    element: &Element,
    base: Option<&Base>,
    included: &mut BTreeSet<(PackagePath, IncludeParse)>,
) {
    for child in element.elements() {
        let base = based(child, base.cloned());
        if child.name.is(Some(XINCLUDE), "include") && child.attribute(None, "xpointer").is_none() {
            let parse = child
                .attribute(None, "parse")
                .map_or(Some(IncludeParse::Xml), |parse| {
                    IncludeParse::from_token(&parse.value)
                });
            let target = child
                .attribute(None, "href")
                .map(|href| href.value.as_str())
                .filter(|href| !href.is_empty() && !href.contains('#'))
                .and_then(|href| base.as_ref()?.resolve(href));
            if let (Some(target), Some(parse)) = (target, parse) {
                included.insert((target, parse));
            }
        }
        collect_included(child, base.as_ref(), included);
    }
}

/// The `xi:fallback` among `content`, that of an `xi:include`.
fn fallback(content: Vec<Node>) -> Option<Element> {
    content.into_iter().find_map(|node| match node {
        Node::Element(element) if element.name.is(Some(XINCLUDE), "fallback") => Some(element),
        Node::Element(_) | Node::Text { .. } => None,
    })
}

/// The base URI of `element`: `base`, or what its `xml:base` names against
/// `base`, `None` when that is no directory of the package.
pub(super) fn based(element: &Element, base: Option<Base>) -> Option<Base> {
    match element.attribute(Some(xml::XML), "base") {
        Some(xml_base) => base?.with_xml_base(&xml_base.value),
        None => base,
    }
}

/// The element `element` and its attributes, namespace declarations
/// included, as [`xml::MAX_NODES`] counts them.
fn held_by(element: &Element) -> usize {
    1 + element.attributes.len() + element.namespaces.len()
}

/// Appends `node` to `nodes`, joining it to text that ends them, so that
/// text an inclusion puts beside text is one run, as a parsed document
/// holds it.
fn push_merging_text(nodes: &mut Vec<Node>, node: Node) {
    if let (Some(Node::Text { text: last, .. }), Node::Text { text, .. }) =
        (nodes.last_mut(), &node)
    {
        last.push_str(text);
        return;
    }
    nodes.push(node);
}
