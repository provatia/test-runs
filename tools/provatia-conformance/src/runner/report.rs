//! The conformance report: the verdict on each fixture of a run, and the
//! results by feature identifier of the QTI 3 Conformance Certification
//! Guide and by the guide's levels.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::Result;
use crate::certification::{Identifier, Requirement};
use crate::fixtures::{Fixture, FixtureId};

/// The verdict on one fixture.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The implementation did what the fixture expects.
    Passed,
    /// The adapter does not run the fixture, for the reason given.
    Pending(String),
    /// The implementation departed from the fixture, as described.
    Failed(String),
}

/// A fixture of a run, with the identifiers of Appendix A it carries; the
/// `check` command reports any other it lists.
#[derive(Debug)]
pub(crate) struct FixtureVerdict {
    pub(crate) id: FixtureId,
    pub(crate) features: Vec<Identifier>,
    pub(crate) verdict: Verdict,
}

impl FixtureVerdict {
    pub(crate) fn new(fixture: &Fixture, verdict: Verdict) -> Self {
        Self {
            id: fixture.id.clone(),
            features: identifiers(fixture),
            verdict,
        }
    }
}

/// The identifiers of Appendix A `fixture` carries, in its order.
fn identifiers(fixture: &Fixture) -> Vec<Identifier> {
    fixture
        .features()
        .iter()
        .filter_map(|token| Identifier::parse(token))
        .collect()
}

/// The results of a run.
pub(crate) struct Report {
    /// The verdicts, in the order the fixtures ran.
    pub(crate) verdicts: Vec<FixtureVerdict>,
    /// The kinds of the fixtures of the whole suite that carry each
    /// identifier.
    kinds: BTreeMap<Identifier, BTreeSet<String>>,
}

impl Report {
    /// The report of `verdicts`, on some of the fixtures of `suite`.
    pub(crate) fn new(suite: &[Fixture], verdicts: Vec<FixtureVerdict>) -> Self {
        let mut kinds: BTreeMap<Identifier, BTreeSet<String>> = BTreeMap::new();
        for fixture in suite {
            for identifier in identifiers(fixture) {
                kinds
                    .entry(identifier)
                    .or_default()
                    .insert(fixture.id.kind().to_owned());
            }
        }
        Self { verdicts, kinds }
    }

    /// The report of a player from `verdicts`, the verdicts its driver gave
    /// the rendering fixtures among `fixtures`: a line for each, in the form
    /// the report writes a fixture passed or failed, in any order. The report
    /// lists them in the order of `fixtures`. An error names a line that is no
    /// verdict or names no rendering fixture, a fixture given two verdicts, or
    /// a rendering fixture given none.
    pub(crate) fn of_rendering(fixtures: &[Fixture], verdicts: &str) -> Result<Self> {
        let mut given = BTreeMap::new();
        for line in verdicts.lines() {
            let (id, verdict) =
                parse_verdict(line).ok_or_else(|| format!("not a verdict: {line}"))?;
            if given.insert(id, verdict).is_some() {
                return Err(format!("two verdicts on {id}").into());
            }
        }
        let mut results = Vec::with_capacity(given.len());
        for fixture in fixtures
            .iter()
            .filter(|fixture| fixture.id.kind() == "rendering")
        {
            let verdict = given
                .remove(fixture.id.as_str())
                .ok_or_else(|| format!("no verdict on {}", fixture.id))?;
            results.push(FixtureVerdict::new(fixture, verdict));
        }
        match given.into_keys().next() {
            Some(id) => Err(format!("a verdict on {id}, which is no rendering fixture").into()),
            None => Ok(Self::new(fixtures, results)),
        }
    }

    pub(crate) fn passes(&self) -> bool {
        !self
            .verdicts
            .iter()
            .any(|fixture| matches!(fixture.verdict, Verdict::Failed(_)))
    }

    /// The counts of the fixtures that `includes` selects.
    fn tally(&self, includes: impl Fn(&FixtureVerdict) -> bool) -> Tally {
        let mut tally = Tally::default();
        for fixture in self.verdicts.iter().filter(|fixture| includes(fixture)) {
            match fixture.verdict {
                Verdict::Passed => tally.passed += 1,
                Verdict::Pending(_) => tally.pending += 1,
                Verdict::Failed(_) => tally.failed += 1,
            }
        }
        tally
    }
}

