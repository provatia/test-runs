//! The check of fixtures against the JSON Schema of their format.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::Path;

use jsonschema::Validator;
use serde_json::Value;

use super::Fixture;
use crate::Result;

/// The file of the definitions the fixture formats share.
const DEFINITIONS_SCHEMA: &str = "fixture-definitions.schema.json";

/// The URI under which the shared definitions are registered.
const DEFINITIONS_URI: &str = "json-schema:///fixture-definitions.schema.json";

/// The JSON Schema of a fixture format.
struct Format {
    validator: Validator,
}

impl Format {
    /// The format whose JSON Schema is `schema`, which may refer to the
    /// definitions of `definitions`, the schema
    /// `fixture-definitions.schema.json` beside it, by a reference relative to
    /// its own location.
    fn new(schema: &str, definitions: &str) -> Result<Self> {
        let schema: Value = serde_json::from_str(schema)?;
        let definitions: Value = serde_json::from_str(definitions)?;
        // A schema without an `$id` has the base URI `json-schema:///`, so a
        // relative reference to `fixture-definitions.schema.json` resolves to
        // this URI.
        let registry = jsonschema::Registry::new()
            .add(DEFINITIONS_URI, &definitions)?
            .prepare()?;
        let validator = jsonschema::options()
            .with_registry(&registry)
            .build(&schema)
            .map_err(|error| error.to_string())?;
        Ok(Self { validator })
    }

    /// Each way a fixture departs from the format, as the location in the
    /// fixture followed by the reason.
    fn violations(&self, document: &Value) -> Vec<String> {
        self.validator
            .iter_errors(document)
            .map(|error| {
                let location = error.instance_path().to_string();
                let location = if location.is_empty() { "/" } else { &location };
                format!("{location}: {error}")
            })
            .collect()
    }
}

