//! The references of a test or a section document, resolved by path within
//! its root to the version each path holds, the latest one stored there or
//! the one placed there: the section documents its section references name,
//! at any depth, the items its item references and those of its section
//! documents name, and, for a test, the stimuli those items refer to. The
//! references of what is placed there resolve in the root that stored it,
//! and the root of the test holds what they name in the directory of the
//! placement. What a test version's references resolve to when it is
//! created is what the version pins. An item version pins nothing: the
//! stimuli it refers to are resolved when it is exported.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::xml::Element;
use provatia_qti::{
    AssessmentItem, AssessmentItemRef, AssessmentSection, AssessmentSectionRef, AssessmentStimulus,
    AssessmentStimulusRef, AssessmentTest, DeclaredVariables, Description, Identifier,
};
use provatia_qti_package::{reading_bytes, resolve_href};
use uuid::Uuid;

use super::documents::{self, Document};
use super::packages::batches;
use super::pins::{self, PinnedItem, Pins};
use super::test_content::{AdaptiveSection, adaptive_sections_among};
use super::versions::{self, StoredVersion};
use super::{Location, parts};
use crate::api::blocking;
use crate::api::problem::{ApiError, Code, Invalid};
use crate::database::Transaction;
use crate::database::locks::{self, LockMode};
use crate::id::{ContentKind, ItemId, RootId, TestId};

/// The memory for the documents a test sent alone refers to, read: 128 MiB,
/// as [`reading_bytes`] counts it. Its section documents are held together,
/// and each of its items beside them in turn.
const MAX_REFERENCED_BYTES: u64 = 128 * 1024 * 1024;

/// The text of the documents read at once: 256 KiB, or one document of more.
const READ_AT_ONCE_BYTES: u64 = 256 * 1024;

/// The section documents a test or a section document refers to, read, and
/// the descriptions of the items it refers to, by the path its root holds
/// each at.
#[derive(Debug)]
pub(super) struct Referenced {
    /// The section documents.
    pub(super) sections: BTreeMap<String, AssessmentSection>,
    /// The descriptions of the items.
    pub(super) items: BTreeMap<String, Description>,
    /// Whether a shared stimulus that a test version pins plays a sound;
    /// `false` for a section document, whose items' stimuli are not read.
    pub(super) plays_sound: bool,
}