impl fmt::Display for Report {
    /// Writes a line for each fixture and the totals, then the counts of each
    /// level of the guide and of each identifier of its Appendix A, grouped
    /// by what the guide requires of the feature. An identifier that no
    /// fixture of the run carries has the kinds of those that do in place of
    /// the counts.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for fixture in &self.verdicts {
            match &fixture.verdict {
                Verdict::Passed => writeln!(f, "{}: passed", fixture.id)?,
                Verdict::Pending(reason) => writeln!(f, "{}: pending: {reason}", fixture.id)?,
                Verdict::Failed(reason) => writeln!(f, "{}: failed: {reason}", fixture.id)?,
            }
        }
        writeln!(f, "{}", self.tally(|_| true))?;
        for (level, line) in [
            (Requirement::Basic, "Basic level"),
            (Requirement::Advanced, "Advanced level beyond Basic"),
        ] {
            let tally = self.tally(|fixture| level_of(&fixture.features) == Some(level));
            writeln!(f, "{line}: {tally}")?;
        }
        for requirement in Requirement::ALL {
            for identifier in Identifier::all().filter(|listed| listed.requirement() == requirement)
            {
                let tally = self.tally(|fixture| fixture.features.contains(&identifier));
                write!(f, "{identifier}, {requirement}: ")?;
                match self.kinds.get(&identifier) {
                    _ if tally != Tally::default() => writeln!(f, "{tally}")?,
                    Some(kinds) => {
                        let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
                        writeln!(f, "see the {} fixtures", kinds.join(" and "))?;
                    }
                    None => writeln!(f, "no fixture")?,
                }
            }
        }
        Ok(())
    }
}

/// How many fixtures passed, were pending, and failed.
#[derive(Debug, Default, PartialEq, Eq)]
struct Tally {
    passed: usize,
    pending: usize,
    failed: usize,
}

impl fmt::Display for Tally {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "passed: {}; pending: {}; failed: {}",
            self.passed, self.pending, self.failed
        )
    }
}

/// The fixture and the verdict `line` gives, written as the report writes a
/// rendering fixture's verdict, passed or failed, or `None` when it is not.
fn parse_verdict(line: &str) -> Option<(&str, Verdict)> {
    let (id, verdict) = line.split_once(": ")?;
    let verdict = match verdict.split_once(": ") {
        None if verdict == "passed" => Verdict::Passed,
        Some(("failed", reason)) => Verdict::Failed(reason.to_owned()),
        _ => return None,
    };
    Some((id, verdict))
}

