//! The reading of a test version, only when the instance's cache lacks it:
//! the item versions it pins, and the test, the section documents it pins,
//! and the items no other test version kept holds, from their stored QTI
//! documents.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use provatia_qti::content::PortableCustomInteraction;
use provatia_qti::{
    AdaptiveRef, AdaptiveSelection, AssessmentItem, AssessmentSection, AssessmentSectionRef,
    AssessmentTest, Identifier, ResolvedTest, ScoringComparison, SectionAssembly, TestPartSection,
    VendorExtension,
};
use provatia_qti_package::resolve_href;
use provatia_qti_runtime::{
    ImageFile, ImageSize, ItemContent, ItemImages, ItemSupportError, RECORDING_INTERACTION,
    TestContent, TestContentError, TestSupportError, image_files,
};
use provatia_service::log;
use tokio::sync::OwnedSemaphorePermit;
use uuid::Uuid;

use super::cache::{CachedStimulus, ContentCache, held_by};
use super::cached_test::{CachedItem, CachedTest};
use super::modules::{self, StoredLocations};
use super::pins::{self, PinnedItem};
use super::references::HeldSection;
use super::{Location, documents, versions};
use crate::api::blocking;
use crate::api::problem::{ApiError, Code, Invalid};
use crate::database::{Database, Transaction, tenant_transaction};
use crate::id::{ItemId, RootId, StimulusId, TenantId, TestId};

/// What scores an item in the place of the version its test version pins, as
/// rescorings recorded it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) struct ItemReplacement {
    /// The number of the version, or `None` for the one pinned.
    pub(crate) version: Option<i32>,
    /// Where the item is annulled, the number of the version whose points
    /// every candidate given it has: another than the one that scores it
    /// where that one could not score the attempt.
    pub(crate) annulled: Option<i32>,
}

/// What replaces, in the content an attempt runs, the item versions its
/// delivery's test version pins and its scoring: what rescorings recorded.
/// Each list holds an item once at most, in order of item, so that equal
/// replacements are equal keys of the content cache.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub(crate) struct Replacements {
    /// The versions pinned in the place of those of the test version, which
    /// the attempt is presented and scored with.
    pinned: Vec<(ItemId, ItemReplacement)>,
    /// The versions the attempt's item sessions were re-evaluated against,
    /// which [`TestContent::with_item_version`] places in the content.
    reevaluated: Vec<(ItemId, ItemReplacement)>,
    /// The version of the test whose scoring stands in the place of that of
    /// the version delivered.
    scoring: Option<i32>,
    /// The versions of the test whose stimuli the attempt is presented in the
    /// place of those of the version delivered, and the last of them its own
    /// files, in the order of their rescorings.
    presenting: Vec<i32>,
}

impl Replacements {
    /// The replacements `pinned` and `reevaluated`, each given in any order,
    /// the last given of an item kept, with the scoring and the stimuli of the
    /// test version delivered.
    pub(crate) fn new(
        pinned: impl IntoIterator<Item = (ItemId, ItemReplacement)>,
        reevaluated: impl IntoIterator<Item = (ItemId, ItemReplacement)>,
    ) -> Self {
        let in_order = |items: BTreeMap<ItemId, ItemReplacement>| items.into_iter().collect();
        Self {
            pinned: in_order(pinned.into_iter().collect()),
            reevaluated: in_order(reevaluated.into_iter().collect()),
            scoring: None,
            presenting: Vec::new(),
        }
    }

    /// These with the scoring of version `version` of the test, or with that
    /// of the version delivered for `None`.
    pub(crate) fn scored_by(self, version: Option<i32>) -> Self {
        Self {
            scoring: version,
            ..self
        }
    }

    /// These with the stimuli that `versions`, versions of the test in the
    /// order of their rescorings, pin, and with the files of the last.
    pub(crate) fn presenting(self, versions: Vec<i32>) -> Self {
        Self {
            presenting: versions,
            ..self
        }
    }

    /// What the attempt is presented of these: without the versions its item
    /// sessions were re-evaluated against.
    pub(crate) fn delivered(&self) -> Self {
        Self {
            reevaluated: Vec::new(),
            ..self.clone()
        }
    }

    /// The versions the attempt's item sessions were re-evaluated against.
    pub(crate) fn reevaluated(&self) -> &[(ItemId, ItemReplacement)] {
        &self.reevaluated
    }

    /// What scores `item`: what its sessions were re-evaluated against, or
    /// else what the attempt pins.
    pub(crate) fn of(&self, item: ItemId) -> ItemReplacement {
        let mut items = self.reevaluated.iter().chain(&self.pinned);
        let replaced = items.find(|(replaced, _)| *replaced == item);
        replaced.map_or_else(ItemReplacement::default, |(_, replacement)| *replacement)
    }

    /// The item versions they name.
    fn item_versions(&self) -> impl Iterator<Item = (ItemId, i32)> {
        let items = self.pinned.iter().chain(&self.reevaluated);
        items
            .flat_map(|(item, it)| [it.version, it.annulled].map(|named| Some((*item, named?))))
            .flatten()
    }

    /// The version of the test whose scoring stands in the place of that of
    /// the version delivered.
    pub(crate) fn scoring(&self) -> Option<i32> {
        self.scoring
    }
}

