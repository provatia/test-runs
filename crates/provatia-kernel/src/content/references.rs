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
use std::sync::Arc;

use provatia_qti::xml::Element;
use provatia_qti::{
    AssessmentItem, AssessmentItemRef, AssessmentSection, AssessmentSectionRef, AssessmentStimulus,
    AssessmentStimulusRef, AssessmentTest, DeclaredVariables, Description, Identifier,
    VendorExtension,
};
use provatia_qti_package::{package_path, resolve_href};
use uuid::Uuid;

use super::Location;
use super::cache::TESTS_BYTES;
use super::documents::{self, Document, Measure};
use super::objects::{self, Hold};
use super::packages::batches;
use super::pins::{self, PinnedItem, Pins};
use super::test_content::{AdaptiveSection, adaptive_sections_among};
use super::versions::{self, StoredVersion};
use crate::api::blocking;
use crate::api::problem::{ApiError, Code, Invalid};
use crate::database::Transaction;
use crate::id::{ContentKind, ItemId, RootId, TestId};

/// The memory that the documents read at once take: 8 MiB, or that of one
/// document of more.
const READ_AT_ONCE_BYTES: u64 = 8 * 1024 * 1024;

/// The text of an item at most, with that of its stimuli at each reference to
/// one. A candidate who opens the item is sent all of it, and an item may
/// refer a thousand times to one stimulus.
const MAX_PRESENTED_BYTES: u64 = 8 * 1024 * 1024;

/// The section documents a test or a section document refers to, read, and
/// what describes the items it refers to, by the path its root holds each at.
#[derive(Debug)]
pub(super) struct Referenced {
    /// The section documents.
    pub(super) sections: BTreeMap<String, Arc<HeldSection>>,
    /// The items, one shared by the paths of an item.
    pub(super) items: BTreeMap<String, Arc<HeldItem>>,
    /// Whether a shared stimulus that a test version pins plays a sound;
    /// `false` for a section document, whose items' stimuli are not read.
    pub(super) plays_sound: bool,
}

/// What the test `test`, whose tree is `tree`, pins when it is stored at
/// `location`, its references resolved by path within the root it is placed
/// in, and its adaptive sections, as [`adaptive_sections_among`] lists them.
/// The test, which takes `memory` bytes once read, is read again with the
/// section documents and the items its references resolve to, which reading
/// checks with it.
///
/// # Errors
///
/// Refuses a test with a reference that resolves to nothing, listing each
/// such reference by the document that holds it, one with a path that leads to
/// two versions, listing each such path, and one that is invalid read with its
/// section documents and items, or that [`refuse_large`] or
/// [`pins::refuse_many`] refuses.
pub(super) async fn resolve(
    transaction: &mut Transaction,
    (location, memory): (&Location, u64),
    test: &AssessmentTest,
    tree: &Element,
) -> Result<(Pins, Vec<AdaptiveSection>), ApiError> {
    let mut resolution = Resolution::of(location, memory);
    let Followed {
        sections,
        section_versions,
        item_refs,
        items,
    } = resolution
        .follow(transaction, test.section_refs(), test.item_refs())
        .await?;
    // A test may refer to thousands of items, so each is dropped once read,
    // but for what the test is checked and pinned with.
    let keep = |item: AssessmentItem| {
        let variables = Arc::new(DeclaredVariables::of(&item));
        (variables, item.stimulus_refs)
    };
    let read_items = read(transaction, items.values(), keep).await?;
    let mut held_items: BTreeMap<String, &StoredVersion> = BTreeMap::new();
    for (path, named) in held(item_refs.iter().map(|(_, reference)| reference)) {
        if let Some(stored) = items.get(&named) {
            let other = held_items.insert(path.clone(), stored);
            resolution.require_same(&path, other.map(StoredVersion::key), stored.key());
        }
    }
    let held_items: Vec<(String, &StoredVersion)> = held_items.into_iter().collect();
    let mut variables = BTreeMap::new();
    let mut stimulus_refs = BTreeMap::new();
    for (path, stored) in &held_items {
        if let Some((declared, refs)) = read_items.get(&stored.key()) {
            variables.insert(path.clone(), Arc::clone(declared));
            stimulus_refs.insert(stored.key(), refs.as_slice());
        }
    }
    let others = item_refs.len() + sections.len();
    let pinned_stimuli = resolution
        .stimuli(transaction, &held_items, &stimulus_refs, others)
        .await?;
    resolution.finish()?;
    check_with_documents(&location.path, tree, sections.clone(), variables).await?;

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
    let adaptive = adaptive_sections_among(location, test, |path| {
        let held = sections.get(path)?;
        Some((held.location.clone(), &held.section))
    });
    let pins = Pins {
        items: pinned_items,
        documents: section_versions.into_iter().chain(pinned_stimuli).collect(),
    };
    Ok((pins, adaptive))
}

