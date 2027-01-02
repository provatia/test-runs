//! What a document presents beside its own text: the files that it names,
//! those that they load, and the stimuli that it refers to. Each version keeps
//! it, since a package may hold the same document again and another picture at
//! the same path.

use std::collections::{BTreeMap, BTreeSet};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use provatia_api::fingerprint;
use provatia_qti::{AssessmentItem, AssetHref, AssetKind, ItemChange};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::assets;

/// Whether the content version `$later` corrects `$earlier`, an earlier version
/// of its content object, or the other way round, as a condition of a query:
/// its document is another, or presents another file or stimulus. A path of a
/// root holds one file for good.
macro_rules! corrects {
    ($later:literal, $earlier:literal) => {
        concat!(
            "(",
            $later,
            ".document <> ",
            $earlier,
            ".document OR (",
            $later,
            ".root_id, ",
            $later,
            ".path) <> (",
            $earlier,
            ".root_id, ",
            $earlier,
            ".path) AND ",
            $later,
            ".presented <> ",
            $earlier,
            ".presented)"
        )
    };
}
pub(crate) use corrects;

/// What the content version `$version` presents, whatever the names of the
/// files, as an expression of a query that compares two documents.
macro_rules! presented_by_any_name {
    ($version:literal) => {
        concat!(
            "(",
            $version,
            ".presented - 'assets', ARRAY(SELECT value FROM jsonb_each_text(",
            $version,
            ".presented -> 'assets') ORDER BY value))"
        )
    };
}
pub(super) use presented_by_any_name;

/// A file of a root that a document names.
pub(super) struct NamedFile<'f> {
    /// The SHA-256 digest of its bytes.
    pub(super) digest: &'f [u8],
    /// Its media type.
    pub(super) media_type: &'f str,
    /// The paths of the files that it names, where it is a stylesheet.
    pub(super) loads: Option<Vec<&'f str>>,
}

/// What a path of a root leads to.
struct Reached {
    /// The digest of it.
    digest: String,
    /// Whether it is a module or a web page, which may load any file of the
    /// root that is not withheld.
    loads_any: bool,
}

/// The files of a root, each read once however many documents name it: the
/// questions of a package may share a stylesheet that loads hundreds.
pub(super) struct Files<'f, F> {
    /// The file at a path of the root.
    at: F,
    /// What each path named so far leads to.
    read: BTreeMap<&'f str, Reached>,
}

impl<'f, F: Fn(&str) -> Option<NamedFile<'f>>> Files<'f, F> {
    /// The files that `at` finds by their paths.
    pub(super) const fn new(at: F) -> Self {
        Self {
            at,
            read: BTreeMap::new(),
        }
    }

    /// What `path` leads to: the file there, and those that it loads, at any
    /// depth, where it is a stylesheet. A path that holds none leads to nothing.
    fn reached(&mut self, path: &'f str) -> &Reached {
        self.read.entry(path).or_insert_with(|| {
            let mut parts: Vec<&[u8]> = Vec::new();
            let mut loads_any = false;
            let mut reached = BTreeSet::new();
            let mut pending = vec![path];
            while let Some(path) = pending.pop() {
                if !reached.insert(path) {
                    continue;
                }
                let Some(file) = (self.at)(path) else {
                    continue;
                };
                parts.extend([file.digest, file.media_type.as_bytes()]);
                loads_any |= file.loads.is_none() && assets::loads_others(path);
                pending.extend(file.loads.into_iter().flatten());
            }
            Reached {
                digest: BASE64.encode(fingerprint("file", &parts)),
                loads_any,
            }
        })
    }
}

/// What a document names.
#[derive(Default)]
pub(super) struct Named<'n> {
    /// The path of each asset, by the reference to it.
    pub(super) assets: BTreeMap<&'n str, &'n str>,
    /// The paths of the files that the modules of an item are loaded from.
    pub(super) modules: Vec<&'n str>,
    /// The stimulus of each stimulus reference of an item, by its identifier.
    pub(super) stimuli: BTreeMap<&'n str, Uuid>,
}

/// What a document presents, as its version keeps it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Presented {
    /// The digest of each file that it names, with those that the file loads,
    /// by the reference to it.
    assets: BTreeMap<String, String>,
    /// The digests of the files that its modules are loaded from.
    modules: Vec<String>,
    /// The digest of all that a module or a web page of it may load, if it has
    /// one: any file of the root that is not withheld.
    pub(super) others: Option<String>,
    /// The stimulus of each of its stimulus references, by identifier.
    stimuli: BTreeMap<String, Uuid>,
}

impl Presented {
    /// What the version `later` of `item`, with what it presents, changes
    /// beside `item`, which presents this: nothing where only titles, labels,
    /// or names of files are others.
    pub(crate) fn changes(
        &self,
        item: &AssessmentItem,
        (later, presents): (&AssessmentItem, &Self),
    ) -> BTreeSet<ItemChange> {
        let mut changes = item.changes_to(later, |it| self.file(it), |it| presents.file(it));
        if self.stimuli != presents.stimuli {
            changes.insert(ItemChange::Text);
        }
        if (&self.modules, &self.others) != (&presents.modules, &presents.others) {
            changes.insert(ItemChange::Files);
        }
        changes
    }

    /// The digest of the file that `href` names, with the part of it that the
    /// fragment names; `href` where it leads out of the root. A module is told
    /// by [`Self::modules`] alone.
    fn file(&self, AssetHref { href, kind }: AssetHref<'_>) -> String {
        if matches!(kind, AssetKind::ModuleConfiguration | AssetKind::Module) {
            return String::new();
        }
        let Some(digest) = self.assets.get(href) else {
            return href.to_owned();
        };
        let fragment = href.find('#').and_then(|at| href.get(at..));
        digest.clone() + fragment.unwrap_or_default()
    }
}

impl<'n> Named<'n> {
    /// What the document presents of `files`, those of its root, where `others`
    /// stands for all that a module may load.
    pub(super) fn presented<F: Fn(&str) -> Option<NamedFile<'n>>>(
        &self,
        files: &mut Files<'n, F>,
        others: &[u8],
    ) -> Presented {
        let mut loads_any = !self.modules.is_empty();
        let mut digest = |path| {
            let file = files.reached(path);
            loads_any |= file.loads_any;
            file.digest.clone()
        };
        let modules = self.modules.iter().map(|path| digest(path)).collect();
        let assets = self.assets.iter();
        let assets = assets.map(|(href, path)| ((*href).to_owned(), digest(path)));
        let assets = assets.collect();
        let stimuli = self.stimuli.iter();
        let stimuli = stimuli.map(|(reference, id)| ((*reference).to_owned(), *id));
        Presented {
            assets,
            modules,
            others: loads_any.then(|| BASE64.encode(others)),
            stimuli: stimuli.collect(),
        }
    }
}