/// Where a test version that the cache lacks is read.
pub(crate) enum Source<'a> {
    /// In the transaction of the work that needs it, which keeps its
    /// connection while the reading waits for room: work of staff or of a
    /// worker, of which an instance does little at once.
    Within(&'a mut Transaction),
    /// In transactions of its own, none of which is open while it waits.
    Apart(&'a Database),
}

impl Source<'_> {
    fn reborrow(&mut self) -> Source<'_> {
        match self {
            Self::Within(transaction) => Source::Within(transaction),
            Self::Apart(database) => Source::Apart(database),
        }
    }
}

/// Version `test_version` of `test`, which `cache` keeps; what it holds is
/// read only when `cache` lacks it.
pub(crate) async fn content(
    transaction: &mut Transaction,
    cache: &ContentCache,
    tenant: TenantId,
    test: TestId,
    test_version: i32,
) -> Result<Arc<CachedTest>, ApiError> {
    replaced(
        transaction,
        cache,
        tenant,
        (test, test_version),
        &Replacements::default(),
    )
    .await
}

/// Version `test_version` of `test` with `replacements`, which `cache`
/// keeps: the item versions the test version pins, those of
/// `replacements.pinned` in their place, and its content with them, with
/// each item reference of an item of `replacements.reevaluated` carrying
/// that version, with the scoring of `replacements.scoring`, with the files of
/// the last of `replacements.presenting`, and with the stimuli that
/// [`presented_stimuli`] finds.
pub(crate) async fn replaced(
    transaction: &mut Transaction,
    cache: &ContentCache,
    tenant: TenantId,
    test: (TestId, i32),
    replacements: &Replacements,
) -> Result<Arc<CachedTest>, ApiError> {
    let source = Source::Within(transaction);
    read(source, (cache, tenant), test, replacements).await
}

/// [`replaced`], what `cache` lacks read from `source`.
pub(super) async fn read(
    mut source: Source<'_>,
    of: (&ContentCache, TenantId),
    test: (TestId, i32),
    replacements: &Replacements,
) -> Result<Arc<CachedTest>, ApiError> {
    let (cache, tenant) = of;
    cache
        .test(tenant, test, replacements, async {
            if replacements.reevaluated.is_empty() {
                return Box::pin(load(source, of, test, replacements)).await;
            }
            let versions = Replacements::new(
                replacements
                    .pinned
                    .iter()
                    .chain(&replacements.reevaluated)
                    .copied(),
                [],
            )
            .scored_by(replacements.scoring)
            .presenting(replacements.presenting.clone());
            let delivered = replacements.delivered();
            let tested = Box::pin(read(source.reborrow(), of, test, &delivered)).await?;
            let carried = Box::pin(read(source, of, test, &versions)).await?;
            carrying(&tested, &carried, &replacements.reevaluated)
        })
        .await
}

/// An adaptive section of a test version, with what creating it on its CAT
/// engine needs.
#[derive(Debug)]
pub(crate) struct AdaptiveSection {
    /// The section's QTI identifier.
    pub(crate) identifier: Identifier,
    /// The engine reference: the `href` of its `qti-adaptive-engine-ref`.
    pub(crate) engine: String,
    /// The identifiers of its item references: its item pool.
    pub(crate) pool: Vec<Identifier>,
    /// The engine's settings for it, when its selection names them.
    pub(crate) settings: Option<SectionFile>,
    /// The items' QTI Usage Data, when its selection names it.
    pub(crate) usagedata: Option<SectionFile>,
    /// The items' QTI Metadata, when its selection names it.
    pub(crate) metadata: Option<SectionFile>,
}

impl AdaptiveSection {
    /// Its engine reference, and its identifier.
    pub(crate) fn reference(&self) -> (&str, &str) {
        (&self.engine, self.identifier.as_str())
    }

    /// The adaptive section `section`, whose selection is `selection`, of
    /// the document that the root of the test holds at `document` and that
    /// was stored at `location`.
    fn of(
        document: &str,
        location: &Location,
        section: &AssessmentSection,
        selection: &AdaptiveSelection,
    ) -> Self {
        let file = |reference: &Option<AdaptiveRef>| {
            reference.as_ref().map(|reference| SectionFile {
                document: document.to_owned(),
                href: reference.href.clone(),
                location: resolve_href(&location.path, &reference.href).map(|path| Location {
                    root: location.root,
                    path: path.as_str().to_owned(),
                }),
            })
        };
        Self {
            identifier: section.identifier.clone(),
            engine: selection.adaptive_engine_ref.href.clone(),
            pool: section
                .item_refs()
                .into_iter()
                .map(|item_ref| item_ref.identifier.clone())
                .collect(),
            settings: file(&selection.adaptive_settings_ref),
            usagedata: file(&selection.usagedata_ref),
            metadata: file(&selection.metadata_ref),
        }
    }

    /// The files its selection names, in the order of the selection's
    /// references.
    pub(crate) fn files(&self) -> impl Iterator<Item = &SectionFile> {
        [&self.settings, &self.usagedata, &self.metadata]
            .into_iter()
            .flatten()
    }
}

/// A file an adaptive section's selection names.
#[derive(Debug)]
pub(crate) struct SectionFile {
    /// The path at which the root of the test holds the document whose
    /// selection names it.
    pub(crate) document: String,
    /// The `href` that names it.
    pub(crate) href: String,
    /// Where it is: in the root that stored the document of the section, at
    /// the path the `href` resolves to from that document; `None` for an
    /// `href` that names no path of the root, as an absolute URL does.
    pub(crate) location: Option<Location>,
}

impl CachedTest {
    /// Its adaptive sections, as [`adaptive_sections_among`] lists them.
    pub(crate) fn adaptive_sections(&self) -> Vec<AdaptiveSection> {
        adaptive_sections_among(&self.location, self.content.test(), |path| {
            let held = self.sections.get(path)?;
            Some((held.location.clone(), &held.section))
        })
    }
}