/// Checks that the references of `section`, the section document at
/// `location`, which takes `memory` bytes once read, lead to section
/// documents and items, as those of a test do, and holds these until the
/// transaction ends.
///
/// # Errors
///
/// Refuses a section document with a reference that resolves to nothing,
/// listing each, or that [`refuse_large`] refuses.
pub(super) async fn require_of_section(
    transaction: &mut Transaction,
    (location, memory): (&Location, u64),
    section: &AssessmentSection,
) -> Result<(), ApiError> {
    let mut resolution = Resolution::of(location, memory);
    resolution
        .follow(transaction, section.section_refs(), section.item_refs())
        .await?;
    resolution.finish()
}

/// Checks the stimulus references of `item`, the item at `location`, which
/// takes `measure`, as [`require_of_section`] does those of a section
/// document.
///
/// # Errors
///
/// As [`require_of_section`], and refuses an item that [`refuse_long`] does.
pub(super) async fn require_of_item(
    transaction: &mut Transaction,
    (location, measure): (&Location, Measure),
    item: &AssessmentItem,
) -> Result<(), ApiError> {
    let holder = (location.path.as_str(), location);
    let refs = item.stimulus_refs.iter();
    let references: Vec<Reference> = refs.map(|it| stimulus_reference(holder, it)).collect();
    let named: Vec<&Reference> = references.iter().collect();
    let mut resolution = Resolution::of(location, measure.memory);
    let stimuli = resolution
        .load(transaction, ContentKind::Stimulus, &named)
        .await?;
    resolution.finish()?;
    let sent = presented_bytes(measure, &references, &stimuli);
    refuse_long([(location.path.as_str(), sent)])
}

/// The section documents that the references of `section`, the section
/// document at `location`, which takes `memory` bytes once read, lead to,
/// read, and what describes the items, by path. A reference of an earlier
/// version may resolve to nothing by now, and is left out.
///
/// # Errors
///
/// Refuses a section document that [`refuse_large`] refuses.
pub(super) async fn resolve_section(
    transaction: &mut Transaction,
    (location, memory): (&Location, u64),
    section: &AssessmentSection,
) -> Result<Referenced, ApiError> {
    let Followed {
        sections,
        item_refs,
        items,
        ..
    } = Resolution::of(location, memory)
        .follow(transaction, section.section_refs(), section.item_refs())
        .await?;
    let kept = |item: AssessmentItem| HeldItem::of(&item);
    let described = read(transaction, items.values(), kept).await?;
    Ok(Referenced {
        sections,
        items: held(item_refs.iter().map(|(_, reference)| reference))
            .into_iter()
            .filter_map(|(path, named)| {
                let item = described.get(&items.get(&named)?.key())?;
                Some((path, Arc::clone(item)))
            })
            .collect(),
        plays_sound: false,
    })
}

