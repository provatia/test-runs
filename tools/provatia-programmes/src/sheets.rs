//! The sheets of each testing programme and the list of demands, and the
//! check of what the sheets cite and demand, as `specs/programmes/coverage`
//! states it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::slice;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::cited::{self, Cited, Grounds, grounds, listed, member};
use crate::format_sheet::{Document, FormatSheet};
use crate::verdicts::Verdicts;
use crate::{PROGRAMMES, Result};

/// The list of demands, in the directory of the testing programmes.
const DEMANDS: &str = "demands.json";

/// The format sheet, in the directory of a testing programme.
pub(crate) const FORMAT: &str = "format.json";

/// The journey sheet, in the directory of a testing programme.
const JOURNEY: &str = "journey.json";

/// The verdicts, in the directory of a testing programme.
pub(crate) const VERDICTS: &str = "verdicts.json";

/// A testing programme.
#[derive(Debug)]
pub(crate) struct Programme {
    /// The name of its directory, such as `skd-cpns`.
    pub(crate) name: String,
    pub(crate) sheet: FormatSheet,
    /// The verdicts on its demands, none where it has none yet.
    pub(crate) verdicts: Verdicts,
    /// What each value of its format sheet and each statement of its journey
    /// sheet rests on, by the sheet and the JSON Pointer in it.
    grounds: Vec<(&'static str, String, Grounds)>,
}

impl Programme {
    /// The testing programme of the directory `name`, with its sheets, in
    /// which each reference has given way to the value it names.
    pub(crate) fn new(
        name: &str,
        format: &Value,
        journey: &Value,
        verdicts: &Value,
    ) -> Result<Self> {
        let path = |file: &str| format!("{PROGRAMMES}/{name}/{file}");
        let sheet = read(&path(FORMAT), format)?;
        read::<Journey>(&path(JOURNEY), journey)?;
        let mut every = Vec::new();
        for (file, sheet) in [(FORMAT, format), (JOURNEY, journey)] {
            let grounds = grounds(sheet)?.into_iter();
            every.extend(grounds.map(|(at, grounds)| (file, at, grounds)));
        }
        Ok(Self {
            name: name.to_owned(),
            sheet,
            verdicts: read(&path(VERDICTS), verdicts)?,
            grounds: every,
        })
    }

    /// Every testing programme of `root`, each a directory, in order of name.
    pub(crate) fn discover(root: &Path) -> Result<Vec<Self>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(root).map_err(|error| format!("{}: {error}", root.display()))? {
            let path = entry?.path();
            if path.is_dir() {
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
                if let Some(problem) = repeated_reason(&sheet, "", &mut BTreeMap::new()) {
                    return Err(format!("{PROGRAMMES}/{path}: {problem}").into());
                }
                sheets.insert(path, sheet);
            }
        }
        let programmes = names.iter().map(|name| {
            let sheet = |file| value_at(&sheets, &format!("{name}/{file}"), "", &[]);
            let verdicts = root.join(name).join(VERDICTS);
            let verdicts = if verdicts.exists() {
                parse(&verdicts)?
            } else {
                json!({})
            };
            Self::new(name, &sheet(FORMAT)?, &sheet(JOURNEY)?, &verdicts)
        });
        programmes.collect()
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
        &self.sheet.programme
    }

    /// The demands its two sheets name.
    pub(crate) fn demands(&self) -> BTreeSet<&str> {
        let grounds = self.grounds.iter();
        let demands = grounds.flat_map(|(.., grounds)| &grounds.demands);
        demands.map(String::as_str).collect()
    }

    /// Each placeholder of its sheets, by the JSON Pointer of the value, with
    /// its reason.
    pub(crate) fn placeholders(&self) -> impl Iterator<Item = (&str, &str)> {
        self.grounds.iter().filter_map(|(_, at, grounds)| {
            let placeholder = grounds.placeholder.as_ref()?;
            Some((at.as_str(), placeholder.reason.as_str()))
        })
    }

