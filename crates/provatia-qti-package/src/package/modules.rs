//! The modules of the portable custom interactions of an item: the file of
//! the package each module it names is loaded from, by its own declarations
//! and the module resolution files of the package, read as interpretation
//! INT-026 of the conformance suite states; a location written as an
//! absolute URL names no file of the package ("Module locations are files of
//! the package", `qti/content-packages`). The modules of an item stored
//! outside a package, among the files beside it, resolve alike
//! ([`ModuleResolution`]).

use std::collections::{BTreeMap, BTreeSet};

use bytes::Bytes;
use provatia_qti::content::PortableCustomInteraction;
use provatia_qti::{AssessmentItem, Identifier, excerpt, is_scripting_url};
use serde::Deserialize;

use super::memory::{Memory, held_by_resolution_file};
use crate::archive::{Limits, PackagedFile};
use crate::manifest::MANIFEST;
use crate::path::{self, PackagePath};
use crate::rejection::{PackageError, PackageFailure, Rejections};

/// The primary module resolution file of an item that names none, from the
/// default of `primary-configuration` in the QTI 3.0.1 XSD.
const PRIMARY_CONFIGURATION: &str = "modules/module_resolution.js";

/// The fallback module resolution file of an item that names none, from the
/// default of `secondary-configuration` in the QTI 3.0.1 XSD.
const SECONDARY_CONFIGURATION: &str = "modules/fallback_module_resolution.js";

/// The extension a module location names its file without (QTI 3 Best
/// Practices and Implementation Guide, Appendix D).
const MODULE_EXTENSION: &str = ".js";

/// The seconds a location is waited for where no module resolution file
/// states its `waitSeconds`: "If "waitSeconds" is not specified then a
/// default of 7 seconds should be assumed" (QTI 3 Best Practices and
/// Implementation Guide, section 3.7.12.2).
const DEFAULT_WAIT_SECONDS: u32 = 7;

/// A file of the package a module is loaded from, and how long a delivery
/// engine waits for it before giving it up, as interpretation INT-073 of
/// the conformance suite reads the wait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleLocation {
    /// The file.
    pub file: PackagePath,
    /// The seconds to wait for the file, 0 for no limit: the `waitSeconds`
    /// of the module resolution file that gives the location, or 7 where
    /// that file states none or the item declares the location itself.
    pub wait_seconds: u32,
}

/// The files of the package a module is loaded from first, and when that
/// fails; one of them at least is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleLocations {
    /// The file the module is loaded from first.
    pub primary: Option<ModuleLocation>,
    /// The file the module is loaded from when loading from `primary`
    /// fails.
    pub fallback: Option<ModuleLocation>,
}

/// The modules of an item kept outside a package, such as in a store that
/// holds the files of a package at their paths, resolved among the files
/// beside it as those of an item of a package are: the item names the
/// module resolution files to read, which with its own declarations give
/// the files to look for, among which each module resolves.
///
/// ```
/// use std::collections::BTreeMap;
///
/// use bytes::Bytes;
/// use provatia_qti::{AssessmentItem, Identifier};
/// use provatia_qti_package::{ModuleResolution, package_path};
///
/// let item = AssessmentItem::read(r#"
///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
///         identifier="graph" title="Graph" time-dependent="false">
///       <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
///       <qti-item-body>
///         <qti-portable-custom-interaction response-identifier="RESPONSE" custom-interaction-type-identifier="urn:fdc:example.org:pci:graph" module="graph">
///           <qti-interaction-markup><div class="graph"/></qti-interaction-markup>
///         </qti-portable-custom-interaction>
///       </qti-item-body>
///     </qti-assessment-item>"#)?;
/// let wanted = ModuleResolution::resolution_files(&item);
/// let primary = package_path("modules/module_resolution.js").expect("the path is canonical");
/// assert!(wanted.contains(&primary));
/// let file = Bytes::from_static(br#"{"paths": {"graph": "modules/graph"}}"#);
/// let read = BTreeMap::from([(primary, file.into())]);
/// let resolution = ModuleResolution::read(&item, &read);
/// let graph = package_path("modules/graph.js").expect("the path is canonical");
/// assert_eq!(resolution.files(), [graph.clone()].into());
/// let item_path = package_path("items/graph.xml").expect("the path is canonical");
/// let modules = resolution.resolve(&item_path, |file| *file == graph)?;
/// let primary = modules[&Identifier::from_static("graph")].primary.as_ref();
/// assert_eq!(primary.map(|location| &location.file), Some(&graph));
/// assert_eq!(primary.map(|location| location.wait_seconds), Some(7));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug)]
pub struct ModuleResolution {
    written: WrittenModules,
    rejections: Rejections,
}

