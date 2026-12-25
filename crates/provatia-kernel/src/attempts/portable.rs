//! The portable custom interactions of an item as the item view gives
//! them: what the player constructs each with, as the QTI 3 Best Practices
//! and Implementation Guide, section 3.7.12.7.1, lists it, and the asset
//! URLs it loads its modules from.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::binding::to_json;
use provatia_qti::{AssessmentItem, Identifier};
use provatia_qti_runtime::ItemSession;
use serde::Serialize;
use serde_json::Value;
use utoipa::ToSchema;

use crate::api::problem::ApiError;
use crate::asset_urls;
use crate::content::cached_test::CachedItem;
use crate::content::modules::{StoredLocation, StoredLocations};
use provatia_api::QtiValue;

/// The longest state a portable custom interaction reports, in bytes of
/// UTF-8: 64 KiB, which the 750 kbit/s upload of `specs/player/performance`
/// "Reference device" sends in 0.7 seconds with every save of the item.
pub(super) const MAX_STATE_BYTES: usize = 65_536;

/// A portable custom interaction of an item, with what its modules are
/// given.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct PortableInteraction {
    /// The identifier of the response it is bound to, which no other
    /// interaction of the item is bound to.
    #[schema(value_type = String)]
    response_identifier: Identifier,
    /// Its properties: each of its `data-` attributes, named as HTML names
    /// the members of `dataset`, such as `maxChoicesMessage` for
    /// `data-max-choices-message`, with its value as written.
    properties: BTreeMap<String, String>,
    /// The template variables it binds, by identifier, each with its value
    /// for the attempt in the JSON binding of QTI values.
    #[schema(value_type = BTreeMap<String, QtiValue>)]
    template_variables: BTreeMap<Identifier, Value>,
    /// The context variables it binds, by identifier, each with its value
    /// for the attempt in the JSON binding of QTI values.
    #[schema(value_type = BTreeMap<String, QtiValue>)]
    context_variables: BTreeMap<Identifier, Value>,
    /// The modules it names, by identifier, each with the asset URLs it is
    /// loaded from.
    #[schema(value_type = BTreeMap<String, ModuleUrls>)]
    modules: BTreeMap<Identifier, ModuleUrls>,
    /// The state it last reported, as reported, once it reports one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    state: Option<String>,
}

/// The locations a module is loaded from: at least one of the two.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ModuleUrls {
    /// The location it is loaded from first.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    primary: Option<ModuleUrl>,
    /// The location it is loaded from when loading from `primary` fails.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    fallback: Option<ModuleUrl>,
}

/// A location of a module.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ModuleUrl {
    /// The path-absolute asset URL of the file, which the player resolves
    /// against the kernel's origin.
    url: String,
    /// The seconds to wait for the file before giving it up, 0 for no
    /// limit: the `waitSeconds` of the module resolution file that gives
    /// the location, or 7 where that file states none or the item declares
    /// the location itself.
    wait_seconds: u32,
}

/// The portable custom interactions of `item`, in document order, with the
/// values `session` holds, the module URLs of the grant `signed_grant`, and
/// `states`, the state each last reported by the identifier of its
/// response.
///
/// # Errors
///
/// Answers 500 when a module an interaction names has no stored
/// locations, which storing the version resolved.
pub(super) fn presented(
    item: &CachedItem,
    session: &ItemSession,
    signed_grant: &str,
    states: Option<&BTreeMap<Identifier, String>>,
) -> Result<Vec<PortableInteraction>, ApiError> {
    let content = &item.content;
    let interactions = content.item().portable_custom_interactions();
    let assets = asset_urls::root_url(signed_grant, item.location.root);
    let url = |location: &Option<StoredLocation>| {
        location.as_ref().map(|location| ModuleUrl {
            url: format!("{assets}{}", location.path),
            wait_seconds: location.wait_seconds,
        })
    };
    let bound = |identifier: &Identifier| {
        let value = session.variable(identifier)?;
        let (cardinality, _) = session.variable_type(content, identifier)?;
        Some((identifier.clone(), to_json(&value, cardinality)))
    };
    interactions
        .into_iter()
        .map(|interaction| {
            let modules = interaction
                .module_names()
                .into_iter()
                .map(|module| {
                    let StoredLocations { primary, fallback } =
                        item.modules.get(module).ok_or_else(|| {
                            ApiError::unusable_stored(
                                "content",
                                "a module an item version names has no stored locations",
                            )
                        })?;
                    let urls = ModuleUrls {
                        primary: url(primary),
                        fallback: url(fallback),
                    };
                    Ok((module.clone(), urls))
                })
                .collect::<Result<_, ApiError>>()?;
            let response_identifier = interaction.response_identifier.clone();
            Ok(PortableInteraction {
                properties: interaction.properties(),
                template_variables: interaction
                    .template_variables
                    .iter()
                    .filter_map(|variable| bound(&variable.template_identifier))
                    .collect(),
                context_variables: interaction
                    .context_variables
                    .iter()
                    .filter_map(|variable| bound(&variable.identifier))
                    .collect(),
                modules,
                state: states
                    .and_then(|states| states.get(&response_identifier))
                    .cloned(),
                response_identifier,
            })
        })
        .collect()
}

/// The identifiers of the responses that the portable custom interactions
/// of `item` are bound to.
pub(super) fn bound_responses(item: &AssessmentItem) -> BTreeSet<&Identifier> {
    item.portable_custom_interactions()
        .into_iter()
        .map(|interaction| &interaction.response_identifier)
        .collect()
}
