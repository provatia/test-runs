//! The check of the format of the fixtures: of a rendering fixture against its
//! JSON Schema, and of what a runtime or a package fixture says of itself.
//! What runs the fixture reads the rest of it.

use std::path::Path;

use serde::Deserialize;
use serde::de::IgnoredAny;

use super::Fixture;
use crate::Result;

/// The members of a runtime or a package fixture.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(dead_code, reason = "to read them is the check")]
struct Members {
    title: String,
    sources: Vec<Source>,
    #[serde(default)]
    features: Vec<String>,
    #[serde(default)]
    interpretations: Vec<String>,
    #[serde(default)]
    scenarios: Vec<String>,
    session: Option<IgnoredAny>,
    steps: Option<IgnoredAny>,
    expect: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(dead_code, reason = "to read them is the check")]
struct Source {
    document: String,
    section: String,
    quote: Option<String>,
}

/// Each way a rendering fixture of `fixtures` violates the JSON Schema at
/// `schema`, with the place in the fixture, and the first member of each other
/// fixture that is missing, misspelt, or of another type.
pub(crate) fn problems(fixtures: &[Fixture], schema: &Path) -> Result<Vec<String>> {
    let schema = crate::read_json(schema)?;
    let format = jsonschema::validator_for(&schema).map_err(|error| error.to_string())?;
    let (rendering, others): (Vec<_>, Vec<_>) =
        (fixtures.iter()).partition(|it| it.id.kind() == "rendering");
    let problems = rendering.into_iter().flat_map(|fixture| {
        format
            .iter_errors(&fixture.document)
            .map(|error| format!("{}: {}: {error}", fixture.id, error.instance_path()))
    });
    let unread = others.into_iter().filter_map(|fixture| {
        let error = Members::deserialize(&fixture.document).err()?;
        Some(format!("{}: {error}", fixture.id))
    });
    Ok(problems.chain(unread).collect())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::fixtures::FixtureId;

    #[test]
    fn a_misspelt_observation_of_a_rendering_fixture_is_named() {
        let fixture = |id: &str, observation: &str| Fixture {
            id: FixtureId::new(id),
            directory: "unused".into(),
            document: json!({
                "title": "A word is highlighted",
                "sources": [],
                "subject": { "item": "item.xml" },
                "expect": { "shown": [{ "text": "moon", observation: "yellow" }] },
            }),
        };
        let schema = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../conformance/schemas/rendering-fixture.schema.json");
        let fixtures = [
            fixture("rendering/highlight", "highlight"),
            fixture("rendering/misspelt", "hilight"),
        ];
        let problems = problems(&fixtures, &schema).expect("the schema compiles");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].starts_with("rendering/misspelt: /expect/shown/0: "));
    }

    #[test]
    fn a_missing_or_misspelt_member_of_another_fixture_is_named() {
        let source = json!({ "document": "A", "section": "1", "quote": "a word" });
        let whole = json!({ "title": "A", "sources": [source], "features": ["P-4"], "expect": {} });
        let without = |member: &str, misspelt: Option<&str>| {
            let mut document = whole.clone();
            let object = match member {
                "quote" => &mut document["sources"][0],
                _ => &mut document,
            };
            let object = object.as_object_mut().expect("an object");
            let value = object.remove(member).expect("the member");
            object.extend(misspelt.map(|name| (name.to_owned(), value)));
            document
        };
        let named = |document| {
            let fixture = Fixture {
                id: FixtureId::new("package/moon"),
                directory: "unused".into(),
                document,
            };
            let schema = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../conformance/schemas/rendering-fixture.schema.json");
            problems(&[fixture], &schema)
                .expect("the schema compiles")
                .concat()
        };
        assert_eq!(named(whole.clone()), "");
        for (document, problem) in [
            (without("title", None), "missing field `title`"),
            (without("sources", None), "missing field `sources`"),
            (
                without("features", Some("featurs")),
                "unknown field `featurs`",
            ),
            (without("quote", Some("quot")), "unknown field `quot`"),
        ] {
            let named = named(document);
            assert!(
                named.starts_with(&format!("package/moon: {problem}")),
                "{named}"
            );
        }
    }
}