/// The adaptive sections of `test`, the test at `location`, in document
/// order: those of its test parts, inline or in a section document, which
/// is where the runtime runs an adaptive section; `section` gives the
/// section document at a path with where it was stored.
pub(super) fn adaptive_sections_among<'s>(
    location: &Location,
    test: &'s AssessmentTest,
    section: impl Fn(&str) -> Option<(Location, &'s AssessmentSection)>,
) -> Vec<AdaptiveSection> {
    test.test_parts
        .iter()
        .flat_map(|part| &part.sections)
        .filter_map(|member| match member {
            TestPartSection::Section(inline) => {
                Some((location.path.clone(), location.clone(), &**inline))
            }
            TestPartSection::SectionRef(section_ref) => {
                let path = resolve_href(&location.path, &section_ref.href)?;
                let (stored, section) = section(path.as_str())?;
                Some((path.as_str().to_owned(), stored, section))
            }
        })
        .filter_map(|(path, location, section)| match &section.assembly {
            SectionAssembly::Adaptive(selection) => {
                Some(AdaptiveSection::of(&path, &location, section, selection))
            }
            SectionAssembly::Rules { .. } => None,
        })
        .collect()
}

/// The section documents version `test_version` of `test` pins, by the paths
/// the test's root holds them at.
async fn section_documents(
    transaction: &mut Transaction,
    (test, test_version): (TestId, i32),
) -> Result<BTreeMap<String, HeldSection>, ApiError> {
    let mut held = Vec::new();
    let mut documents = Vec::new();
    for (path, location, document) in
        pins::list_section_documents(transaction, test, test_version).await?
    {
        held.push((path, location.clone()));
        documents.push((location, document));
    }
    let models: Vec<AssessmentSection> =
        documents::read_stored(documents, |section| section).await?;
    Ok(held
        .into_iter()
        .zip(models)
        .map(|((path, location), section)| {
            let held = HeldSection {
                path: path.clone(),
                location,
                section,
            };
            (path, held)
        })
        .collect())
}

/// The shared stimuli `item`, a version `test` pins, refers to, in the order
/// of its references. Each is read from its QTI document only when `cache`,
/// the cache of `tenant`'s content, lacks it.
///
/// # Errors
///
/// Answers 500 when a stimulus the item refers to is not pinned, since
/// creating the test version resolved each.
pub(crate) async fn stimuli(
    transaction: &mut Transaction,
    (cache, tenant): (&ContentCache, TenantId),
    (test, item): (&CachedTest, &CachedItem),
) -> Result<Vec<Arc<CachedStimulus>>, ApiError> {
    let unusable = |detail| ApiError::unusable_stored("content", detail);
    let mut stimuli = Vec::new();
    for path in item.stimulus_paths() {
        let (stimulus, version) = path
            .and_then(|path| test.stimuli.get(&(item.location.root, path)))
            .copied()
            .ok_or_else(|| unusable("a stimulus an item refers to is not pinned"))?;
        let read = async {
            let stored = versions::load_located(transaction, stimulus.uuid(), version)
                .await?
                .ok_or_else(|| unusable("a pinned stimulus is not stored"))?;
            let _room = cache.room_to_read(stored.memory).await?;
            let stimulus = documents::read_stored_one(&stored.location, &stored.document).await?;
            Ok(CachedStimulus {
                stimulus,
                location: stored.location,
            })
        };
        stimuli.push(cache.stimulus(tenant, stimulus, version, read).await?);
    }
    Ok(stimuli)
}

/// Room in `cache` to read versions `versions` of `test`, with all that they
/// pin, and the item versions `items`, held until what they make is built.
///
/// It is taken once for all that a request reads, since two that each held
/// a part and waited for more would wait for each other. The items that
/// another test version kept holds count too, though none reads them again.
async fn room_to_read(
    transaction: &mut Transaction,
    cache: &ContentCache,
    test: (TestId, &[i32]),
    items: impl IntoIterator<Item = (ItemId, i32)>,
) -> Result<OwnedSemaphorePermit, ApiError> {
    let memory = pins::load_memory(transaction, test, items).await?;
    cache.room_to_read(memory).await
}

/// A version of an item, or the refusal to deliver it.
pub(crate) type Deliverable = Result<CachedItem, ApiError>;

/// Those of `versions`, versions of items that `test` pins, that the tenant
/// has, each as the runtime runs it, read off the asynchronous workers. They
/// are not kept in `cache`, whose room they take. One the kernel does not
/// deliver is refused (`content_not_deliverable`): one that uses
/// `qti-custom-interaction` or `qti-custom-operator`, each use listed, or a
/// pattern beyond the bounds the runtime compiles. Storing the version refused
/// what else the runtime does not run.
pub(crate) async fn item_versions(
    transaction: &mut Transaction,
    cache: &ContentCache,
    test: TestId,
    versions: &BTreeSet<(ItemId, i32)>,
) -> Result<BTreeMap<(ItemId, i32), Deliverable>, ApiError> {
    let _room = room_to_read(transaction, cache, (test, &[]), versions.iter().copied()).await?;
    let read = read_items(transaction, versions).await?;
    blocking::run(move || {
        Ok(read
            .into_iter()
            .map(|item| (item.version, item.deliverable()))
            .collect())
    })
    .await
}

