//! The check of the sheets of each testing programme and of the list of
//! demands, as `specs/programmes/coverage` states it.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use jsonschema::Validator;
use serde_json::Value;

use crate::{PROGRAMMES, Result};

/// The list of demands, in the directory of the testing programmes.
pub(crate) const DEMANDS: &str = "demands.json";

/// The format sheet, in the directory of a testing programme.
pub(crate) const FORMAT: &str = "format.json";

/// The journey sheet, in the directory of a testing programme.
const JOURNEY: &str = "journey.json";

/// The directory of the schemas, which holds no testing programme.
const SCHEMAS: &str = "schemas";

/// The file of the definitions the two sheets share.
const DEFINITIONS_SCHEMA: &str = "sheet-definitions.schema.json";

/// The URI under which the shared definitions are registered: a schema
/// without an `$id` has the base URI `json-schema:///`, so a relative
/// reference to the definitions resolves to it.
const DEFINITIONS_URI: &str = "json-schema:///sheet-definitions.schema.json";

/// The source of the practice demands.
pub(crate) const PRACTICE: &str = "practice";

/// The verdicts, in the directory of a testing programme.
pub(crate) const VERDICTS: &str = "runs/verdicts.json";

/// The two sheets of one testing programme, and its verdicts.
#[derive(Debug)]
pub(crate) struct Programme {
    /// The name of its directory, such as `skd-cpns`.
    pub(crate) name: String,
    pub(crate) format: Value,
    pub(crate) journey: Value,
    /// The verdicts, or an empty object where it has none yet.
    pub(crate) verdicts: Value,
}

impl Programme {
    /// Every testing programme of `root`: each directory but that of the
    /// schemas, in order of name.
    pub(crate) fn discover(root: &Path) -> Result<Vec<Self>> {
        let mut directories = fs::read_dir(root)
            .map_err(|error| format!("{}: {error}", root.display()))?
            .map(|entry| Ok(entry?.path()))
            .collect::<Result<Vec<PathBuf>>>()?;
        directories.retain(|path| path.is_dir() && !path.ends_with(SCHEMAS));
        directories.sort();
        directories
            .into_iter()
            .map(|directory| {
                Ok(Self {
                    name: directory
                        .file_name()
                        .and_then(|name| name.to_str())
                        .ok_or_else(|| format!("{}: not a name", directory.display()))?
                        .to_owned(),
                    format: parse(&directory.join(FORMAT))?,
                    journey: parse(&directory.join(JOURNEY))?,
                    verdicts: if directory.join(VERDICTS).exists() {
                        parse(&directory.join(VERDICTS))?
                    } else {
                        Value::Object(serde_json::Map::new())
                    },
                })
            })
            .collect()
    }

    /// The path of its file `file`, from the repository root.
    pub(crate) fn path(&self, file: &str) -> String {
        format!("{PROGRAMMES}/{}/{file}", self.name)
    }

    /// The name its owner gives it.
    pub(crate) fn title(&self) -> &str {
        self.format["programme"].as_str().unwrap_or(&self.name)
    }

    /// The demands its two sheets name.
    pub(crate) fn demands(&self) -> BTreeSet<&str> {
        [&self.format, &self.journey]
            .into_iter()
            .flat_map(values)
            .flat_map(|(_, value)| strings(&value["demands"]))
            .collect()
    }

    /// Each placeholder of its format sheet, by the JSON Pointer of the
    /// value, with its reason.
    pub(crate) fn placeholders(&self) -> Vec<(String, &str)> {
        values(&self.format)
            .into_iter()
            .filter_map(|(location, value)| Some((location, value["placeholder"].as_str()?)))
            .collect()
    }
}

/// The JSON of the file at `path`, or an error naming the file.
pub(crate) fn parse(path: &Path) -> Result<Value> {
    serde_json::from_str(&crate::read(path)?)
        .map_err(|error| format!("{}: {error}", path.display()).into())
}

/// The JSON Schemas of the two sheets and of the list of demands.
pub(crate) struct Schemas {
    format: Validator,
    journey: Validator,
    demands: Validator,
    pub(crate) verdicts: Validator,
}

impl Schemas {
    /// The schemas of the directory `schemas`.
    pub(crate) fn load(schemas: &Path) -> Result<Self> {
        let read = |name: &str| crate::read(&schemas.join(name));
        Self::new(
            &read("format-sheet.schema.json")?,
            &read("journey-sheet.schema.json")?,
            &read("demands.schema.json")?,
            &read("verdicts.schema.json")?,
            &read(DEFINITIONS_SCHEMA)?,
        )
    }