/// What the test `test`, whose tree is `tree`, pins when it is stored at
/// `location`, its references resolved by path within the root it is placed
/// in, and its adaptive sections, as [`adaptive_sections_among`] lists them.
/// The test is read again with the section documents and the items its
/// references resolve to, which reading checks with it.
///
/// # Errors
///
/// Refuses a test with a reference that resolves to nothing, listing each
/// such reference by the document that holds it, that is invalid read with
/// its section documents and items, or whose section documents and items
/// take more than [`MAX_REFERENCED_BYTES`].
pub(super) async fn resolve(
    transaction: &mut Transaction,
    location: &Location,
    test: &AssessmentTest,
    tree: &Element,
) -> Result<(Pins, Vec<AdaptiveSection>), ApiError> {
    let mut resolution = Resolution::within(MAX_REFERENCED_BYTES);
    let holder = (location.path.as_str(), location);
    let section_refs = test.section_refs().into_iter();
    let section_refs = section_refs.map(|section_ref| section_reference(holder, section_ref));
    let sections = resolution
        .sections(transaction, section_refs.collect())
        .await?;
    let mut item_refs: Vec<(Identifier, Reference)> = test
        .item_refs()
        .map(|item_ref| item_reference(holder, item_ref))
        .collect();
    for (path, section) in &sections {
        let refs = section.section.item_refs();
        item_refs.extend(
            refs.into_iter()
                .map(|item_ref| item_reference((path, &section.location), item_ref)),
        );
    }
    let references: Vec<&Reference> = item_refs.iter().map(|(_, reference)| reference).collect();
    let items = resolution
        .load(transaction, ContentKind::Item, &references)
        .await?;
    // A test may refer to thousands of items, so each is dropped once read,
    // but for what the test is checked and pinned with.
    let keep = |item: AssessmentItem| (DeclaredVariables::of(&item), item.stimulus_refs);
    let read_items = resolution
        .read(transaction, ContentKind::Item, &items, keep)
        .await?;
    let mut variables = BTreeMap::new();
    let mut stimulus_refs = Vec::new();
    for (path, named) in held(&references) {
        let (Some(stored), Some((declared, refs))) = (items.get(&named), read_items.get(&named))
        else {
            continue;
        };
        let holder = (path.as_str(), &stored.location);
        stimulus_refs.extend(refs.iter().map(|each| stimulus_reference(holder, each)));
        variables.insert(path, declared.clone());
    }
    let references: Vec<&Reference> = stimulus_refs.iter().collect();
    let stimuli = resolution
        .load(transaction, ContentKind::Stimulus, &references)
        .await?;
    if !resolution.unresolved.is_empty() {
        return Err(ApiError::new(
            Code::InvalidContent,
            "the test has references that resolve to nothing in its root; errors lists each",
        )
        .with_errors(resolution.unresolved));
    }
    check_with_documents(&location.path, tree, &sections, variables).await?;

    // Every reference resolved, so each item reference finds its item.
    let pinned_items = item_refs
        .iter()
        .filter_map(|(identifier, reference)| {
            let (path, named) = reference.held()?;
            let stored = items.get(&named)?;
            let pinned = PinnedItem {
                reference: identifier.clone(),
                item: ItemId::from(stored.id),
                version: stored.version,
            };
            Some((path, pinned))
        })
        .collect();
    let pinned_stimuli = held(&references).into_iter().filter_map(|(path, named)| {
        let stimulus = stimuli.get(&named)?;
        Some((path, (stimulus.id, stimulus.version)))
    });
    let adaptive = adaptive_sections_among(location, test, |path| {
        let resolved = sections.get(path)?;
        Some((resolved.location.clone(), &resolved.section))
    });
    let pins = Pins {
        items: pinned_items,
        documents: sections
            .iter()
            .map(|(path, section)| (path.clone(), (section.id, section.version)))
            .chain(pinned_stimuli)
            .collect(),
    };
    Ok((pins, adaptive))
}

/// The section documents that the references of `section`, the section
/// document at `location`, name, read, and the descriptions of the items
/// they name, by path, as [`resolve`] resolves those of a test. A reference
/// that resolves to nothing is left out.
pub(super) async fn resolve_section(
    transaction: &mut Transaction,
    location: &Location,
    section: &AssessmentSection,
) -> Result<Referenced, ApiError> {
    let mut resolution = Resolution::within(u64::MAX);
    let holder = (location.path.as_str(), location);
    let section_refs = section.section_refs().into_iter();
    let section_refs = section_refs.map(|section_ref| section_reference(holder, section_ref));
    let sections = resolution
        .sections(transaction, section_refs.collect())
        .await?;
    let mut item_refs: Vec<Reference> = section
        .item_refs()
        .into_iter()
        .map(|item_ref| item_reference(holder, item_ref).1)
        .collect();
    for (path, section) in &sections {
        let refs = section.section.item_refs();
        item_refs.extend(
            refs.into_iter()
                .map(|item_ref| item_reference((path, &section.location), item_ref).1),
        );
    }
    let references: Vec<&Reference> = item_refs.iter().collect();
    let items = resolution
        .load(transaction, ContentKind::Item, &references)
        .await?;
    let describe = |item: AssessmentItem| item.describe();
    let items = resolution
        .read(transaction, ContentKind::Item, &items, describe)
        .await?;
    Ok(Referenced {
        sections: sections
            .into_iter()
            .map(|(path, resolved)| (path, resolved.section))
            .collect(),
        items: held(&references)
            .into_iter()
            .filter_map(|(path, named)| Some((path, items.get(&named)?.clone())))
            .collect(),
        plays_sound: false,
    })
}