/// The section documents version `version` of `test` pins, read, and what
/// describes the items it pins, by the path the test's root holds each at,
/// which its references name, and whether a stimulus it pins plays a sound.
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
        of_kind.insert(held.held_path, held.stored);
    }
    let whole = |section: AssessmentSection| section;
    let mut whole_sections = read(transaction, sections.values(), whole).await?;
    let kept = |item: AssessmentItem| HeldItem::of(&item);
    let described = read(transaction, items.values(), kept).await?;
    let plays_sound = |stimulus: AssessmentStimulus| stimulus.describe().plays_sound;
    let stimuli = read(transaction, stimuli.values(), plays_sound).await?;
    Ok(Referenced {
        sections: sections
            .into_iter()
            .filter_map(|(path, stored)| {
                let section = whole_sections.remove(&stored.key())?;
                let held = HeldSection {
                    path: path.clone(),
                    location: stored.location,
                    section,
                };
                Some((path, Arc::new(held)))
            })
            .collect(),
        items: items
            .into_iter()
            .filter_map(|(path, stored)| {
                let item = described.get(&stored.key())?;
                Some((path, Arc::clone(item)))
            })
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
        .iter()
        .filter(|size| size.kind == ContentKind::Item)
        .map(|size| &size.stored);
    let keep = |item: AssessmentItem| item.stimulus_refs;
    let refs = read(transaction, items.clone(), keep).await?;
    let references: Vec<Reference> = items
        .filter_map(|item| Some((item, refs.get(&item.key())?)))
        .flat_map(|(item, refs)| {
            let holder = (item.location.path.as_str(), &item.location);
            refs.iter()
                .map(move |stimulus_ref| stimulus_reference(holder, stimulus_ref))
        })
        .collect();
    let references: Vec<&Reference> = references.iter().collect();
    let (stimuli, unresolved) = load(transaction, ContentKind::Stimulus, &references).await?;
    if unresolved.is_empty() {
        return Ok(stimuli.values().map(StoredVersion::key).collect());
    }
    let refused = unresolved.into_iter().map(|invalid| match invalid {
        Invalid::File { file, detail, .. } => {
            Invalid::field(field, format!("holds the item at {file}, whose {detail}"))
        }
        invalid => invalid,
    });
    Err(ApiError::invalid_request(refused.collect()))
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

/// Each path that `references` give what they name, with each root and path
/// that they name there: several where documents of two roots refer to it.
fn held<'r>(
    references: impl IntoIterator<Item = &'r Reference>,
) -> BTreeSet<(String, (RootId, String))> {
    references.into_iter().filter_map(Reference::held).collect()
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

/// What is kept of an item that references lead to: a test may refer to
/// thousands.
#[derive(Debug)]
pub(super) struct HeldItem {
    /// Its description.
    pub(super) description: Description,
    /// The first of its vendor-defined extensions, if it has any.
    pub(super) vendor_extension: Option<VendorExtension>,
}

impl HeldItem {
    /// What is kept of `item`.
    fn of(item: &AssessmentItem) -> Arc<Self> {
        Arc::new(Self {
            description: item.describe(),
            vendor_extension: item.vendor_extensions().first().copied(),
        })
    }
}

/// A section document that references lead to, read.
#[derive(Debug, Clone)]
pub(super) struct HeldSection {
    /// The path the root of the document that leads to it holds it at, or
    /// the first of several, by which it is named.
    pub(super) path: String,
    /// Where it was stored, which its assets lie beside.
    pub(super) location: Location,
    /// The section.
    pub(super) section: AssessmentSection,
}

/// What the references of a document lead to, through section documents at
/// any depth.
#[derive(Debug)]
struct Followed {
    /// The section documents, by each path the root of the document holds
    /// them at.
    sections: BTreeMap<String, Arc<HeldSection>>,
    /// The version of each, by the same paths, which a test version pins.
    section_versions: BTreeMap<String, (Uuid, i32)>,
    /// The item references of the document and of its section documents, each
    /// with its identifier, which a test version pins.
    item_refs: Vec<(Identifier, Reference)>,
    /// The item versions that they name, by where they are.
    items: BTreeMap<(RootId, String), StoredVersion>,
}

/// What `keep` keeps of each of `stored`, once read, by its object
/// and number. Each document is dropped once kept.
async fn read<'s, D, T>(
    transaction: &mut Transaction,
    stored: impl Iterator<Item = &'s StoredVersion>,
    keep: fn(D) -> T,
) -> Result<BTreeMap<(Uuid, i32), T>, ApiError>
where
    D: TryFrom<Document> + 'static,
    T: Send + 'static,
{
    // Several paths may hold one version, which is read once.
    let stored: BTreeMap<(Uuid, i32), &StoredVersion> =
        stored.map(|stored| (stored.key(), stored)).collect();
    let stored: Vec<&StoredVersion> = stored.into_values().collect();
    let mut read = BTreeMap::new();
    for batch in batches(&stored, READ_AT_ONCE_BYTES, |stored| stored.measure.memory) {
        let versions: Vec<(Uuid, i32)> = batch.iter().map(|stored| stored.key()).collect();
        let mut texts = versions::list_documents(transaction, &versions).await?;
        let mut documents = Vec::with_capacity(batch.len());
        for stored in batch {
            // The transaction holds the objects, so none is gone.
            let text = texts
                .remove(&stored.key())
                .ok_or_else(|| ApiError::unusable_stored("content", "a version is gone"))?;
            documents.push((stored.location.clone(), text));
        }
        let kept = documents::read_stored(documents, keep).await?;
        read.extend(versions.into_iter().zip(kept));
    }
    Ok(read)
}

/// The version of a content object of `kind` that the path each of
/// `references` names holds, by root and path, held until the transaction
/// ends, and a fault for each reference that names no path, or a path that
/// holds no such object.
async fn load(
    transaction: &mut Transaction,
    kind: ContentKind,
    references: &[&Reference],
) -> Result<(BTreeMap<(RootId, String), StoredVersion>, Vec<Invalid>), ApiError> {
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
    // An object a deletion took first resolves to nothing.
    let ids: Vec<Uuid> = listed.iter().map(|held| held.stored.id).collect();
    let kept = objects::hold(transaction, &ids, Hold::Referred).await?;
    let stored: BTreeMap<(RootId, String), StoredVersion> = listed
        .into_iter()
        .filter(|held| kept.contains(&held.stored.id))
        .map(|held| ((held.held_root, held.held_path), held.stored))
        .collect();
    let mut unresolved = Vec::new();
    for reference in references {
        let fault = match reference.held() {
            None => "which is not a path within the root".to_owned(),
            Some((_, named)) if !stored.contains_key(&named) => {
                format!("which is not {} of the root", article(kind))
            }
            Some((path, _)) if package_path(&path).is_none() => {
                "whose path in the test's root would be longer than 1,024 bytes".to_owned()
            }
            Some(_) => continue,
        };
        unresolved.push(Invalid::file(
            reference.file.as_str(),
            None,
            format!("{} names {}, {fault}", reference.what, reference.href),
        ));
    }
    Ok((stored, unresolved))
}

/// The resolution of the references of a test or a section document, which
/// collects each that resolves to nothing, and counts the memory that what
/// they lead to takes.
struct Resolution<'d> {
    /// Where the document is.
    location: &'d Location,
    unresolved: Vec<Invalid>,
    /// The paths that lead to two versions.
    divided: BTreeSet<String>,
    /// The versions that references lead to, each counted once.
    counted: BTreeSet<(Uuid, i32)>,
    /// The memory that the document takes with them once read, in bytes.
    memory: u64,
}