/// The stimuli that each of `items`, item versions, is presented with, in
/// order, or else the `href` of the first of its stimulus references whose
/// stimulus none of `versions` of `test` pins, the one delivered and those that
/// rescorings put in place: the stimuli a test version pins are those it was
/// stored with, and no candidate could be shown another.
pub(crate) async fn item_stimuli(
    transaction: &mut Transaction,
    test: TestId,
    versions: (i32, &[i32]),
    items: &[&CachedItem],
) -> Result<Vec<Result<Vec<(StimulusId, i32)>, String>>, ApiError> {
    let pinned = presented_stimuli(transaction, test, versions, items.iter().copied()).await?;
    let stimulus =
        |root: RootId, path: Option<String>| path.and_then(|path| pinned.get(&(root, path)));
    Ok(items
        .iter()
        .map(|item| {
            let references = item.content.item().stimulus_refs.iter();
            references
                .zip(item.stimulus_paths())
                .map(|(stimulus_ref, path)| {
                    let found = stimulus(item.location.root, path).copied();
                    found.ok_or_else(|| stimulus_ref.href.clone())
                })
                .collect()
        })
        .collect())
}

/// How the scoring of version `corrected` of `test` differs from that of the
/// version `scored`, and how the version differs in anything else from the
/// version `delivered`, which keeps a delivery of that one from being scored
/// by it; or `None` when the test has no version `corrected`.
pub(crate) async fn compare_scoring(
    transaction: &mut Transaction,
    cache: &ContentCache,
    test: TestId,
    (delivered, scored, corrected): (i32, i32, i32),
) -> Result<Option<ScoringComparison>, ApiError> {
    let versions = [delivered, scored, corrected];
    let _room = room_to_read(transaction, cache, (test, &versions), []).await?;
    let missing = || ApiError::unusable_stored("content", "a delivered version is not stored");
    let Some(corrected) = StoredTest::read(transaction, (test, corrected)).await? else {
        return Ok(None);
    };
    let in_force = if scored == delivered {
        None
    } else {
        let scored = StoredTest::read(transaction, (test, scored)).await?;
        Some(scored.ok_or_else(missing)?)
    };
    let delivered = StoredTest::read(transaction, (test, delivered))
        .await?
        .ok_or_else(missing)?;
    blocking::run(move || {
        let compared = delivered.compare_scoring(&corrected);
        Ok(Some(match in_force {
            Some(scored) => ScoringComparison {
                differences: compared.differences,
                ..scored.compare_scoring(&corrected)
            },
            None => compared,
        }))
    })
    .await
}

/// A version of a test as stored, with what its references name.
struct StoredTest {
    location: Location,
    document: AssessmentTest,
    /// The section documents it pins, by the paths its root holds them at.
    sections: BTreeMap<String, HeldSection>,
    pins: Vec<PinnedItem>,
}

impl StoredTest {
    /// Version `version` of `test`, or `None` when the tenant has no such
    /// version.
    async fn read(
        transaction: &mut Transaction,
        (test, version): (TestId, i32),
    ) -> Result<Option<Self>, ApiError> {
        let Some(stored) = versions::load_located(transaction, test.uuid(), version).await? else {
            return Ok(None);
        };
        let document = documents::read_stored_one(&stored.location, &stored.document).await?;
        let sections = section_documents(transaction, (test, version)).await?;
        let pins = pins::list(transaction, &[(test, version)]).await?;
        Ok(Some(Self {
            location: stored.location,
            document,
            sections,
            pins: pins.into_iter().map(|(_, pinned)| pinned).collect(),
        }))
    }

    /// How the scoring of `corrected`, a later version of the test, differs,
    /// and what else does.
    fn compare_scoring(&self, corrected: &Self) -> ScoringComparison {
        self.resolved(|delivered| {
            corrected.resolved(|corrected| delivered.compare_scoring(corrected))
        })
    }