/// The section documents version `version` of `test` pins, read, and the
/// descriptions of the items it pins, by the path the test's root holds each
/// at, which its references name, and whether a stimulus it pins plays a
/// sound.
pub(super) async fn read_pinned(
    transaction: &mut Transaction,
    test: TestId,
    version: i32,
) -> Result<Referenced, ApiError> {
    let mut sections = BTreeMap::new();
    let mut items = BTreeMap::new();
    let mut stimuli = BTreeMap::new();
    for held in pins::list_held(transaction, test, version).await? {
        let of_kind = match held.kind {
            ContentKind::Item => &mut items,
            ContentKind::Stimulus => &mut stimuli,
            _ => &mut sections,
        };
        of_kind.insert((held.held_root, held.held_path), held.stored);
    }
    let mut resolution = Resolution::within(u64::MAX);
    let whole = |section: AssessmentSection| section;
    let sections = resolution
        .read(transaction, ContentKind::Section, &sections, whole)
        .await?;
    let describe = |item: AssessmentItem| item.describe();
    let items = resolution
        .read(transaction, ContentKind::Item, &items, describe)
        .await?;
    let plays_sound = |stimulus: AssessmentStimulus| stimulus.describe().plays_sound;
    let stimuli = resolution
        .read(transaction, ContentKind::Stimulus, &stimuli, plays_sound)
        .await?;
    // Each is named by the test's root and the path at which it holds it.
    let by_path = |((_, path), document)| (path, document);
    Ok(Referenced {
        sections: sections.into_iter().map(by_path).collect(),
        items: items
            .into_iter()
            .map(|((_, path), description)| (path, description))
            .collect(),
        plays_sound: stimuli.into_values().any(|plays| plays),
    })
}

/// The stimuli that the items among `versions`, each a content object and
/// the number of its version, refer to, each in the version its path holds.
///
/// # Errors
///
/// Refuses, at `field`, the member of the request that names the items, each
/// reference that resolves to nothing.
pub(super) async fn resolve_stimuli(
    transaction: &mut Transaction,
    versions: &[(Uuid, i32)],
    field: &str,
) -> Result<BTreeSet<(Uuid, i32)>, ApiError> {
    let sizes = versions::list_sizes(transaction, versions).await?;
    let items = sizes
        .into_iter()
        .filter(|size| size.kind == ContentKind::Item)
        .map(|size| {
            let held = (size.location.root, size.location.path.clone());
            let stored = StoredVersion {
                id: size.id,
                version: size.version,
                location: size.location,
                bytes: size.bytes,
            };
            (held, stored)
        })
        .collect();
    let mut resolution = Resolution::within(u64::MAX);
    let keep = |item: AssessmentItem| item.stimulus_refs;
    let read = resolution
        .read(transaction, ContentKind::Item, &items, keep)
        .await?;
    let references: Vec<Reference> = read
        .iter()
        .flat_map(|(held, refs)| {
            let holder = (held.1.as_str(), &items[held].location);
            refs.iter()
                .map(move |each| stimulus_reference(holder, each))
        })
        .collect();
    let references: Vec<&Reference> = references.iter().collect();
    let stimuli = resolution
        .load(transaction, ContentKind::Stimulus, &references)
        .await?;
    if !resolution.unresolved.is_empty() {
        let refused = resolution
            .unresolved
            .into_iter()
            .map(|invalid| match invalid {
                Invalid::File { file, detail, .. } => {
                    Invalid::field(field, format!("holds the item at {file}, whose {detail}"))
                }
                invalid => invalid,
            });
        return Err(ApiError::invalid_request(refused.collect()));
    }
    let versions = stimuli.values().map(|stored| (stored.id, stored.version));
    Ok(versions.collect())
}