impl<'d> Resolution<'d> {
    /// The resolution of the references of the document at `location`, which
    /// takes `memory` bytes once read.
    fn of(location: &'d Location, memory: u64) -> Self {
        Self {
            location,
            unresolved: Vec::new(),
            divided: BTreeSet::new(),
            counted: BTreeSet::new(),
            memory,
        }
    }

    /// What the section references `section_refs` and the item references
    /// `item_refs` of the document lead to, through section documents at any
    /// depth.
    ///
    /// The root holds a section document at several paths when several
    /// placed ones lead to it. Its references are followed from the first:
    /// the paths double with each root that places two such, while no test
    /// that includes one twice is valid.
    async fn follow<'r>(
        &mut self,
        transaction: &mut Transaction,
        section_refs: impl IntoIterator<Item = &'r AssessmentSectionRef>,
        item_refs: impl IntoIterator<Item = &'r AssessmentItemRef>,
    ) -> Result<Followed, ApiError> {
        let holder = (self.location.path.as_str(), self.location);
        let mut pending: Vec<Reference> = section_refs
            .into_iter()
            .map(|section_ref| section_reference(holder, section_ref))
            .collect();
        let mut item_refs: Vec<(Identifier, Reference)> = item_refs
            .into_iter()
            .map(|item_ref| item_reference(holder, item_ref))
            .collect();
        let mut sections = BTreeMap::new();
        let mut section_versions = BTreeMap::new();
        let mut met: BTreeMap<(Uuid, i32), Arc<HeldSection>> = BTreeMap::new();
        // Each round reads the section documents that the previous one's
        // refer to and no earlier round read, so the rounds end.
        while !pending.is_empty() {
            let references: Vec<&Reference> = pending.iter().collect();
            let stored = self
                .load(transaction, ContentKind::Section, &references)
                .await?;
            let unread = stored
                .values()
                .filter(|stored| !met.contains_key(&stored.key()));
            let whole = |section: AssessmentSection| section;
            let mut read = read(transaction, unread, whole).await?;
            let mut next = Vec::new();
            for (path, named) in held(references) {
                let Some(stored) = stored.get(&named) else {
                    continue;
                };
                if let Some(section) = read.remove(&stored.key()) {
                    let holder = (path.as_str(), &stored.location);
                    let refs = section.section_refs().into_iter();
                    next.extend(refs.map(|section_ref| section_reference(holder, section_ref)));
                    let refs = section.item_refs().into_iter();
                    item_refs.extend(refs.map(|item_ref| item_reference(holder, item_ref)));
                    let held = HeldSection {
                        path: path.clone(),
                        location: stored.location.clone(),
                        section,
                    };
                    met.insert(stored.key(), Arc::new(held));
                }
                if let Some(section) = met.get(&stored.key()) {
                    let other = section_versions.insert(path.clone(), stored.key());
                    self.require_same(&path, other, stored.key());
                    sections.insert(path, Arc::clone(section));
                }
            }
            pending = next;
        }
        let references: Vec<&Reference> =
            item_refs.iter().map(|(_, reference)| reference).collect();
        let items = self
            .load(transaction, ContentKind::Item, &references)
            .await?;
        Ok(Followed {
            sections,
            section_versions,
            item_refs,
            items,
        })
    }

    /// The version of each stimulus that `items`, by path, name with
    /// `stimulus_refs`, the references of each item version, by each path
    /// the root of the test holds it at.
    ///
    /// An item may stand at a thousand paths and name thousands of stimuli,
    /// so its references are resolved once, and from the longest of its
    /// paths, which leads to the longest path of a stimulus.
    ///
    /// # Errors
    ///
    /// Refuses a document that [`refuse_large`] refuses with them, or that
    /// [`pins::refuse_many`] does with the `others` that it leads to, and one
    /// that leads to an item which [`refuse_long`] refuses.
    async fn stimuli(
        &mut self,
        transaction: &mut Transaction,
        items: &[(String, &StoredVersion)],
        stimulus_refs: &BTreeMap<(Uuid, i32), &[AssessmentStimulusRef]>,
        others: usize,
    ) -> Result<BTreeMap<String, (Uuid, i32)>, ApiError> {
        let mut longest: BTreeMap<(Uuid, i32), (&str, &StoredVersion)> = BTreeMap::new();
        for (path, stored) in items {
            let held = longest.entry(stored.key()).or_insert((path, stored));
            if path.len() > held.0.len() {
                held.0 = path;
            }
        }
        let references: BTreeMap<(Uuid, i32), Vec<Reference>> = longest
            .iter()
            .map(|(item, (path, held))| {
                let holder = (*path, &held.location);
                let refs = stimulus_refs.get(item).copied().unwrap_or_default();
                let refs = refs.iter().map(|it| stimulus_reference(holder, it));
                (*item, refs.collect())
            })
            .collect();
        let all: Vec<&Reference> = references.values().flatten().collect();
        let stored = self.load(transaction, ContentKind::Stimulus, &all).await?;
        refuse_long(references.iter().filter_map(|(item, references)| {
            let (path, held) = longest.get(item)?;
            Some((*path, presented_bytes(held.measure, references, &stored)))
        }))?;
        let named: BTreeMap<_, BTreeMap<_, _>> = references
            .iter()
            .map(|(item, refs)| {
                let named = refs.iter().filter_map(|reference| {
                    let named = reference.resolved()?;
                    let stimulus = stored.get(&named)?.key();
                    Some((named.1, stimulus))
                });
                (item, named.collect())
            })
            .collect();
        let presented = items.iter().filter_map(|(_, item)| named.get(&item.key()));
        pins::refuse_many(others + presented.map(BTreeMap::len).sum::<usize>())?;
        let mut stimuli = BTreeMap::new();
        for (path, item) in items {
            // The root holds what an item names beside the item.
            let Some(directory) = path.strip_suffix(&item.location.path) else {
                continue;
            };
            for (named, stimulus) in named.get(&item.key()).into_iter().flatten() {
                let path = format!("{directory}{named}");
                let other = stimuli.insert(path.clone(), *stimulus);
                self.require_same(&path, other, *stimulus);
            }
        }
        Ok(stimuli)
    }

    /// What [`load`] gives, recording the references that resolve to
    /// nothing, and counting what the versions take.
    ///
    /// # Errors
    ///
    /// Refuses a document that [`refuse_large`] refuses with them.
    async fn load(
        &mut self,
        transaction: &mut Transaction,
        kind: ContentKind,
        references: &[&Reference],
    ) -> Result<BTreeMap<(RootId, String), StoredVersion>, ApiError> {
        let (stored, unresolved) = load(transaction, kind, references).await?;
        self.unresolved.extend(unresolved);
        for stored in stored.values() {
            if self.counted.insert(stored.key()) {
                self.memory = self.memory.saturating_add(stored.measure.memory);
            }
        }
        refuse_large([(self.location.path.as_str(), self.memory)])?;
        Ok(stored)
    }

    /// Records that `path`, which leads to `version`, led another reference to
    /// `other`, where that is another one: a test holds one at a path.
    fn require_same(&mut self, path: &str, other: Option<(Uuid, i32)>, version: (Uuid, i32)) {
        if other.is_some_and(|other| other != version) {
            self.divided.insert(path.to_owned());
        }
    }

    /// Refuses the document when a reference resolved to nothing, or a path to
    /// two versions.
    fn finish(self) -> Result<(), ApiError> {
        if self.unresolved.is_empty() && self.divided.is_empty() {
            return Ok(());
        }
        let divided = self.divided.iter().map(|path| {
            Invalid::file(
                path,
                None,
                "leads to two versions, since what refers to it was stored in two roots: store \
                 each document that refers to it at its path in this root first",
            )
        });
        Err(ApiError::new(
            Code::InvalidContent,
            "the document has references that resolve to nothing in its root, or to two versions \
             at one path; errors lists each",
        )
        .with_errors(self.unresolved.into_iter().chain(divided)))
    }
}