    /// What `read` reads of the test with what its references name.
    fn resolved<T>(&self, read: impl FnOnce(&ResolvedTest<'_, ItemId>) -> T) -> T {
        let items = self
            .pins
            .iter()
            .map(|pinned| (pinned.reference.clone(), pinned.item))
            .collect();
        read(&ResolvedTest {
            test: &self.document,
            sections: &self.included_sections(),
            items: &items,
        })
    }

    /// The section document each of its section references names, by the
    /// identifier of the reference.
    fn included_sections(&self) -> BTreeMap<Identifier, AssessmentSection> {
        let included = included_sections(&self.location.path, &self.document, &self.sections);
        let documents = included.into_iter();
        documents
            .map(|(reference, held)| (reference.clone(), held.section.clone()))
            .collect()
    }

    /// The path of each of [`Self::included_sections`].
    fn section_paths(&self) -> BTreeMap<Identifier, String> {
        let included = included_sections(&self.location.path, &self.document, &self.sections);
        let documents = included.into_iter();
        documents
            .map(|(reference, held)| (reference.clone(), held.path.clone()))
            .collect()
    }
}

/// The test version `tested` whose content carries, for each item reference
/// of an item of `reevaluated`, what the content of `carried`, the same test
/// version, has there.
fn carrying(
    tested: &CachedTest,
    carried: &CachedTest,
    reevaluated: &[(ItemId, ItemReplacement)],
) -> Result<CachedTest, ApiError> {
    let mut content = tested.content.clone();
    for pinned in carried.pins.values() {
        if !reevaluated.iter().any(|(item, _)| *item == pinned.item) {
            continue;
        }
        let version = carried.item_at(&pinned.reference)?;
        content = content
            .with_item_version(&pinned.reference, Arc::clone(version))
            .map_err(|error| ApiError::unusable_stored("content", &log::chain(&error)))?;
    }
    let mut items = tested.items.clone();
    items.extend(
        carried
            .items
            .iter()
            .map(|(version, item)| (*version, Arc::clone(item))),
    );
    Ok(CachedTest {
        content,
        pins: tested.pins.clone(),
        location: tested.location.clone(),
        sections: tested.sections.clone(),
        section_paths: tested.section_paths.clone(),
        items,
        stimuli: tested.stimuli.clone(),
        weight: tested.weight.saturating_add(carried.weight),
    })
}

/// The test version with the item versions `replacements` pins and the scoring
/// it names, read off the asynchronous workers, but for the items that `cache`
/// finds in another test version of `tenant` it keeps. Item references that pin
/// one item version share its document, which is read once. A version is not
/// delivered (`content_not_deliverable`) when its test, a section document it
/// pins, or an item it pins uses `qti-custom-interaction` or
/// `qti-custom-operator`, each use listed, when it holds a pattern beyond the
/// bounds the runtime compiles, or when it presents no item. Storing the
/// versions refused what else the runtime does not run.
async fn load(
    source: Source<'_>,
    (cache, tenant): (&ContentCache, TenantId),
    (test, test_version): (TestId, i32),
    replacements: &Replacements,
) -> Result<CachedTest, ApiError> {
    let missing = || ApiError::unusable_stored("content", "a delivered version is not stored");
    let presenting = replacements.presenting.last().copied();
    let versions = [Some(test_version), replacements.scoring, presenting];
    let versions: Vec<i32> = versions.into_iter().flatten().collect();
    let items = replacements.item_versions();
    let mut apart;
    let (transaction, _room) = match source {
        Source::Within(transaction) => {
            let room = room_to_read(transaction, cache, (test, &versions), items).await?;
            (transaction, room)
        }
        Source::Apart(database) => {
            let mut weighing = tenant_transaction(database, tenant).await?;
            let memory = pins::load_memory(&mut weighing, (test, &versions), items).await?;
            // The connection returns to the pool before the wait for room.
            drop(weighing);
            let room = cache.room_to_read(memory).await?;
            apart = tenant_transaction(database, tenant).await?;
            (&mut apart, room)
        }
    };
    let mut delivered = StoredTest::read(transaction, (test, test_version))
        .await?
        .ok_or_else(missing)?;
    let mut annulled = BTreeMap::new();
    for pinned in &mut delivered.pins {
        let replacement = replacements.of(pinned.item);
        pinned.version = replacement.version.unwrap_or(pinned.version);
        annulled.extend(replacement.annulled.map(|version| (pinned.item, version)));
    }
    let mut replacing = async |version: Option<i32>| {
        let Some(version) = version else {
            return Ok(None);
        };
        let stored = StoredTest::read(transaction, (test, version)).await?;
        Ok::<_, ApiError>(Some(Arc::new(stored.ok_or_else(missing)?)))
    };
    let scoring = replacing(replacements.scoring).await?;
    let presenting = if presenting == replacements.scoring {
        scoring.clone()
    } else {
        replacing(presenting).await?
    };
    let mut shared = BTreeMap::new();
    let mut unread = BTreeSet::new();
    let scored = delivered.pins.iter().map(|it| (it.item, it.version));
    let points = annulled.iter().map(|(item, version)| (*item, *version));
    for version in scored.chain(points) {
        match cache.shared_item(tenant, version.0, version.1) {
            Some(item) => {
                shared.insert(version, item);
            }
            None => {
                unread.insert(version);
            }
        }
    }
    let read = read_items(transaction, &unread).await?;
    if read.len() != unread.len() {
        return Err(ApiError::unusable_stored(
            "content",
            "a pinned item version is not stored",
        ));
    }
    let read = ReadTest {
        test: (test, replacements.scoring.unwrap_or(test_version)),
        delivered,
        annulled,
        scoring,
        presenting,
        shared,
        read,
    };
    let mut loaded = blocking::run(move || read.build()).await?;
    for version in &unread {
        if let Some(item) = loaded.items.get(version) {
            cache.share_item(tenant, version.0, version.1, item);
        }
    }
    let items = loaded.items.values().map(|item| &**item);
    let presented = (test_version, &*replacements.presenting);
    loaded.stimuli = presented_stimuli(transaction, test, presented, items).await?;
    Ok(loaded)
}

/// A test version read from its stored documents, and the item versions it
/// pins, those another test version kept holds and those read for it.
struct ReadTest {
    /// The version a refusal names: the one the scoring is of, since the
    /// rest was delivered before.
    test: (TestId, i32),
    delivered: StoredTest,
    /// The version whose points every answer to an item annulled has.
    annulled: BTreeMap<ItemId, i32>,
    /// The version that scores in the place of the delivered one, from which it
    /// differs in its scoring and its files alone.
    scoring: Option<Arc<StoredTest>>,
    /// The version whose files stand in the place of those of the delivered
    /// one, from which it differs as `scoring` does.
    presenting: Option<Arc<StoredTest>>,
    shared: BTreeMap<(ItemId, i32), Arc<CachedItem>>,
    read: Vec<ReadItem>,
}

impl ReadTest {
    /// The test version as the instance keeps it, its stimuli left out.
    ///
    /// # Errors
    ///
    /// Refuses a version the kernel does not deliver, as [`load`] states.
    fn build(self) -> Result<CachedTest, ApiError> {
        let Self {
            test,
            delivered,
            annulled,
            scoring,
            presenting,
            shared: mut items,
            read,
        } = self;
        let scored = scoring.as_deref().unwrap_or(&delivered);
        let (document, by_reference) = (scored.document.clone(), scored.included_sections());
        let presented = presenting.as_deref().unwrap_or(&delivered);
        let section_paths = presented.section_paths();
        let (location, sections) = (presented.location.clone(), presented.sections.clone());
        let pins = delivered.pins;
        let uses = vendor_extension_uses(&location.path, &document, &sections, &read);
        if !uses.is_empty() {
            let reason = "it uses elements whose behaviour a vendor defines, which errors lists";
            return Err(not_delivered(test, reason).with_errors(uses));
        }
        let references: BTreeMap<ItemId, &Identifier> = pins
            .iter()
            .map(|pinned| (pinned.item, &pinned.reference))
            .collect();
        for item in read {
            let version = item.version;
            let reference = references
                .get(&version.0)
                .copied()
                .cloned()
                .ok_or_else(|| ApiError::internal("an item read is not pinned", []))?;
            let built = item.build().map_err(|error| {
                let failure = TestSupportError::Item { reference, error };
                not_run(test, &failure)
            })?;
            items.insert(version, Arc::new(built));
        }
        let weight = sections
            .values()
            .map(|held| held_by(&held.section.to_xml()))
            .chain([held_by(&document.to_xml())])
            .chain(items.values().map(|item| item.weight))
            .sum();
        let mut delivered = BTreeMap::new();
        for pinned in &pins {
            let version = |version| Some(&items.get(&(pinned.item, version))?.content);
            let Some(item) = version(pinned.version) else {
                continue;
            };
            let points = annulled.get(&pinned.item).copied().and_then(version);
            let content =
                match points {
                    Some(points) => Arc::new(item.annulled(points).map_err(|error| {
                        ApiError::unusable_stored("content", &log::chain(&error))
                    })?),
                    None => Arc::clone(item),
                };
            delivered.insert(pinned.reference.clone(), content);
        }
        let content =
            TestContent::with_items(document, &by_reference, delivered).map_err(|error| {
                match &error {
                    TestContentError::Unsupported(unsupported) => not_run(test, unsupported),
                    TestContentError::NoItems => not_delivered(test, &error.to_string()),
                    TestContentError::MissingSection(_)
                    | TestContentError::NestedInItself(_)
                    | TestContentError::MissingItem(_)
                    | TestContentError::TemplateDefault { .. } => {
                        ApiError::unusable_stored("content", &log::chain(&error))
                    }
                }
            })?;
        Ok(CachedTest {
            content,
            pins: pins
                .into_iter()
                .map(|pinned| (pinned.reference.clone(), pinned))
                .collect(),
            location,
            sections,
            section_paths,
            items,
            stimuli: BTreeMap::new(),
            weight,
        })
    }
}

/// The refusal of a delivery of the test version `test`, for `reason`.
fn not_delivered((test, version): (TestId, i32), reason: &str) -> ApiError {
    ApiError::new(
        Code::ContentNotDeliverable,
        format!("version {version} of the test {test} is not delivered: {reason}"),
    )
}

/// The problem of the test version `test`, which the runtime does not run
/// for `unsupported`: a refusal for a pattern beyond the bounds it
/// compiles, and otherwise a failure, since storing the version refused
/// what else it does not run.
fn not_run(test: (TestId, i32), unsupported: &TestSupportError) -> ApiError {
    if beyond_bounds(unsupported) {
        not_delivered(test, &log::chain(unsupported))
    } else {
        ApiError::unusable_stored("content", &log::chain(unsupported))
    }
}

/// The stimulus versions presented with `items`, by where the items find them:
/// those that the version `delivered` of `test` pins, each in the version that
/// the last of `later` that pins the stimulus has of it, and those that these
/// bring.
async fn presented_stimuli(
    transaction: &mut Transaction,
    test: TestId,
    (delivered, later): (i32, &[i32]),
    items: impl Iterator<Item = &CachedItem>,
) -> Result<BTreeMap<(RootId, String), (StimulusId, i32)>, ApiError> {
    let wanted: BTreeSet<(RootId, String)> = items
        .flat_map(|item| {
            item.stimulus_paths()
                .flatten()
                .map(|path| (item.location.root, path))
        })
        .collect();
    if wanted.is_empty() {
        return Ok(BTreeMap::new());
    }
    let locations: Vec<(RootId, &str)> = wanted
        .iter()
        .map(|(root, path)| (*root, path.as_str()))
        .collect();
    let versions = [&[delivered], later].concat();
    Ok(
        pins::list_stimuli_at(transaction, test, &versions, &locations)
            .await?
            .into_iter()
            .map(|(root, path, stimulus, version)| ((root, path), (stimulus, version)))
            .collect(),
    )
}

/// The problem of `item`, the document at `path`, when a delivery would not
/// run it for an image file that `images`, the files the runtime reads for
/// it, gives or lacks: an area in percentages of an image whose size the
/// item does not declare and no file gives (interpretation INT-091), or a
/// drawing whose canvas no element states a format for and whose file is no
/// image a browser shows (interpretation INT-035). An item a delivery does
/// not run for another reason, such as a vendor's interaction, has none.
pub(super) fn image_problem(
    path: &str,
    item: &AssessmentItem,
    images: &ItemImages,
) -> Option<Invalid> {
    let detail = match ItemContent::image_error(item, images)? {
        ItemSupportError::Coordinates(coords) => format!(
            "the area {coords} is in percentages of an image whose width and height the item \
             does not declare and whose file gives none, as an AVIF image, an icon, an SVG \
             image without a size in pixels, or no file of the root does (interpretation \
             INT-091)"
        ),
        ItemSupportError::CanvasFormat(response) => format!(
            "the drawing interaction bound to {response} has a canvas whose format no type \
             states and whose file is no image a browser shows, or no file of the root \
             (interpretation INT-035)"
        ),
        _ => return None,
    };
    Some(Invalid::file(path, None, detail))
}

/// The problem of each recording interaction of `item`, the document at
/// `path`, that nobody could answer: the player records for the seconds of its
/// `data-response-seconds`, and so not at all without a number above 0.
pub(super) fn recording_problems(path: &str, item: &AssessmentItem) -> Vec<Invalid> {
    let has_length = |interaction: &PortableCustomInteraction| {
        interaction
            .properties()
            .get("responseSeconds")
            .and_then(|seconds| seconds.trim().parse().ok())
            .is_some_and(|seconds: f64| seconds.is_finite() && seconds > 0.0)
    };
    item.portable_custom_interactions()
        .into_iter()
        .filter(|interaction| {
            interaction.custom_interaction_type_identifier == RECORDING_INTERACTION
                && !has_length(interaction)
        })
        .map(|interaction| {
            Invalid::file(
                path,
                interaction.location.position(),
                format!(
                    "the recording interaction bound to {} records nothing, as its \
                     data-response-seconds is no number above 0",
                    interaction.response_identifier
                ),
            )
        })
        .collect()
}

/// Whether `unsupported` is a pattern of the test or one of its items
/// beyond the bounds the runtime compiles, which a valid document may hold.
fn beyond_bounds(unsupported: &TestSupportError) -> bool {
    let item = match unsupported {
        TestSupportError::Item { error, .. }
        | TestSupportError::TestExpression { error, .. }
        | TestSupportError::OutcomeProcessing(error) => error,
        TestSupportError::Construct { .. } => return false,
    };
    matches!(item, ItemSupportError::Pattern { .. })
}

/// The image files the runtime reads for each of `items`, an item with the
/// location of its document, in order: each URL of
/// [`image_files`] that resolves to an asset of the item's root holding an
/// image, with the image as it was identified when the asset was stored.
pub(super) async fn images<'i>(
    transaction: &mut Transaction,
    items: impl IntoIterator<Item = (&'i Location, &'i AssessmentItem)>,
) -> Result<Vec<ItemImages>, ApiError> {
    let wanted: Vec<Vec<(String, Uuid, String)>> = items
        .into_iter()
        .map(|(location, item)| {
            image_files(item)
                .into_iter()
                .filter_map(|href| {
                    let path = resolve_href(&location.path, href)?;
                    Some((
                        href.to_owned(),
                        location.root.uuid(),
                        path.as_str().to_owned(),
                    ))
                })
                .collect()
        })
        .collect();
    let (roots, paths): (Vec<Uuid>, Vec<String>) = wanted
        .iter()
        .flatten()
        .map(|(_, root, path)| (*root, path.clone()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .unzip();
    let stored: BTreeMap<(Uuid, String), ImageFile> =
        sqlx::query_as::<_, (Uuid, String, String, Option<i64>, Option<i64>)>(
            "SELECT a.root_id, a.path, a.image_type, a.image_width, a.image_height FROM assets a
             JOIN unnest($1::uuid[], $2::text[]) AS wanted (root_id, path) USING (root_id, path)
             WHERE a.image_type IS NOT NULL",
        )
        .bind(&roots)
        .bind(&paths)
        .fetch_all(&mut **transaction)
        .await?
        .into_iter()
        .filter_map(|(root, path, media_type, width, height)| {
            let size = match (width, height) {
                (Some(width), Some(height)) => Some(ImageSize {
                    width: u32::try_from(width).ok()?,
                    height: u32::try_from(height).ok()?,
                }),
                _ => None,
            };
            Some(((root, path), ImageFile::of_type(&media_type, size)?))
        })
        .collect();
    Ok(wanted
        .into_iter()
        .map(|files| {
            files
                .into_iter()
                .filter_map(|(href, root, path)| Some((href, stored.get(&(root, path))?.clone())))
                .collect()
        })
        .collect())
}

/// An item version read from its stored document.
struct ReadItem {
    version: (ItemId, i32),
    location: Location,
    document: AssessmentItem,
    /// The image files the runtime reads for it.
    images: ItemImages,
    modules: BTreeMap<Identifier, StoredLocations>,
}

impl ReadItem {
    /// [`Self::build`], or the refusal of a version the kernel does not
    /// deliver, as [`item_versions`] states.
    fn deliverable(self) -> Deliverable {
        let (item, version) = self.version;
        let not_delivered = |reason: &str| {
            ApiError::new(
                Code::ContentNotDeliverable,
                format!("version {version} of the item {item} is not delivered: {reason}"),
            )
        };
        let holder = format!("the item {}", self.document.identifier);
        let extensions = self.document.vendor_extensions();
        let uses: Vec<Invalid> = extension_uses(&self.location.path, &holder, extensions).collect();
        if !uses.is_empty() {
            return Err(not_delivered(
                "it uses elements whose behaviour a vendor defines, which errors lists",
            )
            .with_errors(uses));
        }
        self.build().map_err(|unsupported| match unsupported {
            ItemSupportError::Pattern { .. } => not_delivered(&log::chain(&unsupported)),
            _ => ApiError::unusable_stored("content", &log::chain(&unsupported)),
        })
    }

    /// The item as the runtime runs it, with the memory it takes.
    fn build(self) -> Result<CachedItem, ItemSupportError> {
        let weight = held_by(&self.document.to_xml());
        Ok(CachedItem {
            content: Arc::new(ItemContent::with_images(self.document, &self.images)?),
            location: self.location,
            modules: self.modules,
            weight,
        })
    }
}

/// Those of `versions`, item versions, that the tenant has, each read with its
/// images and its modules.
async fn read_items(
    transaction: &mut Transaction,
    versions: &BTreeSet<(ItemId, i32)>,
) -> Result<Vec<ReadItem>, ApiError> {
    if versions.is_empty() {
        return Ok(Vec::new());
    }
    let (ids, numbers): (Vec<Uuid>, Vec<i32>) = versions
        .iter()
        .map(|(item, version)| (item.uuid(), *version))
        .unzip();
    let rows: Vec<PinnedRow> = sqlx::query_as(
        "SELECT v.content_id, v.version, v.root_id, v.path, v.document FROM content_versions v
         JOIN unnest($1::uuid[], $2::integer[]) AS planned (content_id, version) USING (content_id, version)",
    )
    .bind(&ids)
    .bind(&numbers)
    .fetch_all(&mut **transaction)
    .await?;
    let mut modules = modules::list(transaction, &ids, &numbers).await?;
    let located: Vec<((ItemId, i32), Location)> = rows
        .iter()
        .map(|row| ((row.item, row.version), row.location.clone()))
        .collect();
    let documents = rows
        .into_iter()
        .map(|row| (row.location, row.document))
        .collect();
    let items: Vec<AssessmentItem> = documents::read_stored(documents, |item| item).await?;
    let images = images(
        transaction,
        located.iter().map(|(_, location)| location).zip(&items),
    )
    .await?;
    Ok(located
        .into_iter()
        .zip(items)
        .zip(images)
        .map(|(((version, location), document), images)| ReadItem {
            modules: modules.remove(&version).unwrap_or_default(),
            version,
            location,
            document,
            images,
        })
        .collect())
}

/// An item version a test version pins, as [`read_items`] reads it.
#[derive(sqlx::FromRow)]
struct PinnedRow {
    #[sqlx(rename = "content_id", try_from = "Uuid")]
    item: ItemId,
    version: i32,
    #[sqlx(flatten)]
    location: Location,
    document: String,
}

/// The section document each section reference of `test`, the document at
/// `test_path`, and of the section documents it includes names, by the
/// identifier of the reference: of `sections`, by their paths, the one
/// at the path the reference's `href` resolves to from the document that
/// holds it. A reference that resolves to none of them is left out.
fn included_sections<'s>(
    test_path: &str,
    test: &'s AssessmentTest,
    sections: &'s BTreeMap<String, HeldSection>,
) -> BTreeMap<&'s Identifier, &'s HeldSection> {
    let mut included = BTreeMap::new();
    let mut pending: Vec<(&str, &AssessmentSectionRef)> = test
        .section_refs()
        .into_iter()
        .map(|section_ref| (test_path, section_ref))
        .collect();
    while let Some((referrer, section_ref)) = pending.pop() {
        let Some((path, held)) = resolve_href(referrer, &section_ref.href)
            .and_then(|resolved| sections.get_key_value(resolved.as_str()))
        else {
            continue;
        };
        if included.insert(&section_ref.identifier, held).is_none() {
            let inner = held.section.section_refs().into_iter();
            pending.extend(inner.map(|inner| (path.as_str(), inner)));
        }
    }
    included
}

/// Each vendor-defined extension of `test`, the document at `test_path`, of
/// `sections`, by their paths, and of `items`, as a problem lists it: by the
/// path of its document within the root, its place there when the document was
/// read from text, and the QTI identifier of the test, section, or item that
/// holds it. The test's come first, then those of the section documents and of
/// the items in the order of their paths, each document's in document order.
fn vendor_extension_uses(
    test_path: &str,
    test: &AssessmentTest,
    sections: &BTreeMap<String, HeldSection>,
    items: &[ReadItem],
) -> Vec<Invalid> {
    let mut documents: Vec<(&str, String, Vec<VendorExtension>)> = sections
        .iter()
        .map(|(path, HeldSection { section, .. })| {
            (
                path.as_str(),
                format!("the section {}", section.identifier),
                section.vendor_extensions(),
            )
        })
        .chain(items.iter().map(|item| {
            (
                item.location.path.as_str(),
                format!("the item {}", item.document.identifier),
                item.document.vendor_extensions(),
            )
        }))
        .collect();
    documents.sort_by_key(|(path, _, _)| *path);
    std::iter::once((
        test_path,
        format!("the test {}", test.identifier),
        test.vendor_extensions(),
    ))
    .chain(documents)
    .flat_map(|(path, holder, extensions)| {
        extension_uses(path, &holder, extensions).collect::<Vec<_>>()
    })
    .collect()
}

/// Each of `extensions`, used by `holder`, as a problem lists it: by `path`,
/// the path of its document within the root, its place there when the
/// document was read from text, and what holds it.
fn extension_uses(
    path: &str,
    holder: &str,
    extensions: Vec<VendorExtension>,
) -> impl Iterator<Item = Invalid> {
    extensions.into_iter().map(move |extension| {
        Invalid::file(
            path,
            extension.location.position(),
            format!(
                "{holder} uses a {} whose behaviour a vendor defines",
                extension.kind.token()
            ),
        )
    })
}