impl ModuleResolution {
    /// The module resolution files that the portable custom interactions
    /// of `item` name, or default to, as paths from the root of the
    /// package.
    #[must_use]
    pub fn resolution_files(item: &AssessmentItem) -> BTreeSet<PackagePath> {
        item.portable_custom_interactions()
            .into_iter()
            .flat_map(|interaction| {
                let (primary, fallback) = configurations(interaction);
                [primary, fallback]
            })
            .filter_map(|file| path::resolve_href(MANIFEST, file))
            .collect()
    }

    /// Reads the locations that the portable custom interactions of `item`
    /// give each module they name, from their own declarations and from
    /// `resolution_files`, the module resolution files beside the item by
    /// path, of which those [`Self::resolution_files`] names that exist.
    #[must_use]
    pub fn read(
        item: &AssessmentItem,
        resolution_files: &BTreeMap<PackagePath, PackagedFile>,
    ) -> Self {
        let mut memory = Memory::new(Limits::NONE.document_memory_bytes);
        let mut rejections = Rejections::new();
        let written =
            ResolutionFiles::new(resolution_files).written(item, &mut memory, &mut rejections);
        Self {
            written,
            rejections,
        }
    }

    /// The files the locations read name.
    #[must_use]
    pub fn files(&self) -> BTreeSet<PackagePath> {
        self.written.files().cloned().collect()
    }

    /// The locations of each module among the files that `holds` says
    /// exist, of the item at `path`.
    ///
    /// # Errors
    ///
    /// Rejects a module resolution file that is none, and a location it
    /// gives with a scripting scheme, naming the file; and rejects the item
    /// for each module that has no location, naming the module and its
    /// locations written as absolute URLs.
    pub fn resolve(
        mut self,
        path: &PackagePath,
        holds: impl Fn(&PackagePath) -> bool,
    ) -> Result<BTreeMap<Identifier, ModuleLocations>, PackageError> {
        let modules = self.written.resolve(path, holds, &mut self.rejections);
        if self.rejections.is_empty() {
            Ok(modules.modules)
        } else {
            Err(self.rejections.into())
        }
    }
}

/// The modules of an item's portable custom interactions, resolved.
pub(super) struct ItemModules {
    /// The locations of each module they name.
    pub(super) modules: BTreeMap<Identifier, ModuleLocations>,
    /// The module resolution files of the package the modules were
    /// resolved through.
    pub(super) resolution_files: BTreeSet<PackagePath>,
}

/// The module resolution files of a package, each read once.
pub(super) struct ResolutionFiles<'p> {
    files: &'p BTreeMap<PackagePath, PackagedFile>,
    /// Each file read so far, or `None` for one that is no module
    /// resolution file, rejected when it was read.
    read: BTreeMap<PackagePath, Option<ResolutionFile>>,
}

impl<'p> ResolutionFiles<'p> {
    pub(super) fn new(files: &'p BTreeMap<PackagePath, PackagedFile>) -> Self {
        Self {
            files,
            read: BTreeMap::new(),
        }
    }

    /// The locations of each module the portable custom interactions of
    /// `item`, at `path`, name, and the resolution files they were resolved
    /// through, rejecting the item for each module that has none, with the
    /// module's locations written as absolute URLs.
    pub(super) fn modules(
        &mut self,
        path: &PackagePath,
        item: &AssessmentItem,
        memory: &mut Memory,
        rejections: &mut Rejections,
    ) -> ItemModules {
        let files = self.files;
        self.written(item, memory, rejections).resolve(
            path,
            |file| files.contains_key(file),
            rejections,
        )
    }