/// `kind`'s noun with its indefinite article.
fn article(kind: ContentKind) -> String {
    match kind {
        ContentKind::Item => "an item".to_owned(),
        kind => format!("a {}", kind.name()),
    }
}

/// The bytes of text that a candidate is sent of an item that takes
/// `measure`, with those of `stimuli` at each of `references`, its references
/// to them.
fn presented_bytes(
    measure: Measure,
    references: &[Reference],
    stimuli: &BTreeMap<(RootId, String), StoredVersion>,
) -> u64 {
    let named = references
        .iter()
        .filter_map(|reference| stimuli.get(&reference.resolved()?));
    let named: u64 = named.map(|stimulus| stimulus.measure.text_bytes).sum();
    measure.text_bytes + named
}

/// Refuses `documents`, each the path of a document and the memory that it
/// takes, read with what it leads to, in bytes, when one takes more than the
/// [`TESTS_BYTES`] that an instance keeps tests in.
pub(super) fn refuse_large<'p>(
    documents: impl IntoIterator<Item = (&'p str, u64)>,
) -> Result<(), ApiError> {
    refuse_past(TESTS_BYTES, documents, |taken, limit| {
        format!(
            "takes {taken} MiB of memory or more, read with what it refers to, and may take \
             {limit} MiB: divide it, or store what it refers to without it"
        )
    })
}

