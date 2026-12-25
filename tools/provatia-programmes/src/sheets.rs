//! The check of the sheets of each testing programme and of the list of
//! demands, as `specs/programmes/coverage` states it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::slice;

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
        let mut names = Vec::new();
        for entry in fs::read_dir(root).map_err(|error| format!("{}: {error}", root.display()))? {
            let path = entry?.path();
            if path.is_dir() && !path.ends_with(SCHEMAS) {
                let name = path.file_name().and_then(|name| name.to_str());
                let name = name.ok_or_else(|| format!("{}: not a name", path.display()))?;
                names.push(name.to_owned());
            }
        }
        names.sort();
        let mut sheets = BTreeMap::new();
        for name in &names {
            for file in [FORMAT, JOURNEY] {
                let path = format!("{name}/{file}");
                let sheet = parse(&root.join(&path))?;
                sheets.insert(path, sheet);
            }
        }
        names
            .into_iter()
            .map(|name| {
                let sheet = |file| value_at(&sheets, &format!("{name}/{file}"), "", &[]);
                let verdicts = root.join(&name).join(VERDICTS);
                Ok(Self {
                    format: sheet(FORMAT)?,
                    journey: sheet(JOURNEY)?,
                    verdicts: if verdicts.exists() {
                        parse(&verdicts)?
                    } else {
                        Value::Object(serde_json::Map::new())
                    },
                    name,
                })
            })
            .collect()
    }

    /// The testing programmes below `root` of the directories `named`, or
    /// every one when none is named.
    pub(crate) fn named(root: &Path, named: &[String]) -> Result<Vec<Self>> {
        let mut programmes = Self::discover(root)?;
        if let Some(unknown) = named
            .iter()
            .find(|name| programmes.iter().all(|programme| programme.name != **name))
        {
            return Err(format!("{PROGRAMMES}/{unknown}: no such testing programme").into());
        }
        programmes.retain(|programme| named.is_empty() || named.contains(&programme.name));
        Ok(programmes)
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

/// The value at the JSON Pointer `pointer` of the sheet `path`, one of
/// `sheets` by their paths in `programmes/`. Each reference in it gives way to
/// the value it names. `through` holds the places of the references that led
/// here.
fn value_at(
    sheets: &BTreeMap<String, Value>,
    path: &str,
    pointer: &str,
    through: &[String],
) -> Result<Value> {
    let place = format!("{PROGRAMMES}/{path}: {pointer}");
    let value = sheets
        .get(path)
        .and_then(|sheet| sheet.pointer(pointer))
        .ok_or_else(|| format!("{place}: no sheet holds this value"))?;
    let below = |name: &str| value_at(sheets, path, &member(pointer, name), through);
    let Some(reference) = value.get("$ref") else {
        return match value {
            Value::Object(members) => members
                .keys()
                .map(|name| Ok((name.clone(), below(name)?)))
                .collect(),
            Value::Array(elements) => (0..elements.len())
                .map(|index| below(&index.to_string()))
                .collect(),
            _ => Ok(value.clone()),
        };
    };
    if through.contains(&place) {
        return Err(format!("{place}: the reference leads back to itself").into());
    }
    let (path, pointer) = reference
        .as_str()
        .filter(|_| value.as_object().is_some_and(|members| members.len() == 1))
        .and_then(|reference| reference.split_once('#'))
        .and_then(|(file, pointer)| match file {
            "" => Some((path, pointer)),
            _ => Some((file.strip_prefix("../")?, pointer)),
        })
        .ok_or_else(|| {
            format!(
                "{place}: a reference is `#<JSON Pointer>` or `../<programme>/<sheet>#<JSON Pointer>`, with no member beside it"
            )
        })?;
    let through = [through, slice::from_ref(&place)].concat();
    value_at(sheets, path, pointer, &through).map_err(|error| format!("{place}: {error}").into())
}

/// The JSON Pointer of the member `name` of the object at `location`.
fn member(location: &str, name: &str) -> String {
    let name = name.replace('~', "~0").replace('/', "~1");
    format!("{location}/{name}")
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
                for (name, value) in members {
                    walk(value, &member(location, name), out);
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
    use tempfile::TempDir;

    use super::*;
    use crate::test_material::{citation, demands, programme, schemas};

    /// A directory that holds each of `sheets` at its path.
    fn directory(sheets: &Value) -> TempDir {
        let root = tempfile::tempdir().expect("a directory");
        for (path, sheet) in sheets.as_object().expect("the sheets") {
            let path = root.path().join(path);
            fs::create_dir_all(path.parent().expect("a directory")).expect("it is made");
            fs::write(path, sheet.to_string()).expect("the sheet is written");
        }
        root
    }

    /// The testing programmes of a directory that holds each of `sheets` at
    /// its path.
    fn discovered(sheets: &Value) -> Result<Vec<Programme>> {
        Programme::discover(directory(sheets).path())
    }

    #[test]
    fn the_programmes_are_those_named_or_every_one() {
        let root = directory(&json!({
            "first/format.json": {},
            "first/journey.json": {},
            "second/format.json": {},
            "second/journey.json": {},
        }));
        let names = |named: &[&str]| -> Result<Vec<String>> {
            let named: Vec<String> = named.iter().map(ToString::to_string).collect();
            let programmes = Programme::named(root.path(), &named)?;
            Ok(programmes
                .into_iter()
                .map(|programme| programme.name)
                .collect())
        };
        assert_eq!(names(&[]).expect("every one"), ["first", "second"]);
        assert_eq!(names(&["second"]).expect("the one named"), ["second"]);
        let unknown = names(&["second", "third"]).expect_err("there is no third");
        assert_eq!(
            unknown.to_string(),
            "programmes/third: no such testing programme"
        );
    }

    #[test]
    fn a_reference_stands_for_the_value_it_names_in_its_own_sheet_or_another() {
        let programmes = discovered(&json!({
            "first/format.json": {
                "scales/bands": { "maximum": 9 },
                "parts": [{ "scale": { "$ref": "#/scales~1bands" } }, 40],
            },
            "first/journey.json": {},
            "second/format.json": { "parts": { "$ref": "../first/format.json#/parts" } },
            "second/journey.json": { "$ref": "../first/journey.json#" },
        }))
        .expect("the sheets are read");
        assert_eq!(
            programmes[1].format,
            json!({ "parts": [{ "scale": { "maximum": 9 } }, 40] })
        );
        assert_eq!(programmes[1].journey, json!({}));
    }

    #[test]
    fn a_value_of_another_sheet_is_checked_as_one_of_the_sheet_that_refers_to_it() {
        let mut first = programme();
        first.format["documents"]["TF"] = first.format["documents"]["HB"].clone();
        first.format["parts"][0]["timeLimit"]["cites"] = citation("TF");
        let mut second = programme();
        second.format["parts"][0]["timeLimit"] =
            json!({ "$ref": "../first/format.json#/parts/0/timeLimit" });
        let programmes = discovered(&json!({
            "first/format.json": first.format,
            "first/journey.json": first.journey,
            "second/format.json": second.format,
            "second/journey.json": second.journey,
        }))
        .expect("the sheets are read");
        assert_eq!(
            schemas().problems(&programmes, &demands()),
            [
                "programmes/second/format.json: /parts/0/timeLimit: cites TF, which the documents of the format sheet do not hold"
            ]
        );
    }

    #[test]
    fn a_reference_that_names_no_value_is_refused_with_its_place() {
        const FORM: &str = "a reference is `#<JSON Pointer>` or `../<programme>/<sheet>#<JSON Pointer>`, with no member beside it";
        const CIRCLE: &str = "the reference leads back to itself";
        const NOTHING: &str = "no sheet holds this value";
        for (reference, problem) in [
            (json!({ "$ref": 9 }), FORM.to_owned()),
            (json!({ "$ref": "../first/format.json" }), FORM.to_owned()),
            (json!({ "$ref": "format.json#/scale" }), FORM.to_owned()),
            (json!({ "$ref": "#/scale", "note": "" }), FORM.to_owned()),
            (
                json!({ "$ref": "#/scales" }),
                format!("programmes/first/format.json: /scales: {NOTHING}"),
            ),
            (
                json!({ "$ref": "../second/format.json#/scale" }),
                format!("programmes/second/format.json: /scale: {NOTHING}"),
            ),
            (
                json!({ "$ref": "#" }),
                format!("programmes/first/format.json: /total: {CIRCLE}"),
            ),
            (
                json!({ "$ref": "../first/journey.json#/total" }),
                format!(
                    "programmes/first/journey.json: /total: programmes/first/format.json: /total: {CIRCLE}"
                ),
            ),
        ] {
            let refused = discovered(&json!({
                "first/format.json": { "scale": 9, "total": reference },
                "first/journey.json": { "total": { "$ref": "../first/format.json#/total" } },
            }))
            .expect_err("the reference is refused");
            assert_eq!(
                refused.to_string(),
                format!("programmes/first/format.json: /total: {problem}")
            );
        }
    }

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