    /// What the portable custom interactions of `item` write for each
    /// module they name, each interaction that names a module in turn: the
    /// locations its own declaration of the module gives, and else those its
    /// module resolution files give.
    fn written(
        &mut self,
        item: &AssessmentItem,
        memory: &mut Memory,
        rejections: &mut Rejections,
    ) -> WrittenModules {
        let mut written = WrittenModules {
            modules: BTreeMap::new(),
            resolution_files: BTreeSet::new(),
        };
        for interaction in item.portable_custom_interactions() {
            // Each module it names, with the locations it declares for it.
            let mut named: BTreeMap<&Identifier, (Option<&str>, Option<&str>)> = BTreeMap::new();
            let declarations = interaction.interaction_modules.iter();
            for declared in declarations.flat_map(|declarations| &declarations.modules) {
                named.entry(&declared.id).or_insert((
                    declared.primary_path.as_deref(),
                    declared.fallback_path.as_deref(),
                ));
            }
            if let Some(module) = &interaction.module {
                named.entry(module).or_default();
            }
            let (primary_file, fallback_file) = configurations(interaction);
            for (module, (primary, fallback)) in named {
                let mut locate = |declared: Option<&str>, file| match declared {
                    Some(location) => Written::at(location, DEFAULT_WAIT_SECONDS),
                    None => self.resolved(
                        file,
                        module,
                        &mut written.resolution_files,
                        memory,
                        rejections,
                    ),
                };
                let locations = WrittenLocations {
                    primary: locate(primary, primary_file),
                    fallback: locate(fallback, fallback_file),
                };
                let candidates = written.modules.entry(module.clone()).or_default();
                candidates.push(locations);
            }
        }
        written
    }

    /// The location that the module resolution file at `file`, a path from
    /// the root of the package, gives `module`, with the file's wait, if the
    /// package holds the file and it names the module. The resolution file,
    /// when the package holds it, is added to `consulted`.
    fn resolved(
        &mut self,
        file: &str,
        module: &Identifier,
        consulted: &mut BTreeSet<PackagePath>,
        memory: &mut Memory,
        rejections: &mut Rejections,
    ) -> Option<Written> {
        let file = path::resolve_href(MANIFEST, file)?;
        let found = self.files.get(&file)?;
        consulted.insert(file.clone());
        let resolution = self
            .read
            .entry(file)
            .or_insert_with_key(|file| {
                ResolutionFile::read(file, &found.bytes(), memory, rejections)
            })
            .as_ref()?;
        Written::at(
            resolution.paths.get(module.as_str())?,
            resolution.wait_seconds.unwrap_or(DEFAULT_WAIT_SECONDS),
        )
    }
}

/// What the portable custom interactions of an item write for each module
/// they name, before the files the locations name are looked for.
#[derive(Debug)]
struct WrittenModules {
    /// The locations each interaction that names a module writes for it, in
    /// the order of the interactions.
    modules: BTreeMap<Identifier, Vec<WrittenLocations>>,
    /// The module resolution files the locations were read from.
    resolution_files: BTreeSet<PackagePath>,
}

impl WrittenModules {
    /// The files the locations name.
    fn files(&self) -> impl Iterator<Item = &PackagePath> {
        self.modules
            .values()
            .flatten()
            .flat_map(|locations| [&locations.primary, &locations.fallback])
            .filter_map(|written| match written {
                Some(Written::File(location)) => Some(&location.file),
                Some(Written::Url(_)) | None => None,
            })
    }

    /// The locations of each module among the files `holds` says exist,
    /// those of the first interaction naming it whose locations name a file
    /// that exists, rejecting the item at `path` for each module that has
    /// none, with its locations written as absolute URLs.
    fn resolve(
        self,
        path: &PackagePath,
        holds: impl Fn(&PackagePath) -> bool,
        rejections: &mut Rejections,
    ) -> ItemModules {
        let mut modules = BTreeMap::new();
        for (module, candidates) in self.modules {
            let mut urls = Vec::new();
            let mut locate = |written: Option<Written>| match written? {
                Written::File(location) => holds(&location.file).then_some(location),
                Written::Url(url) => {
                    urls.push(url);
                    None
                }
            };
            let resolved = candidates.into_iter().find_map(|written| {
                let locations = ModuleLocations {
                    primary: locate(written.primary),
                    fallback: locate(written.fallback),
                };
                (locations.primary.is_some() || locations.fallback.is_some()).then_some(locations)
            });
            if let Some(locations) = resolved {
                modules.insert(module, locations);
            } else {
                let failure = PackageFailure::UnresolvedModule { module, urls };
                rejections.push(Some(path.as_str()), failure);
            }
        }
        ItemModules {
            modules,
            resolution_files: self.resolution_files,
        }
    }
}