/// Refuses `items`, each the path of an item and what [`presented_bytes`]
/// counts of it, when one is sent more than [`MAX_PRESENTED_BYTES`].
pub(super) fn refuse_long<'p>(
    items: impl IntoIterator<Item = (&'p str, u64)>,
) -> Result<(), ApiError> {
    refuse_past(MAX_PRESENTED_BYTES, items, |held, limit| {
        format!(
            "holds {held} MiB of text with its stimuli, each counted at every reference to it, \
             and may hold {limit} MiB: shorten them, or refer to them fewer times"
        )
    })
}

/// Refuses `documents`, each the path of a document and a number of bytes,
/// when one has more than `limit`, saying of each what `detail` makes of the
/// two in mebibytes.
fn refuse_past<'p>(
    limit: u64,
    documents: impl IntoIterator<Item = (&'p str, u64)>,
    detail: impl Fn(u64, u64) -> String,
) -> Result<(), ApiError> {
    let mebibytes = |bytes: u64| bytes.div_ceil(1024 * 1024);
    let large: Vec<Invalid> = documents
        .into_iter()
        .filter(|(_, bytes)| *bytes > limit)
        .map(|(path, bytes)| Invalid::file(path, None, detail(mebibytes(bytes), mebibytes(limit))))
        .collect();
    if large.is_empty() {
        return Ok(());
    }
    Err(ApiError::new(
        Code::InvalidContent,
        "documents are too large to be delivered; errors lists each",
    )
    .with_errors(large))
}

/// Refuses the test at `path` whose tree is `tree` when it is invalid read
/// with `sections`, the section documents its references resolve to, and
/// `items`, the variables of the items they resolve to, each by its path.
async fn check_with_documents(
    path: &str,
    tree: &Element,
    sections: BTreeMap<String, Arc<HeldSection>>,
    items: BTreeMap<String, Arc<DeclaredVariables>>,
) -> Result<(), ApiError> {
    if sections.is_empty() && items.is_empty() {
        return Ok(());
    }
    let (path, tree) = (path.to_owned(), tree.clone());
    blocking::run(move || {
        let resolve =
            |referrer: Option<&str>, href: &str| resolve_href(referrer.unwrap_or(&path), href);
        AssessmentTest::read_tree_with_documents(
            &tree,
            |referrer, href| {
                let held = sections.get(resolve(referrer, href)?.as_str())?;
                Some((held.path.as_str(), &held.section))
            },
            |referrer, href| {
                items
                    .get(resolve(referrer, href)?.as_str())
                    .map(Arc::as_ref)
            },
        )
        .map(drop)
        .map_err(documents::invalid)
    })
    .await
}