/// A reference from a document to another of its root.
#[derive(Debug)]
struct Reference {
    /// The path at which the root of the test or the section document holds
    /// the document with the reference, which names it in a refusal.
    file: String,
    /// Where the document with the reference was stored, against which it
    /// resolves.
    holder: Location,
    /// What it is, such as `item reference I1`, for a refusal.
    what: String,
    /// The URI of the document it names, relative to the holder.
    href: String,
}

impl Reference {
    /// The root and the path within it the reference names, or `None` when
    /// it names no path within the root.
    fn resolved(&self) -> Option<(RootId, String)> {
        let path = resolve_href(&self.holder.path, &self.href)?;
        Some((self.holder.root, path.as_str().to_owned()))
    }

    /// The path at which the root of the test or the section document holds
    /// what the reference names, in the directory that holds the document
    /// with the reference, and what [`Reference::resolved`] gives.
    fn held(&self) -> Option<(String, (RootId, String))> {
        let (root, path) = self.resolved()?;
        let directory = self.file.strip_suffix(&self.holder.path)?;
        Some((format!("{directory}{path}"), (root, path)))
    }
}

/// Each path that `references` give what they name, with the root and the
/// path it was stored at.
fn held(references: &[&Reference]) -> BTreeMap<String, (RootId, String)> {
    references
        .iter()
        .filter_map(|reference| reference.held())
        .collect()
}

/// The item reference `item_ref`, held by the document that the root of the
/// test holds at `path` and that was stored at `holder`, with its
/// identifier, which the test version pins.
fn item_reference(
    (path, holder): (&str, &Location),
    item_ref: &AssessmentItemRef,
) -> (Identifier, Reference) {
    let reference = Reference {
        file: path.to_owned(),
        holder: holder.clone(),
        what: format!("item reference {}", item_ref.identifier),
        href: item_ref.href.clone(),
    };
    (item_ref.identifier.clone(), reference)
}

/// The section reference `section_ref`, held as [`item_reference`] states.
fn section_reference(
    (path, holder): (&str, &Location),
    section_ref: &AssessmentSectionRef,
) -> Reference {
    Reference {
        file: path.to_owned(),
        holder: holder.clone(),
        what: format!("section reference {}", section_ref.identifier),
        href: section_ref.href.clone(),
    }
}

/// The stimulus reference `stimulus_ref`, held as [`item_reference`] states.
fn stimulus_reference(
    (path, holder): (&str, &Location),
    stimulus_ref: &AssessmentStimulusRef,
) -> Reference {
    Reference {
        file: path.to_owned(),
        holder: holder.clone(),
        what: format!("stimulus reference {}", stimulus_ref.identifier),
        href: stimulus_ref.href.clone(),
    }
}

/// A section document a test's references resolve to.
#[derive(Debug)]
struct ResolvedSection {
    /// The section.
    id: Uuid,
    /// The number of the version.
    version: i32,
    /// Where it was stored.
    location: Location,
    /// The section document, read.
    section: AssessmentSection,
}

/// The resolution of a test's references, which collects each reference
/// that resolves to nothing.
struct Resolution {
    unresolved: Vec<Invalid>,
    /// The memory left for the documents referred to.
    left: u64,
    /// The text left for the section documents held at a second path or a
    /// later one, which sections placed in placed ones could double with
    /// each root.
    repeated: u64,
}

impl Resolution {
    /// A resolution that reads documents within `bytes` of memory.
    fn within(bytes: u64) -> Self {
        Self {
            unresolved: Vec::new(),
            left: bytes,
            repeated: MAX_REFERENCED_BYTES,
        }
    }