    /// Whether the URL `address` is on a host of its owners, or below one.
    fn is_owners(&self, address: &str) -> bool {
        let Some(address) = address.strip_prefix("https://") else {
            return false;
        };
        let host = address.split(['/', '?', '#', ':']).next();
        let host = host.unwrap_or_default().to_lowercase();
        let mut hosts = self.sheet.owners.iter().flat_map(|owner| &owner.hosts);
        hosts.any(|owner| host == *owner || host.ends_with(&format!(".{owner}")))
    }
}

/// A journey sheet: what a candidate must know of the day, and the screens of
/// a testing programme in the order they meet them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(dead_code, reason = "people read it")]
struct Journey {
    day: Day,
    #[serde(deserialize_with = "listed")]
    screens: Vec<Screen>,
}

/// What a candidate must know of the day of the test, each answered by the
/// owner or left unsaid.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(dead_code, reason = "people read it")]
struct Day {
    /// Until when they are let in.
    lateness: Answer,
    /// How they show who they are.
    identity: Answer,
    /// Whether they may use a calculator.
    calculator: Answer,
    /// What they may write on, such as paper or a board.
    paper: Answer,
    /// Whether they may make notes in the test itself.
    notes: Answer,
    /// Whether they may mark its text.
    marks: Answer,
    /// How the devices are checked before the start.
    devices: Answer,
    /// When there is a break.
    breaks: Answer,
    /// Whether they may leave the room, and what it costs.
    leaving: Answer,
}

#[derive(Deserialize)]
#[serde(
    untagged,
    deny_unknown_fields,
    expecting = "a statement that cites the owner, or the documents in which it is `unsaid`"
)]
#[expect(dead_code, reason = "people read it")]
enum Answer {
    Said(Cited<Statement>),
    Unsaid {
        #[serde(deserialize_with = "listed")]
        unsaid: Vec<String>,
    },
}

/// A screen, by the name its owner gives it where it gives one, with what
/// the candidate can do on it, or what happens.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(dead_code, reason = "people read it")]
struct Screen {
    screen: String,
    #[serde(deserialize_with = "listed")]
    statements: Vec<Cited<Statement>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(dead_code, reason = "people read it")]
struct Statement {
    statement: String,
}

/// Every demand, once, by its identifier.
pub(crate) type Demands = BTreeMap<String, Demand>;

/// What an owner, or a practice test, asks of Provatia.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Demand {
    /// One sentence that a run shows to hold or not.
    #[expect(dead_code, reason = "people read it")]
    statement: String,
    /// Where it comes from, where not from the sheets that name it.
    source: Option<Source>,
    /// Whether it says who is admitted, by whom, or with which code, which
    /// one run shows for every testing programme.
    #[serde(default)]
    pub(crate) admission: bool,
    /// The decision that leaves it out of a simulation and says why. It then
    /// needs no run and no verdict.
    pub(crate) outside: Option<String>,
    /// The part of it that Provatia does not meet, by a decision, which the
    /// coverage matrix shows beside each verdict on it.
    pub(crate) exception: Option<String>,
    /// Why Provatia does not meet that part.
    pub(crate) reason: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Source {
    /// Practice tests, of which no owner publishes it.
    Practice,
}

impl Demand {
    pub(crate) fn is_practice(&self) -> bool {
        self.source.is_some()
    }
}

/// The list of demands, below `root`.
pub(crate) fn demands(root: &Path) -> Result<Demands> {
    read(
        &format!("{PROGRAMMES}/{DEMANDS}"),
        &parse(&root.join(DEMANDS))?,
    )
}