/// The level at which a fixture carrying `features` counts, as
/// interpretation INT-058 reads the guide: the Basic level when the guide
/// requires each of them at the Basic level, the Advanced level when it
/// requires each at the Advanced level and not all at the Basic, and none
/// when one is required at neither level or when the fixture carries none.
fn level_of(features: &[Identifier]) -> Option<Requirement> {
    let mut level = None;
    for feature in features {
        match feature.requirement() {
            Requirement::Basic => level = level.or(Some(Requirement::Basic)),
            Requirement::Advanced => level = Some(Requirement::Advanced),
            Requirement::ElevatedAccessibility | Requirement::Elective => return None,
        }
    }
    level
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// The identifier `text` of Appendix A.
    fn identifier(text: &str) -> Identifier {
        Identifier::parse(text).expect("Appendix A lists the identifier")
    }

    /// A fixture of identifier `id` carrying `features`, judged `verdict`.
    fn judged(id: &str, features: &[&str], verdict: Verdict) -> FixtureVerdict {
        FixtureVerdict {
            id: FixtureId::new(id),
            features: features
                .iter()
                .map(|&feature| identifier(feature))
                .collect(),
            verdict,
        }
    }

    /// The fixture of identifier `id` carrying `features`.
    fn fixture(id: &str, features: &[&str]) -> Fixture {
        Fixture {
            id: FixtureId::new(id),
            directory: PathBuf::new(),
            document: serde_json::json!({ "features": features }),
        }
    }

    fn failed() -> Verdict {
        Verdict::Failed(
            "step 0: item.state: expected \"closed\", reported \"interacting\"".to_owned(),
        )
    }

    /// Whether `report` writes `line` as one of its lines.
    fn writes(report: &Report, line: &str) -> bool {
        report.to_string().lines().any(|written| written == line)
    }

    /// qti/conformance-suite#Report by identifier
    #[test]
    fn the_report_counts_the_fixtures_of_each_identifier() {
        let report = Report::new(
            &[],
            vec![
                judged("runtime/orbit/one", &["Q-2"], Verdict::Passed),
                judged("runtime/orbit/two", &["Q-2", "I-9b"], Verdict::Passed),
                judged("runtime/orbit/three", &["Q-2"], failed()),
            ],
        );
        assert!(writes(
            &report,
            "Q-2, Basic: passed: 2; pending: 0; failed: 1"
        ));
        assert!(writes(
            &report,
            "I-9b, Basic: passed: 1; pending: 0; failed: 0"
        ));
    }

    /// The test of interpretation INT-058 of the conformance suite.
    /// qti/conformance-suite#Feature of another kind of fixture
    #[test]
    fn the_report_lists_every_identifier_of_appendix_a() {
        let report = Report::new(
            &[
                fixture("runtime/orbit/one", &["Q-2"]),
                fixture("package/orbit/two", &["Q-2", "P-1"]),
                fixture("rendering/orbit/three", &["P-1"]),
            ],
            vec![judged("runtime/orbit/one", &["Q-2"], Verdict::Passed)],
        );
        let written = report.to_string();
        let listed: Vec<&str> = written
            .lines()
            .filter_map(|line| line.split_once(", ").map(|(identifier, _)| identifier))
            .collect();
        let expected: Vec<String> = Requirement::ALL
            .iter()
            .flat_map(|requirement| {
                Identifier::all()
                    .filter(move |listed| listed.requirement() == *requirement)
                    .map(|identifier| identifier.to_string())
            })
            .collect();
        assert_eq!(listed, expected);
        assert!(writes(
            &report,
            "Q-2, Basic: passed: 1; pending: 0; failed: 0"
        ));
        assert!(writes(
            &report,
            "P-1, Basic: see the package and rendering fixtures"
        ));
        assert!(writes(&report, "P-13, elective: no fixture"));
    }

    /// The test of interpretation INT-058 of the conformance suite.
    /// qti/conformance-suite#Report by level
    #[test]
    fn the_report_counts_each_fixture_at_the_lowest_level_that_requires_its_features() {
        let report = Report::new(
            &[],
            vec![
                judged("runtime/orbit/basic-one", &["Q-2"], Verdict::Passed),
                judged(
                    "runtime/orbit/basic-two",
                    &["Q-20", "I-9b"],
                    Verdict::Passed,
                ),
                judged(
                    "runtime/orbit/basic-three",
                    &["T-4", "T-7"],
                    Verdict::Passed,
                ),
                judged("runtime/orbit/basic-four", &["Q-5"], Verdict::Passed),
                judged("runtime/orbit/advanced-one", &["Q-13"], Verdict::Passed),
                judged(
                    "runtime/orbit/advanced-two",
                    &["Q-2", "T-5"],
                    Verdict::Passed,
                ),
                judged("runtime/orbit/advanced-three", &["S-1"], Verdict::Passed),
                judged("runtime/orbit/advanced-four", &["I-9a"], failed()),
                judged("runtime/orbit/elective-one", &["Q-19"], Verdict::Passed),
                judged(
                    "runtime/orbit/elective-two",
                    &["Q-19", "Q-2"],
                    Verdict::Passed,
                ),
            ],
        );
        assert!(writes(
            &report,
            "Basic level: passed: 4; pending: 0; failed: 0"
        ));
        assert!(writes(
            &report,
            "Advanced level beyond Basic: passed: 3; pending: 0; failed: 1"
        ));
        assert!(writes(
            &report,
            "Q-19, elective: passed: 2; pending: 0; failed: 0"
        ));
    }

    /// The test of interpretation INT-058 of the conformance suite.
    #[test]
    fn a_fixture_without_an_identifier_counts_at_no_level() {
        assert_eq!(level_of(&[]), None);
        assert_eq!(level_of(&[identifier("A-6"), identifier("Q-2")]), None);
    }

    #[test]
    fn a_players_verdicts_are_reported_in_the_order_of_the_fixtures_with_their_features() {
        let fixtures = [
            fixture("rendering/orbit/one", &["I-14"]),
            fixture("rendering/orbit/two", &["I-14", "A-5"]),
            fixture("runtime/orbit/three", &["I-14"]),
        ];
        let report = Report::of_rendering(
            &fixtures,
            "rendering/orbit/two: failed: shown: expected true\nrendering/orbit/one: passed\n",
        )
        .expect("each rendering fixture has one verdict");
        let written = report.to_string();
        assert_eq!(
            written.lines().take(3).collect::<Vec<_>>(),
            [
                "rendering/orbit/one: passed",
                "rendering/orbit/two: failed: shown: expected true",
                "passed: 1; pending: 0; failed: 1",
            ]
        );
        assert!(writes(
            &report,
            "I-14, Advanced: passed: 1; pending: 0; failed: 1"
        ));
        assert!(writes(
            &report,
            "A-5, elective: passed: 0; pending: 0; failed: 1"
        ));
        assert!(!report.passes());
    }

    #[test]
    fn verdicts_that_do_not_match_the_rendering_fixtures_are_refused() {
        let fixtures = [fixture("rendering/orbit/one", &[])];
        for (verdicts, error) in [
            (
                "rendering/orbit/one: shown\n",
                "not a verdict: rendering/orbit/one: shown",
            ),
            (
                "rendering/orbit/one: pending: skipped\n",
                "not a verdict: rendering/orbit/one: pending: skipped",
            ),
            (
                "rendering/orbit/one: passed\nrendering/orbit/one: passed\n",
                "two verdicts on rendering/orbit/one",
            ),
            ("", "no verdict on rendering/orbit/one"),
            (
                "rendering/orbit/one: passed\nrendering/orbit/two: passed\n",
                "a verdict on rendering/orbit/two, which is no rendering fixture",
            ),
        ] {
            let refused = Report::of_rendering(&fixtures, verdicts)
                .err()
                .expect("the verdicts are refused");
            assert_eq!(refused.to_string(), error);
        }
    }
}