    /// What `keep` keeps of each of `stored`, versions of `kind` by the root
    /// and the path that hold them, read with its parts. Section documents are held
    /// together, and take from what is left for the others; an item is
    /// dropped before the next.
    ///
    /// # Errors
    ///
    /// Refuses a document that takes more memory than is left.
    async fn read<D, T>(
        &mut self,
        transaction: &mut Transaction,
        kind: ContentKind,
        stored: &BTreeMap<(RootId, String), StoredVersion>,
        keep: fn(D) -> T,
    ) -> Result<BTreeMap<(RootId, String), T>, ApiError>
    where
        D: TryFrom<Document> + 'static,
        T: Send + 'static,
    {
        let held: Vec<(&(RootId, String), &StoredVersion)> = stored.iter().collect();
        let size = |stored: &StoredVersion| u64::try_from(stored.bytes).unwrap_or(u64::MAX);
        let mut read = BTreeMap::new();
        for batch in batches(&held, READ_AT_ONCE_BYTES, |(_, stored)| size(stored)) {
            if let Some(((_, path), _)) = batch.iter().find(|(_, stored)| size(stored) > self.left)
            {
                return Err(too_large(path));
            }
            let versions: Vec<(Uuid, i32)> = batch
                .iter()
                .map(|(_, stored)| (stored.id, stored.version))
                .collect();
            let texts = versions::list_documents(transaction, &versions).await?;
            let mut documents = Vec::with_capacity(batch.len());
            for ((_, path), stored) in batch {
                // The transaction holds the objects locked, so none is gone.
                // Several paths may hold one version.
                let text = texts
                    .get(&(stored.id, stored.version))
                    .cloned()
                    .ok_or_else(|| ApiError::unusable_stored("content", "a version is gone"))?;
                let left = self.left.checked_sub(reading_bytes(&text));
                let left = left.ok_or_else(|| too_large(path))?;
                if kind == ContentKind::Section {
                    self.left = left;
                }
                documents.push((stored.location.clone(), text));
            }
            let kept = parts::read_stored_keeping(transaction, documents, keep).await?;
            let held = batch.iter().map(|(held, _)| (*held).clone());
            read.extend(held.zip(kept));
        }
        Ok(read)
    }

    /// The section documents the section references `pending` name, and
    /// those of the section documents they name, by the path the root of the
    /// test holds each at.
    ///
    /// # Errors
    ///
    /// Refuses documents held at so many paths that the text of all but the
    /// first of each is longer than [`MAX_REFERENCED_BYTES`].
    async fn sections(
        &mut self,
        transaction: &mut Transaction,
        mut pending: Vec<Reference>,
    ) -> Result<BTreeMap<String, ResolvedSection>, ApiError> {
        let mut sections = BTreeMap::new();
        // Each round reads the section documents the previous one's refer to
        // at paths that no earlier round met, so the rounds end.
        while !pending.is_empty() {
            pending.retain(|reference| {
                reference
                    .held()
                    .is_none_or(|(path, _)| !sections.contains_key(&path))
            });
            let new: Vec<&Reference> = pending.iter().collect();
            let stored = self.load(transaction, ContentKind::Section, &new).await?;
            let whole = |section: AssessmentSection| section;
            let read = self
                .read(transaction, ContentKind::Section, &stored, whole)
                .await?;
            let mut met = BTreeSet::new();
            let mut next = Vec::new();
            for (path, named) in held(&new) {
                let (Some(stored), Some(section)) = (stored.get(&named), read.get(&named)) else {
                    continue;
                };
                if !met.insert(named) {
                    let bytes = u64::try_from(stored.bytes).unwrap_or(u64::MAX);
                    let left = self.repeated.checked_sub(bytes);
                    self.repeated = left.ok_or_else(|| too_large(&path))?;
                }
                let refs = section.section_refs().into_iter();
                next.extend(
                    refs.map(|section_ref| {
                        section_reference((&path, &stored.location), section_ref)
                    }),
                );
                let resolved = ResolvedSection {
                    id: stored.id,
                    version: stored.version,
                    location: stored.location.clone(),
                    section: section.clone(),
                };
                sections.insert(path, resolved);
            }
            pending = next;
        }
        Ok(sections)
    }

