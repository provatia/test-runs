//! The check of the rendering fixtures against the JSON Schema of their
//! format. What a runtime or a package fixture holds beyond its format fails
//! the test that runs it.

use std::path::Path;

use super::Fixture;
use crate::Result;

/// Each way a rendering fixture of `fixtures` violates the JSON Schema at
/// `schema`, with the place in the fixture.
pub(crate) fn problems(fixtures: &[Fixture], schema: &Path) -> Result<Vec<String>> {
    let schema = crate::read_json(schema)?;
    let format = jsonschema::validator_for(&schema).map_err(|error| error.to_string())?;
    let rendering = fixtures.iter().filter(|it| it.id.kind() == "rendering");
    let problems = rendering.flat_map(|fixture| {
        format
            .iter_errors(&fixture.document)
            .map(|error| format!("{}: {}: {error}", fixture.id, error.instance_path()))
    });
    Ok(problems.collect())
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
}