/// Each problem of what `programmes` cite and demand, and of the list of
/// `demands`: the file, the place in it, and what is wrong.
pub(crate) fn problems(programmes: &[Programme], demands: &Demands) -> Vec<String> {
    let list = format!("{PROGRAMMES}/{DEMANDS}");
    let mut problems = Vec::new();
    for programme in programmes {
        let documents = &programme.sheet.documents;
        let mut named = BTreeSet::new();
        for (sheet, at, grounds) in &programme.grounds {
            let mut problem =
                |what: String| problems.push(format!("{}: {at}: {what}", programme.path(sheet)));
            for key in grounds.documents() {
                named.insert(key);
                match documents.get(key) {
                    None => problem(format!(
                        "names {key}, which the documents of the format sheet do not hold"
                    )),
                    Some(Document { address, .. }) if !programme.is_owners(address) => {
                        problem(format!(
                            "names {key}, at {address}, which is no https address on a host of the owners"
                        ));
                    }
                    Some(_) => {}
                }
            }
            let placeholder = grounds.placeholder.as_ref();
            if placeholder.is_some_and(|of| of.sought.is_empty()) {
                problem(
                    "is a placeholder, and names no document that was looked through for its value"
                        .to_owned(),
                );
            }
            for number in &grounds.unquoted {
                problem(format!(
                    "{number} stands neither in a quote of its citation nor in its note"
                ));
            }
            for demand in &grounds.demands {
                match demands.get(demand) {
                    None => problem(format!(
                        "names the demand {demand}, which {list} does not hold"
                    )),
                    Some(entry) if entry.is_practice() => problem(format!(
                        "names the demand {demand}, which is a practice demand"
                    )),
                    Some(_) => {}
                }
            }
        }
        let unnamed = documents.keys().filter(|key| !named.contains(key));
        problems.extend(unnamed.map(|key| {
            format!(
                "{}: /documents/{key}: no value or statement names the document",
                programme.path(FORMAT)
            )
        }));
    }
    let named: BTreeSet<&str> = programmes.iter().flat_map(Programme::demands).collect();
    for (id, demand) in demands {
        if !demand.is_practice() && !named.contains(id.as_str()) {
            problems.push(format!("{list}: /{id}: no sheet names the demand"));
        }
        if demand.exception.is_some() != demand.reason.is_some() {
            problems.push(format!(
                "{list}: /{id}: an exception and its reason stand together"
            ));
        }
    }
    problems
}

/// The JSON of the file at `path`, or an error naming the file.
pub(crate) fn parse(path: &Path) -> Result<Value> {
    serde_json::from_str(&crate::read(path)?)
        .map_err(|error| format!("{}: {error}", path.display()).into())
}