    pub(crate) fn new(
        format: &str,
        journey: &str,
        demands: &str,
        verdicts: &str,
        definitions: &str,
    ) -> Result<Self> {
        let definitions: Value = serde_json::from_str(definitions)?;
        let registry = jsonschema::Registry::new()
            .add(DEFINITIONS_URI, &definitions)?
            .prepare()?;
        let validator = |schema: &str| -> Result<Validator> {
            let schema: Value = serde_json::from_str(schema)?;
            Ok(jsonschema::options()
                .with_registry(&registry)
                .build(&schema)
                .map_err(|error| error.to_string())?)
        };
        Ok(Self {
            format: validator(format)?,
            journey: validator(journey)?,
            demands: validator(demands)?,
            verdicts: validator(verdicts)?,
        })
    }

    /// Each problem of `programmes` and of the list of `demands`, as the
    /// file, the location in it, and what is wrong.
    pub(crate) fn problems(&self, programmes: &[Programme], demands: &Value) -> Vec<String> {
        let demands_path = format!("{PROGRAMMES}/{DEMANDS}");
        let mut problems = violations(&self.demands, demands, &demands_path);
        let mut named = BTreeSet::new();
        for programme in programmes {
            let hosts = hosts(&programme.format);
            let mut cited = BTreeSet::new();
            for (sheet, validator, document) in [
                (FORMAT, &self.format, &programme.format),
                (JOURNEY, &self.journey, &programme.journey),
            ] {
                let path = programme.path(sheet);
                problems.extend(violations(validator, document, &path));
                for (location, value) in values(document) {
                    let place = format!("{path}: {location}");
                    cited.extend(
                        value["cites"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|citation| citation["document"].as_str()),
                    );
                    problems.extend(citation_problems(
                        value,
                        &programme.format["documents"],
                        &hosts,
                        &place,
                    ));
                    for demand in strings(&value["demands"]) {
                        named.insert(demand);
                        match demands.get(demand) {
                            None => problems.push(format!(
                                "{place}: names the demand {demand}, which {demands_path} does not hold"
                            )),
                            Some(entry) if entry["source"] == PRACTICE => problems.push(format!(
                                "{place}: names the demand {demand}, which is a practice demand"
                            )),
                            Some(_) => {}
                        }
                    }
                }
            }
            if let Some(documents) = programme.format["documents"].as_object() {
                problems.extend(
                    documents
                        .keys()
                        .filter(|key| !cited.contains(key.as_str()))
                        .map(|key| {
                            format!(
                                "{}: /documents/{key}: no value or statement cites the document",
                                programme.path(FORMAT)
                            )
                        }),
                );
            }
        }
        if let Some(demands) = demands.as_object() {
            problems.extend(
                demands
                    .iter()
                    .filter(|(id, entry)| {
                        entry["source"] != PRACTICE && !named.contains(id.as_str())
                    })
                    .map(|(id, _)| format!("{demands_path}: /{id}: no sheet names the demand")),
            );
        }
        problems
    }
}

/// Each way `document` departs from the schema of `validator`, as `path`,
/// the location in the document, and the reason.
pub(crate) fn violations(validator: &Validator, document: &Value, path: &str) -> Vec<String> {
    validator
        .iter_errors(document)
        .map(|error| {
            let location = error.instance_path().to_string();
            let location = if location.is_empty() { "/" } else { &location };
            format!("{path}: {location}: {error}")
        })
        .collect()
}

/// The hosts of the owners of the format sheet `format`.
fn hosts(format: &Value) -> Vec<&str> {
    format["owners"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|owner| strings(&owner["hosts"]))
        .collect()
}

/// The problems of the citations of `value`, at `place`: none and no
/// placeholder, a placeholder without a reason or with a citation, a document
/// that `documents` does not hold, or one at an address on none of `hosts`.
fn citation_problems(value: &Value, documents: &Value, hosts: &[&str], place: &str) -> Vec<String> {
    let cites = value["cites"].as_array().map_or(&[][..], Vec::as_slice);
    let placeholder = value["placeholder"].as_str().map(str::trim);
    let form = match (cites.is_empty(), placeholder) {
        (true, None) => Some("cites no document, and is no placeholder"),
        (_, Some("")) => Some("is a placeholder without a reason"),
        (false, Some(_)) => Some("is a placeholder, and cites a document"),
        (true, Some(_)) | (false, None) => None,
    };
    let form = form.map(|problem| format!("{place}: {problem}"));
    form.into_iter()
        .chain(cites.iter().filter_map(|citation| {
            let key = citation["document"].as_str()?;
            let Some(address) = documents[key]["address"].as_str() else {
                return Some(format!(
                    "{place}: cites {key}, which the documents of the format sheet do not hold"
                ));
            };
            let host = host(address);
            (!hosts
                .iter()
                .any(|owner| host == *owner || host.ends_with(&format!(".{owner}"))))
            .then(|| {
                format!("{place}: cites {key}, at {address}, which is on no host of the owners")
            })
        }))
        .collect()
}