/// The locations an item writes for one module, first and on failure.
#[derive(Debug)]
struct WrittenLocations {
    primary: Option<Written>,
    fallback: Option<Written>,
}

/// A module location as written.
#[derive(Debug)]
enum Written {
    /// A path from the root of the package, `.js` appended unless it ends
    /// the location, with its wait.
    File(ModuleLocation),
    /// An absolute URL, which names no file of the package, as a rejection
    /// quotes it.
    Url(String),
}

impl Written {
    /// The location written as `location`, waited for `wait_seconds`;
    /// `None` for a path that leaves the root of the package.
    fn at(location: &str, wait_seconds: u32) -> Option<Self> {
        if path::is_absolute_url(location) {
            return Some(Written::Url(excerpt(location)));
        }
        let file = if location.ends_with(MODULE_EXTENSION) {
            location.to_owned()
        } else {
            format!("{location}{MODULE_EXTENSION}")
        };
        path::resolve_href(MANIFEST, &file)
            .map(|file| Written::File(ModuleLocation { file, wait_seconds }))
    }
}

/// A module resolution file: a JSON document whose `paths` maps each module
/// to its location, and whose `waitSeconds` gives how long each location is
/// waited for (QTI 3 Best Practices and Implementation Guide, section
/// 3.7.12.2), a whole number of seconds from 0, as interpretation INT-073
/// reads it.
#[derive(Deserialize)]
struct ResolutionFile {
    #[serde(default)]
    paths: BTreeMap<String, String>,
    #[serde(rename = "waitSeconds")]
    wait_seconds: Option<u32>,
}

impl ResolutionFile {
    /// The resolution file `bytes` hold, the file at `path`, without the
    /// locations whose scheme runs script; `None` when it is no resolution
    /// file. Rejects the file when it is none, and for each such location.
    fn read(
        path: &PackagePath,
        bytes: &Bytes,
        memory: &mut Memory,
        rejections: &mut Rejections,
    ) -> Option<Self> {
        if let Err(passed) = memory.count(held_by_resolution_file(bytes)) {
            if let Some(limit_bytes) = passed {
                let failure = PackageFailure::TooMuchMemory { limit_bytes };
                rejections.push(Some(path.as_str()), failure);
            }
            return None;
        }
        let mut resolution: Self = match serde_json::from_slice(bytes) {
            Ok(resolution) => resolution,
            Err(error) => {
                rejections.push(
                    Some(path.as_str()),
                    PackageFailure::InvalidModuleResolution {
                        cause: Box::new(error),
                    },
                );
                return None;
            }
        };
        resolution.paths.retain(|module, location| {
            let scripting = is_scripting_url(location);
            if scripting {
                rejections.push(
                    Some(path.as_str()),
                    PackageFailure::ScriptingModuleLocation {
                        module: excerpt(module),
                        location: excerpt(location),
                    },
                );
            }
            !scripting
        });
        Some(resolution)
    }
}

/// The primary and fallback module resolution files of `interaction`, as
/// written or by default.
fn configurations(interaction: &PortableCustomInteraction) -> (&str, &str) {
    let declarations = interaction.interaction_modules.as_ref();
    let primary = declarations
        .and_then(|declarations| declarations.primary_configuration.as_deref())
        .unwrap_or(PRIMARY_CONFIGURATION);
    let fallback = declarations
        .and_then(|declarations| declarations.secondary_configuration.as_deref())
        .unwrap_or(SECONDARY_CONFIGURATION);
    (primary, fallback)
}