/// Checks each of `fixtures` against the schema of its kind, which is the
/// first component of its identifier: a `runtime/...` fixture against
/// `<schemas>/runtime-fixture.schema.json`. Returns each violation found,
/// as the fixture's identifier followed by the violation.
pub(crate) fn check(fixtures: &[Fixture], schemas: &Path) -> Result<Vec<String>> {
    let definitions = crate::read(&schemas.join(DEFINITIONS_SCHEMA))?;
    let mut formats: HashMap<String, Format> = HashMap::new();
    let mut problems = Vec::new();
    for fixture in fixtures {
        let kind = fixture.id.kind();
        let format = match formats.entry(kind.to_owned()) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let schema = crate::read(&schemas.join(format!("{kind}-fixture.schema.json")))?;
                entry.insert(Format::new(&schema, &definitions)?)
            }
        };
        problems.extend(
            format
                .violations(&fixture.document)
                .into_iter()
                .map(|violation| format!("{}: {violation}", fixture.id)),
        );
    }
    Ok(problems)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_material::Scratch;
    use crate::{fixtures, test_material};

    const RUNTIME_SCHEMA: &str =
        include_str!("../../../../conformance/schemas/runtime-fixture.schema.json");
    const DEFINITIONS: &str =
        include_str!("../../../../conformance/schemas/fixture-definitions.schema.json");

    fn runtime_format() -> Format {
        Format::new(RUNTIME_SCHEMA, DEFINITIONS).expect("the schema compiles")
    }

    /// The location of each violation in the fixture.
    fn locations(violations: &[String]) -> Vec<&str> {
        violations
            .iter()
            .map(|violation| {
                violation
                    .split_once(": ")
                    .map_or("", |(location, _)| location)
            })
            .collect()
    }

    /// The problems of a conformance directory whose runtime fixtures are
    /// `documents`, by name.
    fn checked(documents: &[(&str, Value)]) -> Vec<String> {
        let root = Scratch::new();
        for (name, document) in documents {
            root.write(
                &format!("fixtures/runtime/{name}/fixture.json"),
                &document.to_string(),
            );
        }
        root.write("schemas/runtime-fixture.schema.json", RUNTIME_SCHEMA);
        root.write(&format!("schemas/{DEFINITIONS_SCHEMA}"), DEFINITIONS);
        check(
            &fixtures::discover(&root.path().join("fixtures")).expect("the fixtures are found"),
            &root.path().join("schemas"),
        )
        .expect("the schemas compile")
    }

    #[test]
    fn the_sample_fixture_matches_the_format() {
        assert_eq!(
            runtime_format().violations(&test_material::example()),
            Vec::<String>::new()
        );
    }

    /// qti/conformance-suite#Fixture without a citation
    #[test]
    fn a_fixture_without_a_document_and_a_section_is_named() {
        let mut without_sources = test_material::example();
        without_sources
            .as_object_mut()
            .expect("the fixture is an object")
            .remove("sources");
        let mut empty = test_material::example();
        empty["sources"] = serde_json::json!([]);
        let mut blank = test_material::example();
        blank["sources"] =
            serde_json::json!([{ "document": "QTI 3 Beginner's Guide", "section": " " }]);
        let mut unnamed = test_material::example();
        unnamed["sources"] = serde_json::json!([{ "section": "2" }]);
        let problems = checked(&[
            ("without-sources", without_sources),
            ("empty", empty),
            ("blank", blank),
            ("unnamed", unnamed),
        ]);
        let named: Vec<&str> = problems
            .iter()
            .map(|problem| problem.split_once(": /").map_or("", |(fixture, _)| fixture))
            .collect();
        assert_eq!(
            named,
            [
                "runtime/blank",
                "runtime/empty",
                "runtime/unnamed",
                "runtime/without-sources"
            ],
            "{problems:?}"
        );
    }

    #[test]
    fn malformed_steps_are_located() {
        let format = runtime_format();
        let mut fixture = test_material::example();
        fixture["steps"][0]["at"] = "yesterday".into();
        assert_eq!(locations(&format.violations(&fixture)), ["/steps/0/at"]);

        let mut fixture = test_material::example();
        fixture["steps"][1]["input"] = serde_json::json!({ "type": "respond" });
        assert_eq!(locations(&format.violations(&fixture)), ["/steps/1/input"]);

        let mut fixture = test_material::example();
        fixture["steps"][0]["input"] = serde_json::json!({ "type": "jump" });
        assert_eq!(
            locations(&format.violations(&fixture)),
            ["/steps/0/input/type"]
        );
    }

    #[test]
    fn a_fixture_whose_session_is_rejected_has_no_steps_and_reports_nothing() {
        let format = runtime_format();
        let mut fixture = test_material::example();
        fixture["session"]["expect"] = serde_json::json!({ "rejected": true });
        fixture["steps"] = serde_json::json!([]);
        assert_eq!(format.violations(&fixture), Vec::<String>::new());

        let mut with_steps = fixture.clone();
        with_steps["steps"] = test_material::example()["steps"].clone();
        assert_eq!(locations(&format.violations(&with_steps)), ["/steps"]);

        let mut with_report = fixture.clone();
        with_report["session"]["expect"]["item"] = serde_json::json!({ "state": "initial" });
        assert_eq!(
            locations(&format.violations(&with_report)),
            ["/session/expect/item"]
        );

        let mut accepted = test_material::example();
        accepted["steps"] = serde_json::json!([]);
        assert_eq!(locations(&format.violations(&accepted)), ["/steps"]);
    }

    #[test]
    fn values_follow_the_json_binding() {
        let format = runtime_format();
        let mut fixture = test_material::example();
        fixture["steps"][1]["input"]["responses"]["RESPONSE"] =
            serde_json::json!({ "base": { "identifier": "ChoiceA" } });
        assert_eq!(format.violations(&fixture), Vec::<String>::new());
        fixture["steps"][1]["input"]["responses"]["RESPONSE"] = serde_json::json!({ "record": [
            { "name": "distance", "base": { "float": "-INF" } },
            { "name": "time", "base": { "duration": "INF" } },
        ] });
        assert_eq!(format.violations(&fixture), Vec::<String>::new());
        fixture["steps"][1]["input"]["responses"]["RESPONSE"] = serde_json::json!("ChoiceA");
        assert_eq!(
            locations(&format.violations(&fixture)),
            ["/steps/1/input/responses/RESPONSE"]
        );
    }

    #[test]
    fn matchers_cannot_be_combined_with_a_captured_value() {
        let format = runtime_format();
        let mut fixture = test_material::example();
        fixture["session"]["expect"]["item"]["order"]["RESPONSE"] =
            serde_json::json!({ "$captured": "order", "$permutationOf": ["A", "B"] });
        assert_eq!(
            locations(&format.violations(&fixture)),
            ["/session/expect/item/order/RESPONSE"]
        );
    }

    #[test]
    fn check_reports_each_malformed_fixture_by_identifier() {
        let problems = checked(&[
            ("valid", test_material::example()),
            ("malformed", serde_json::json!({})),
        ]);
        // One violation for each of the five required members.
        assert_eq!(problems.len(), 5, "{problems:?}");
        assert!(
            problems
                .iter()
                .all(|problem| problem.starts_with("runtime/malformed: /: ")),
            "{problems:?}"
        );
    }
}