    /// The version of a content object of `kind` that the path each of
    /// `references` names holds, by root and path, recording each reference
    /// that names no path, or a path that holds no such object.
    async fn load(
        &mut self,
        transaction: &mut Transaction,
        kind: ContentKind,
        references: &[&Reference],
    ) -> Result<BTreeMap<(RootId, String), StoredVersion>, ApiError> {
        let named: BTreeSet<(RootId, String)> = references
            .iter()
            .filter_map(|reference| reference.resolved())
            .collect();
        let named: Vec<(RootId, &str)> = named
            .iter()
            .map(|(root, path)| (*root, path.as_str()))
            .collect();
        let mut listed = versions::list_by_paths(transaction, &named).await?;
        listed.retain(|held| held.kind == kind);
        // An object a deletion removed before it was locked resolves to
        // nothing.
        let ids: Vec<Uuid> = listed.iter().map(|held| held.stored.id).collect();
        locks::lock_content_objects(transaction, &ids, LockMode::Shared).await?;
        let kept = versions::list_held(transaction, &ids).await?;
        let stored: BTreeMap<(RootId, String), StoredVersion> = listed
            .into_iter()
            .filter(|held| kept.contains(&held.stored.id))
            .map(|held| ((held.held_root, held.held_path), held.stored))
            .collect();
        for reference in references {
            let resolved = reference.resolved();
            if resolved
                .as_ref()
                .is_none_or(|named| !stored.contains_key(named))
            {
                let outcome = if resolved.is_some() {
                    format!("which is not {} of the root", article(kind))
                } else {
                    "which is not a path within the root".to_owned()
                };
                self.unresolved.push(Invalid::file(
                    reference.file.as_str(),
                    None,
                    format!("{} names {}, {outcome}", reference.what, reference.href),
                ));
            }
        }
        Ok(stored)
    }
}

/// `kind`'s noun with its indefinite article.
fn article(kind: ContentKind) -> String {
    match kind {
        ContentKind::Item => "an item".to_owned(),
        kind => format!("a {}", kind.noun()),
    }
}

/// The refusal of a test for the document at `path`, with which those it
/// refers to take more than [`MAX_REFERENCED_BYTES`].
fn too_large(path: &str) -> ApiError {
    let detail = format!(
        "the documents the test refers to take more than {MAX_REFERENCED_BYTES} bytes of memory to read"
    );
    ApiError::new(
        Code::InvalidContent,
        "the documents the test refers to are too large together; divide them among tests",
    )
    .with_errors([Invalid::file(path, None, detail)])
}

/// Refuses the test at `path` whose tree is `tree` when it is invalid read
/// with `sections`, the section documents its references resolve to, and
/// `items`, the variables of the items they resolve to, each named by its
/// path.
async fn check_with_documents(
    path: &str,
    tree: &Element,
    sections: &BTreeMap<String, ResolvedSection>,
    items: BTreeMap<String, DeclaredVariables>,
) -> Result<(), ApiError> {
    if sections.is_empty() && items.is_empty() {
        return Ok(());
    }
    let (path, tree) = (path.to_owned(), tree.clone());
    let sections: BTreeMap<String, AssessmentSection> = sections
        .iter()
        .map(|(path, resolved)| (path.clone(), resolved.section.clone()))
        .collect();
    blocking::run(move || {
        let resolve =
            |referrer: Option<&str>, href: &str| resolve_href(referrer.unwrap_or(&path), href);
        AssessmentTest::read_tree_with_documents(
            &tree,
            |referrer, href| {
                let (name, section) = sections.get_key_value(resolve(referrer, href)?.as_str())?;
                Some((name.as_str(), section))
            },
            |referrer, href| items.get(resolve(referrer, href)?.as_str()),
        )
        .map(drop)
        .map_err(documents::invalid)
    })
    .await
}