/// The first `placeholder` of `value`, at the JSON Pointer `at`, whose
/// `reason` is one of those `given` before it, each with its place.
fn repeated_reason<'a>(
    value: &'a Value,
    at: &str,
    given: &mut BTreeMap<&'a str, String>,
) -> Option<String> {
    let mut below = |name: &str, value: &'a Value| {
        let at = at.to_owned() + &member(name);
        let reason = value.get("reason").and_then(Value::as_str);
        let Some(reason) = reason.filter(|_| name == "placeholder") else {
            return repeated_reason(value, &at, given);
        };
        let first = given.insert(reason, at.clone())?;
        Some(format!(
            r##"{at}: repeats {first}, for which `{{ "$ref": "#{first}" }}` stands"##
        ))
    };
    match value {
        Value::Object(members) => members.iter().find_map(|(name, value)| below(name, value)),
        Value::Array(elements) => {
            let mut elements = elements.iter().enumerate();
            elements.find_map(|(index, value)| below(&index.to_string(), value))
        }
        _ => None,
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
    let below = |name: &str| value_at(sheets, path, &(pointer.to_owned() + &member(name)), through);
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

/// What `value`, the JSON of the file `path`, holds.
fn read<T: DeserializeOwned>(path: &str, value: &Value) -> Result<T> {
    if let Some(place) = blank(value) {
        return Err(format!("{path}: {place}: says nothing").into());
    }
    cited::read(value.clone()).map_err(|error| format!("{path}: {error}").into())
}

/// The JSON Pointer of the first text of `value` that says nothing.
fn blank(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => text.trim().is_empty().then(String::new),
        Value::Array(elements) => {
            let mut elements = elements.iter().enumerate();
            elements.find_map(|(index, value)| Some(format!("/{index}{}", blank(value)?)))
        }
        Value::Object(members) => {
            let mut members = members.iter();
            members.find_map(|(name, value)| Some(member(name) + &blank(value)?))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_material::{Sheets, changed, citation, demand, demands, programme};

    #[test]
    fn the_programmes_are_those_named_or_every_one() {
        let root = tempfile::tempdir().expect("a directory");
        let sheets = programme();
        for name in ["first", "second"] {
            let directory = root.path().join(name);
            fs::create_dir(&directory).expect("the directory is made");
            for (file, sheet) in [(FORMAT, &sheets.format), (JOURNEY, &sheets.journey)] {
                fs::write(directory.join(file), sheet.to_string()).expect("the sheet is written");
            }
        }
        let names = |named: &[&str]| -> Result<Vec<String>> {
            let named: Vec<String> = named.iter().map(ToString::to_string).collect();
            let programmes = Programme::named(root.path(), &named)?.into_iter();
            Ok(programmes.map(|programme| programme.name).collect())
        };
        assert_eq!(names(&[]).expect("every one"), ["first", "second"]);
        assert_eq!(names(&["second"]).expect("the one named"), ["second"]);
        let unknown = names(&["second", "third"]).expect_err("there is no third");
        assert_eq!(
            unknown.to_string(),
            "programmes/third: no such testing programme"
        );
    }

    /// The sheet `path` of `sheets`, with what its references name.
    fn resolved(sheets: Value, path: &str) -> Result<Value> {
        value_at(&serde_json::from_value(sheets)?, path, "", &[])
    }

    #[test]
    fn a_reference_stands_for_the_value_it_names_in_its_own_sheet_or_another() {
        let sheets = json!({
            "first/format.json": {
                "scales/bands": { "maximum": 9 },
                "parts": [{ "scale": { "$ref": "#/scales~1bands" } }, 40],
            },
            "second/format.json": { "parts": { "$ref": "../first/format.json#/parts" } },
        });
        assert_eq!(
            resolved(sheets, "second/format.json").expect("the sheet"),
            json!({ "parts": [{ "scale": { "maximum": 9 } }, 40] })
        );
    }

    #[test]
    fn a_placeholder_whose_reason_the_sheet_gives_before_is_refused() {
        // programmes/coverage#Reason that holds for two values
        let root = tempfile::tempdir().expect("a directory");
        let directory = root.path().join("first");
        fs::create_dir(&directory).expect("the directory is made");
        let of = |total: Value| {
            let changes = json!({ "/edition": { "edition": "2026", "placeholder": { "reason": "ETS keeps it." } }, "/total": total });
            let format = changed(changes).to_string();
            fs::write(directory.join(FORMAT), format).expect("the sheet is written");
            fs::write(directory.join(JOURNEY), programme().journey.to_string())
                .expect("the sheet is written");
            Programme::discover(root.path()).map(|_| ())
        };
        let again =
            json!({ "rule": "sum", "maximum": 100, "placeholder": { "reason": "ETS keeps it." } });
        let refused = of(again).expect_err("it is refused").to_string();
        assert_eq!(
            refused,
            r##"programmes/first/format.json: /total/placeholder: repeats /edition/placeholder, for which `{ "$ref": "#/edition/placeholder" }` stands"##
        );
        let referred = json!({ "rule": "sum", "maximum": 100, "placeholder": { "$ref": "#/edition/placeholder" } });
        of(referred).expect("a reference to the reason");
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
            let sheets = json!({
                "first/format.json": { "scale": 9, "total": reference },
                "first/journey.json": { "total": { "$ref": "../first/format.json#/total" } },
            });
            let refused = resolved(sheets, "first/format.json").expect_err("it is refused");
            assert_eq!(
                refused.to_string(),
                format!("programmes/first/format.json: /total: {problem}")
            );
        }
    }

    #[test]
    fn what_a_sheet_may_not_hold_is_named_with_its_place_and_what_it_may() {
        for (at, name, value, problem) in [
            // programmes/coverage#Value without a citation
            (
                "/parts/0/timeLimit",
                "cites",
                json!([]),
                "/parts/0/timeLimit: cites no document, and is no placeholder",
            ),
            (
                "/parts/0/timeLimit",
                "demands",
                json!([]),
                "/parts/0/timeLimit/demands: invalid value: sequence, expected one or more",
            ),
            // programmes/coverage#Placeholder without a reason
            (
                "/total",
                "placeholder",
                json!({ "reason": " " }),
                "/total/placeholder/reason: says nothing",
            ),
            (
                "/total",
                "placeholder",
                json!({ "reason": "ETS keeps it." }),
                "/total: is a placeholder, and cites a document",
            ),
            (
                "/parts/0/sections/0/questions",
                "count",
                json!(0),
                "/parts/0/sections/0/questions/count: invalid value: integer `0`, expected a nonzero usize",
            ),
            (
                "/total",
                "roundTo",
                json!(0),
                "/total/roundTo: invalid value: `0`, expected a number above 0",
            ),
            (
                "/parts/0/sections/0/questionKinds/0",
                "choises",
                json!(4),
                "/parts/0/sections/0/questionKinds/0/choises: unknown field `choises`, expected one of `task`,",
            ),
            (
                "/parts/0/sections/0/scoring",
                "unanswered",
                json!("0"),
                "/parts/0/sections/0/scoring: the points of `correct`, `incorrect`, and `unanswered` questions;",
            ),
            (
                "/parts/1",
                "sections",
                json!([]),
                "/parts/1/sections: invalid value: sequence, expected one or more",
            ),
            (
                "/documents/HB",
                "read",
                json!("2026-02-30"),
                "/documents/HB/read: ",
            ),
        ] {
            let mut sheets = programme();
            sheets.format.pointer_mut(at).expect("the place")[name] = value;
            let refused = sheets.programme().expect_err("it is refused").to_string();
            let problem = format!("programmes/toefl-itp/format.json: {problem}");
            assert!(refused.starts_with(&problem), "{refused}\n{problem}");
        }
    }

    #[test]
    fn a_statement_without_a_citation_is_named() {
        // programmes/coverage#Behaviour without a citation
        let mut sheets = programme();
        sheets.journey["screens"][0]["statements"][0]["cites"] = json!([]);
        assert_eq!(
            sheets.programme().expect_err("it is refused").to_string(),
            "programmes/toefl-itp/journey.json: /screens/0/statements/0: cites no document, and is no placeholder"
        );
    }

    #[test]
    fn a_demand_outside_a_simulation_without_a_reason_is_named() {
        // programmes/coverage#Outside without a reason
        let list = json!({ "offline-delivery": { "statement": "Offline.", "outside": "" } });
        assert_eq!(
            read::<Demands>("programmes/demands.json", &list)
                .expect_err("it is refused")
                .to_string(),
            "programmes/demands.json: /offline-delivery/outside: says nothing"
        );
    }

    #[test]
    fn the_sheets_of_a_programme_pass_the_check() {
        assert_eq!(
            problems(&[programme().read()], &demands()),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_document_on_no_host_of_the_owners_is_named_with_each_value_that_cites_it() {
        // programmes/coverage#Citation of another publisher
        let problems_at = |address: &str| {
            let mut sheets = programme();
            sheets.format["documents"]["NEWS"] =
                json!({ "title": "An article", "address": address, "read": "2026-12-18" });
            sheets.format["parts"][1]["timeLimit"]["cites"] = citation("NEWS");
            problems(&[sheets.read()], &demands())
        };
        for address in ["https://www.ets.org/a", "https://Data.ETS.org:443/a?b#c"] {
            assert_eq!(problems_at(address), Vec::<String>::new(), "{address}");
        }
        for address in [
            "https://news.example/toefl-itp",
            "https://notets.org/a",
            "http://www.ets.org/a",
        ] {
            assert_eq!(
                problems_at(address),
                [format!(
                    "programmes/toefl-itp/format.json: /parts/1/timeLimit: names NEWS, at {address}, which is no https address on a host of the owners"
                )]
            );
        }
    }

    #[test]
    fn a_number_told_to_a_candidate_that_its_owners_words_do_not_hold_is_named() {
        // programmes/coverage#Time copied wrongly
        const SECTION: &str = "/parts/0/sections/0";
        type Case = (
            &'static str,
            fn(Value) -> Value,
            Value,
            Value,
            &'static str,
            &'static str,
        );
        let limit: fn(Value) -> Value = |of| json!({ "seconds": of });
        let speech = |of| json!([{ "interaction": "spokenAnswer", "responseSeconds": of }]);
        let scale = |of| json!({ "minimum": 0, "maximum": of });
        let levels = |of| json!([{ "of": ["SCORE"], "table": [[of, "A"], [0, "B"]] }]);
        let ranks = |of| json!([{ "of": ["SCORE"], "ending": "RANK", "table": [[0, of]] }]);
        let cases: [Case; 8] = [
            ("/timeLimit", limit, json!(2400), json!(2500), "40 min", "-"),
            (
                "/timeLimit",
                limit,
                json!(5400),
                json!(5401),
                "1.5 hours",
                "-",
            ),
            (
                "/timeLimit",
                limit,
                json!(1800),
                json!(600),
                "3 x 9 menit",
                "30 minutes",
            ),
            (
                "/questionKinds",
                speech,
                json!(35),
                json!(40),
                "35 seconds",
                "-",
            ),
            (
                "/threshold",
                |of| json!({ "minimum": of }),
                json!(65),
                json!(64),
                "65.",
                "-",
            ),
            ("/scale", scale, json!(1000), json!(100), "up to 1,000", "-"),
            ("", levels, json!(72.5), json!(75.5), "nilai 72,50", "-"),
            ("", ranks, json!(99), json!(98), "over 99", "-"),
        ];
        for (member, value, right, wrong, quote, note) in cases {
            let place = if member.is_empty() {
                "/levels".to_owned()
            } else {
                format!("{SECTION}{member}")
            };
            let problems_with = |number: &Value| {
                let mut value = value(number.clone());
                let cited = if value.is_array() {
                    &mut value[0]
                } else {
                    &mut value
                };
                cited["cites"] = json!([{ "document": "HB", "at": "p. 1", "quote": quote }]);
                cited["note"] = json!(note);
                let mut sheets = programme();
                sheets.format = changed(json!({ (place.as_str()): value }));
                problems(&[sheets.read()], &demands())
            };
            assert_eq!(problems_with(&right), Vec::<String>::new(), "{place}");
            let place = if value(right).is_array() {
                place.clone() + "/0"
            } else {
                place.clone()
            };
            assert_eq!(
                problems_with(&wrong),
                [format!(
                    "programmes/toefl-itp/format.json: {place}: {wrong} stands neither in a quote of its citation nor in its note"
                )]
            );
        }
    }

    #[test]
    fn a_document_cited_and_not_held_or_held_and_not_cited_is_named() {
        let mut sheets = programme();
        sheets.format["documents"]["OLD"] = sheets.format["documents"]["HB"].clone();
        sheets.journey["screens"][0]["statements"][0]["cites"] = citation("TF");
        assert_eq!(
            problems(&[sheets.read()], &demands()),
            [
                "programmes/toefl-itp/journey.json: /screens/0/statements/0: names TF, which the documents of the format sheet do not hold",
                "programmes/toefl-itp/format.json: /documents/OLD: no value or statement names the document",
            ]
        );
    }

    #[test]
    fn a_placeholder_needs_no_citation_and_names_what_was_looked_through_for_its_value() {
        // programmes/coverage#Placeholder of a scaled score table
        // programmes/coverage#Placeholder that was looked for nowhere
        let problems_of = |sought: Value| {
            let mut sheets = programme();
            sheets.format["documents"]["RR"] = sheets.format["documents"]["HB"].clone();
            let placeholder = json!({ "reason": "ETS keeps its table.", "sought": sought });
            sheets.format["total"] =
                json!({ "rule": "sum", "maximum": 677, "placeholder": placeholder });
            problems(&[sheets.read()], &demands())
        };
        let unnamed = "programmes/toefl-itp/format.json: /documents/RR: no value or statement names the document";
        assert_eq!(problems_of(json!(["HB", "RR"])), Vec::<String>::new());
        assert_eq!(
            problems_of(json!([])),
            [
                "programmes/toefl-itp/format.json: /total: is a placeholder, and names no document that was looked through for its value",
                unnamed,
            ]
        );
        assert_eq!(
            problems_of(json!(["TS"])),
            [
                "programmes/toefl-itp/format.json: /total: names TS, which the documents of the format sheet do not hold",
                unnamed,
            ]
        );
    }

    #[test]
    fn a_question_on_the_day_that_a_journey_leaves_open_is_named() {
        // programmes/coverage#Calculator of which the owner says nothing
        // programmes/coverage#Question on the day left open
        const JOURNEY: &str = "programmes/toefl-itp/journey.json: /day";
        let refusal = |sheets: &Sheets| sheets.programme().expect_err("refused").to_string();
        let mut sheets = programme();
        let statement = sheets.journey["screens"][0]["statements"][0].clone();
        sheets.journey["day"]["lateness"] = statement;
        assert_eq!(problems(&[sheets.read()], &demands()), Vec::<String>::new());
        sheets.journey["day"]["calculator"] = json!({ "unsaid": ["TS"] });
        assert_eq!(
            problems(&[sheets.read()], &demands()),
            [format!(
                "{JOURNEY}/calculator: names TS, which the documents of the format sheet do not hold"
            )]
        );
        sheets.journey["day"]["calculator"] = json!({ "unsaid": [] });
        assert_eq!(
            refusal(&sheets),
            format!(
                "{JOURNEY}/calculator: a statement that cites the owner, or the documents in which it is `unsaid`"
            )
        );
        let day = sheets.journey["day"].as_object_mut().expect("the day");
        day.remove("calculator");
        assert_eq!(
            refusal(&sheets),
            format!("{JOURNEY}: missing field `calculator`")
        );
        let journey = sheets.journey.as_object_mut().expect("the journey");
        journey.remove("day");
        assert_eq!(
            refusal(&sheets),
            "programmes/toefl-itp/journey.json: missing field `day`"
        );
    }

    #[test]
    fn a_format_sheet_that_does_not_say_what_differs_from_the_real_test_is_refused() {
        // programmes/coverage#Nothing said of what differs
        let mut sheets = programme();
        let format = sheets.format.as_object_mut().expect("the format");
        format.remove("differs");
        assert_eq!(
            sheets.programme().expect_err("refused").to_string(),
            "programmes/toefl-itp/format.json: missing field `differs`"
        );
    }

    #[test]
    fn a_demand_that_the_sheets_or_the_list_alone_name_is_named() {
        // programmes/coverage#Sheet names an unknown demand
        // programmes/coverage#Demand no sheet names
        let mut sheets = programme();
        sheets.format["parts"][0]["timeLimit"]["demands"] = json!(["time-limit-of-a-section"]);
        let mut demands = demands();
        demands.insert(
            "volume-control".to_owned(),
            demand(json!({ "statement": "The candidate sets the volume." })),
        );
        assert_eq!(
            problems(&[sheets.read()], &demands),
            [
                "programmes/toefl-itp/format.json: /parts/0/timeLimit: names the demand time-limit-of-a-section, which programmes/demands.json does not hold",
                "programmes/demands.json: /volume-control: no sheet names the demand",
            ]
        );
    }

    #[test]
    fn a_practice_demand_needs_no_sheet_and_no_sheet_names_it() {
        // programmes/coverage#Practice demand
        let mut demands = demands();
        demands.insert(
            "start-without-invigilator".to_owned(),
            demand(json!({ "statement": "A candidate starts alone.", "source": "practice" })),
        );
        let mut sheets = programme();
        assert_eq!(problems(&[sheets.read()], &demands), Vec::<String>::new());
        sheets.format["total"]["demands"] = json!(["start-without-invigilator"]);
        assert_eq!(
            problems(&[sheets.read()], &demands),
            [
                "programmes/toefl-itp/format.json: /total: names the demand start-without-invigilator, which is a practice demand"
            ]
        );
    }

    #[test]
    fn an_exception_without_its_reason_is_named() {
        // programmes/coverage#Exception without a reason
        let mut demands = demands();
        let heard = demands.get_mut("recording-plays-once-by-itself");
        heard.expect("the demand").exception = Some("It plays twice.".to_owned());
        assert_eq!(
            problems(&[programme().read()], &demands),
            [
                "programmes/demands.json: /recording-plays-once-by-itself: an exception and its reason stand together"
            ]
        );
    }
}