/// The host of the URL `address`, in lower case.
fn host(address: &str) -> String {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    rest.split(['/', '?', '#', ':'])
        .next()
        .unwrap_or_default()
        .to_lowercase()
}

/// Every value of a format sheet or statement of a journey sheet in
/// `document`, each an object with demands, with its JSON Pointer.
fn values(document: &Value) -> Vec<(String, &Value)> {
    fn walk<'a>(value: &'a Value, location: &str, out: &mut Vec<(String, &'a Value)>) {
        match value {
            Value::Object(members) => {
                if members.contains_key("demands") {
                    out.push((location.to_owned(), value));
                }
                for (name, member) in members {
                    let name = name.replace('~', "~0").replace('/', "~1");
                    walk(member, &format!("{location}/{name}"), out);
                }
            }
            Value::Array(elements) => {
                for (index, element) in elements.iter().enumerate() {
                    walk(element, &format!("{location}/{index}"), out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(document, "", &mut out);
    out
}

/// The strings of the array `value`, or none where it is not one.
fn strings(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_material::{citation, demands, programme, schemas};

    #[test]
    fn the_sheets_of_a_programme_pass_the_check() {
        assert_eq!(
            schemas().problems(&[programme()], &demands()),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_value_without_a_citation_is_named() {
        // programmes/coverage#Value without a citation
        let mut programme = programme();
        programme.format["parts"][0]["timeLimit"]
            .as_object_mut()
            .expect("the time limit is an object")
            .remove("cites");
        assert_eq!(
            schemas().problems(&[programme], &demands()),
            [
                "programmes/toefl-itp/format.json: /parts/0/timeLimit: cites no document, and is no placeholder"
            ]
        );
    }

    #[test]
    fn a_citation_of_another_publisher_is_named() {
        // programmes/coverage#Citation of another publisher
        let mut programme = programme();
        programme.format["documents"]["NEWS"] = json!({
            "title": "An article",
            "address": "https://news.example/toefl-itp",
            "read": "2026-12-18",
        });
        programme.format["parts"][1]["timeLimit"]["cites"] = citation("NEWS");
        assert_eq!(
            schemas().problems(&[programme], &demands()),
            [
                "programmes/toefl-itp/format.json: /parts/1/timeLimit: cites NEWS, at https://news.example/toefl-itp, which is on no host of the owners"
            ]
        );
    }

    #[test]
    fn a_citation_of_a_host_below_an_owners_host_passes_and_one_that_ends_alike_does_not() {
        let mut programme = programme();
        programme.format["documents"]["HB"]["address"] = json!("https://Data.ETS.org:443/a");
        assert_eq!(
            schemas().problems(&[programme], &demands()),
            Vec::<String>::new()
        );
        let mut programme = self::programme();
        programme.format["documents"]["HB"]["address"] = json!("https://notets.org/a");
        let problems = schemas().problems(&[programme], &demands());
        // Each of the 14 values and statements cites the document.
        assert_eq!(problems.len(), 14, "{problems:?}");
        assert!(
            problems
                .iter()
                .all(|problem| problem.ends_with("which is on no host of the owners")),
            "{problems:?}"
        );
    }

    #[test]
    fn a_document_that_nothing_cites_is_named() {
        let mut programme = programme();
        programme.format["documents"]["OLD"] = json!({
            "title": "An earlier handbook",
            "address": "https://www.ets.org/old.pdf",
            "read": "2026-12-18",
        });
        assert_eq!(
            schemas().problems(&[programme], &demands()),
            [
                "programmes/toefl-itp/format.json: /documents/OLD: no value or statement cites the document"
            ]
        );
    }

    #[test]
    fn a_citation_of_a_document_the_sheet_does_not_hold_is_named() {
        let mut programme = programme();
        programme.journey["screens"][0]["statements"][0]["cites"] = citation("TF");
        assert_eq!(
            schemas().problems(&[programme], &demands()),
            [
                "programmes/toefl-itp/journey.json: /screens/0/statements/0: cites TF, which the documents of the format sheet do not hold"
            ]
        );
    }

    #[test]
    fn a_placeholder_with_its_reason_needs_no_citation() {
        // programmes/coverage#Placeholder of a scaled score table
        let mut programme = programme();
        programme.format["total"] = json!({
            "rule": "sum",
            "maximum": 677,
            "placeholder": "ETS does not publish its table of scaled scores",
            "demands": [],
        });
        assert_eq!(
            schemas().problems(&[programme], &demands()),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_placeholder_without_a_reason_is_named() {
        // programmes/coverage#Placeholder without a reason
        let mut programme = programme();
        programme.format["total"] = json!({
            "rule": "sum",
            "maximum": 677,
            "placeholder": "",
            "demands": [],
        });
        assert_eq!(
            schemas().problems(&[programme], &demands()),
            ["programmes/toefl-itp/format.json: /total: is a placeholder without a reason"]
        );
    }

    #[test]
    fn a_placeholder_that_cites_is_refused() {
        let mut programme = programme();
        programme.format["total"]["placeholder"] = json!("ETS keeps it");
        assert_eq!(
            schemas().problems(&[programme], &demands()),
            ["programmes/toefl-itp/format.json: /total: is a placeholder, and cites a document"]
        );
    }

    #[test]
    fn a_statement_without_a_citation_is_named() {
        // programmes/coverage#Behaviour without a citation
        let mut programme = programme();
        programme.journey["screens"][0]["statements"][0]
            .as_object_mut()
            .expect("the statement is an object")
            .remove("cites");
        assert_eq!(
            schemas().problems(&[programme], &demands()),
            [
                "programmes/toefl-itp/journey.json: /screens/0/statements/0: cites no document, and is no placeholder"
            ]
        );
    }

    #[test]
    fn an_unknown_demand_is_named_with_its_sheet() {
        // programmes/coverage#Sheet names an unknown demand
        let mut programme = programme();
        programme.format["parts"][0]["timeLimit"]["demands"] = json!(["time-limit-of-a-section"]);
        assert_eq!(
            schemas().problems(&[programme], &demands()),
            [
                "programmes/toefl-itp/format.json: /parts/0/timeLimit: names the demand time-limit-of-a-section, which programmes/demands.json does not hold"
            ]
        );
    }

    #[test]
    fn a_demand_of_a_programme_that_no_sheet_names_is_named() {
        // programmes/coverage#Demand no sheet names
        let mut demands = demands();
        demands["volume-control"] = json!({ "statement": "The candidate sets the volume." });
        assert_eq!(
            schemas().problems(&[programme()], &demands),
            ["programmes/demands.json: /volume-control: no sheet names the demand"]
        );
    }

    #[test]
    fn a_practice_demand_needs_no_sheet_and_no_sheet_names_it() {
        // programmes/coverage#Practice demand
        let mut demands = demands();
        demands["start-without-invigilator"] = json!({
            "statement": "A candidate starts without an invigilator.",
            "source": PRACTICE,
        });
        assert_eq!(
            schemas().problems(&[programme()], &demands),
            Vec::<String>::new()
        );
        let mut programme = programme();
        programme.journey["screens"][0]["statements"][0]["demands"] = json!([
            "recording-plays-once-by-itself",
            "start-without-invigilator"
        ]);
        assert_eq!(
            schemas().problems(&[programme], &demands),
            [
                "programmes/toefl-itp/journey.json: /screens/0/statements/0: names the demand start-without-invigilator, which is a practice demand"
            ]
        );
    }

    #[test]
    fn a_demand_outside_a_simulation_with_its_reason_passes() {
        // programmes/coverage#Delivery without a server
        let mut programme = programme();
        programme.journey["screens"][0]["statements"][0]["demands"] =
            json!(["recording-plays-once-by-itself", "offline-delivery"]);
        let mut demands = demands();
        demands["offline-delivery"] = json!({
            "statement": "Each candidate's device answers with no server reachable.",
            "outside": "Time and scoring on a device without a server sit where the candidate can change them.",
        });
        assert_eq!(
            schemas().problems(&[programme], &demands),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_demand_outside_a_simulation_without_a_reason_is_named() {
        // programmes/coverage#Outside without a reason
        let mut programme = programme();
        programme.journey["screens"][0]["statements"][0]["demands"] =
            json!(["recording-plays-once-by-itself", "offline-delivery"]);
        let mut demands = demands();
        demands["offline-delivery"] = json!({
            "statement": "Answers are given without a connection.",
            "outside": "",
        });
        assert_eq!(
            schemas().problems(&[programme], &demands),
            [
                "programmes/demands.json: /offline-delivery/outside: \"\" is shorter than 1 character"
            ]
        );
    }

    #[test]
    fn a_demand_met_with_an_exception_and_no_reason_is_named() {
        // programmes/coverage#Exception without a reason
        let mut demands = demands();
        demands["recording-plays-once-by-itself"]["exception"] = json!("It plays twice.");
        assert_eq!(
            schemas().problems(&[programme()], &demands),
            [
                "programmes/demands.json: /recording-plays-once-by-itself: \"reason\" is a required property"
            ]
        );
    }

    #[test]
    fn the_host_of_an_address_leaves_out_its_port_path_and_case() {
        assert_eq!(
            host("https://Data-JDIH.menpan.go.id:443/a?b#c"),
            "data-jdih.menpan.go.id"
        );
        assert_eq!(host("https://cat.bkn.go.id?page=1"), "cat.bkn.go.id");
    }
}
