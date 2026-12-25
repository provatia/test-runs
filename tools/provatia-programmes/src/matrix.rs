//! The coverage matrix: written from the sheets, the list of demands, and the
//! verdicts, and the check that the committed one is the one written.

use serde_json::Value;

use crate::authoring::{self, Authoring};
use crate::sheets::{PRACTICE, Programme};
use crate::verdicts::PRACTICE_PROGRAMME;

/// The coverage matrix, in the directory of the testing programmes.
pub(crate) const MATRIX: &str = "coverage-matrix.md";

/// The cell of a demand that a programme makes and no verdict judges.
const NO_RUN: &str = "no run";

/// The coverage matrix of `programmes` and `demands`, with what staff write
/// themselves of the reference simulations, `authoring`, and the section
/// `templates` on what the test templates leave out.
pub(crate) fn matrix(
    programmes: &[Programme],
    demands: &Value,
    authoring: &[Authoring],
    templates: Vec<String>,
) -> String {
    let empty = serde_json::Map::new();
    let coverage = Coverage {
        programmes,
        demands: demands.as_object().unwrap_or(&empty),
        practice: programmes
            .iter()
            .find(|programme| programme.name == PRACTICE_PROGRAMME),
    };
    let mut lines = vec![
        "# Coverage matrix".to_owned(),
        String::new(),
        "Which demands of each testing programme, and which practice demands, Provatia meets, and what staff write themselves of each reference simulation. `cargo run --package provatia-programmes -- write` writes it from the sheets, `demands.json`, the verdicts, and `templates.json`, which [the README](README.md) describes.".to_owned(),
    ];
    lines.extend(coverage.programmes());
    lines.extend(coverage.verdicts());
    lines.extend(coverage.outside());
    lines.extend(coverage.exceptions());
    lines.extend(authoring::section(authoring));
    lines.extend(templates);
    lines.extend(coverage.left_out());
    lines.extend(coverage.placeholders());
    lines
        .iter()
        .flat_map(|line| [line.as_str(), "\n"])
        .collect()
}

/// What the matrix is written from.
struct Coverage<'a> {
    programmes: &'a [Programme],
    demands: &'a serde_json::Map<String, Value>,
    /// The programme whose verdicts judge the practice demands.
    practice: Option<&'a Programme>,
}

impl Coverage<'_> {
    /// The verdict of `programme` on `demand`, or that it has none.
    fn verdict(programme: Option<&Programme>, demand: &str) -> String {
        programme
            .and_then(|programme| programme.verdicts[demand]["verdict"].as_str())
            .unwrap_or(NO_RUN)
            .to_owned()
    }

    /// Whether `demand` is outside a simulation; a demand that the list
    /// lacks, which the check names, is not.
    fn is_outside(&self, demand: &str) -> bool {
        self.demands
            .get(demand)
            .is_some_and(|entry| entry["outside"].is_string())
    }

    /// Which programmes are simulated, the demands of each not met, and
    /// whether every practice demand is.
    fn programmes(&self) -> Vec<String> {
        let mut lines = vec![
            String::new(),
            "## Testing programmes".to_owned(),
            String::new(),
            "| Testing programme | Simulated | Demands not met |".to_owned(),
            "|---|---|---|".to_owned(),
        ];
        for programme in self.programmes {
            let not_met: Vec<String> = programme
                .demands()
                .into_iter()
                .filter(|demand| !self.is_outside(demand))
                .filter(|demand| Self::verdict(Some(programme), demand) != "met")
                .map(|demand| format!("`{demand}`"))
                .collect();
            lines.push(row(&[
                programme.title().to_owned(),
                (if not_met.is_empty() { "yes" } else { "no" }).to_owned(),
                if not_met.is_empty() {
                    "—".to_owned()
                } else {
                    not_met.join(", ")
                },
            ]));
        }
        let mut practice_demands = self
            .demands
            .iter()
            .filter(|(_, entry)| entry["source"] == PRACTICE)
            .peekable();
        let summary = if practice_demands.peek().is_none() {
            "The list of demands holds no practice demand.".to_owned()
        } else if practice_demands.all(|(demand, _)| Self::verdict(self.practice, demand) == "met")
        {
            "Every practice demand is met.".to_owned()
        } else {
            "Not every practice demand is met.".to_owned()
        };
        lines.extend([String::new(), summary]);
        lines
    }

    /// A row for each demand but those outside a simulation, with a column
    /// for each programme and one for practice demands.
    fn verdicts(&self) -> Vec<String> {
        let titles: Vec<&str> = self.programmes.iter().map(Programme::title).collect();
        let mut lines = vec![
            String::new(),
            "## Verdicts".to_owned(),
            String::new(),
            format!("| Demand | {} | Practice |", titles.join(" | ")),
            format!("|---|{}---|", "---|".repeat(titles.len())),
        ];
        for (demand, entry) in self
            .demands
            .iter()
            .filter(|(demand, _)| !self.is_outside(demand))
        {
            let mut cells = vec![format!("`{demand}`")];
            // The exception stands beside each verdict, which a reader of
            // one column alone sees (`programmes/coverage` "Demands met with
            // an exception").
            let judged = |programme: Option<&Programme>| match entry["exception"].as_str() {
                Some(exception) => {
                    format!("{}, except: {exception}", Self::verdict(programme, demand))
                }
                None => Self::verdict(programme, demand),
            };
            cells.extend(self.programmes.iter().map(|programme| {
                if programme.demands().contains(demand.as_str()) {
                    judged(Some(programme))
                } else {
                    String::new()
                }
            }));
            cells.push(if entry["source"] == PRACTICE {
                judged(self.practice)
            } else {
                String::new()
            });
            lines.push(row(&cells));
        }
        lines
    }

    /// The demands outside a simulation, with the programmes that make them.
    fn outside(&self) -> Vec<String> {
        let rows: Vec<String> = self
            .demands
            .iter()
            .filter_map(|(demand, entry)| {
                let reason = entry["outside"].as_str()?;
                let makers: Vec<&str> = self
                    .programmes
                    .iter()
                    .filter(|programme| programme.demands().contains(demand.as_str()))
                    .map(Programme::title)
                    .collect();
                Some(row(&[
                    format!("`{demand}`"),
                    makers.join(", "),
                    reason.to_owned(),
                ]))
            })
            .collect();
        table(
            "Outside a simulation",
            "| Demand | Testing programmes | Why |",
            rows,
            "No demand is outside a simulation.",
        )
    }

    /// The demands met with an exception, with its reason.
    fn exceptions(&self) -> Vec<String> {
        let rows: Vec<String> = self
            .demands
            .iter()
            .filter_map(|(demand, entry)| {
                Some(row(&[
                    format!("`{demand}`"),
                    entry["exception"].as_str()?.to_owned(),
                    entry["reason"].as_str().unwrap_or_default().to_owned(),
                ]))
            })
            .collect();
        table(
            "Exceptions",
            "| Demand | Exception | Why |",
            rows,
            "No demand is met with an exception.",
        )
    }

    /// The scores that owners report and no candidate reads.
    fn left_out(&self) -> Vec<String> {
        let rows = self
            .programmes
            .iter()
            .flat_map(|programme| {
                programme.format["reported"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|reported| {
                        Some(row(&[
                            programme.title().to_owned(),
                            reported["score"].as_str()?.to_owned(),
                            reported["leftOut"].as_str()?.to_owned(),
                        ]))
                    })
            })
            .collect();
        table(
            "Scores left out",
            "| Testing programme | Score its owner reports | Why no candidate reads it |",
            rows,
            "Candidates read every score that the owners report.",
        )
    }

    /// The placeholders of each programme. A reason that stands in several
    /// is written with the first, to which the others refer.
    fn placeholders(&self) -> Vec<String> {
        let mut rows = Vec::new();
        let mut written: Vec<(&str, String)> = Vec::new();
        for programme in self.programmes {
            // Values that share a reason, such as the scoring of each
            // section, stand in one row, so that no reason is written twice.
            let mut reasons: Vec<(&str, Vec<String>)> = Vec::new();
            for (location, reason) in programme.placeholders() {
                match reasons.iter_mut().find(|(known, _)| *known == reason) {
                    Some((_, locations)) => locations.push(format!("`{location}`")),
                    None => reasons.push((reason, vec![format!("`{location}`")])),
                }
            }
            for (reason, locations) in reasons {
                let first = written.iter().find(|(known, _)| *known == reason);
                let why = if let Some((_, place)) = first {
                    format!("As {place}")
                } else {
                    let place = format!("{} at {}", programme.title(), locations[0]);
                    written.push((reason, place));
                    reason.to_owned()
                };
                rows.push(row(&[
                    programme.title().to_owned(),
                    locations.join(", "),
                    why,
                ]));
            }
        }
        table(
            "Placeholders",
            "| Testing programme | Values | Why |",
            rows,
            "No format sheet holds a placeholder.",
        )
    }
}

/// The section `title` of a table of `header` and `rows`, or of `none` where
/// there is no row.
pub(crate) fn table(title: &str, header: &str, rows: Vec<String>, none: &str) -> Vec<String> {
    let mut lines = vec![String::new(), format!("## {title}"), String::new()];
    if rows.is_empty() {
        lines.push(none.to_owned());
    } else {
        lines.extend([header.to_owned(), "|---|---|---|".to_owned()]);
        lines.extend(rows);
    }
    lines
}

/// Where `committed`, the matrix at `path`, differs from `written`, the one
/// `write` gives: each cell of the verdicts by its demand and
/// column, and any other line by its number.
pub(crate) fn differences(path: &str, committed: &str, written: &str) -> Vec<String> {
    let committed: Vec<&str> = committed.lines().collect();
    let written: Vec<&str> = written.lines().collect();
    let mut header: Vec<String> = Vec::new();
    let mut differences = Vec::new();
    for index in 0..committed.len().max(written.len()) {
        let (old, new) = (committed.get(index).copied(), written.get(index).copied());
        if written
            .get(index + 1)
            .is_some_and(|next| next.starts_with("|---"))
        {
            header = cells(new.unwrap_or_default());
        }
        if old == new {
            continue;
        }
        let (old_cells, new_cells) = (
            cells(old.unwrap_or_default()),
            cells(new.unwrap_or_default()),
        );
        if old_cells.len() == header.len()
            && new_cells.len() == header.len()
            && old_cells
                .first()
                .is_some_and(|demand| *demand == new_cells[0])
        {
            differences.extend((1..header.len()).filter(|column| old_cells[*column] != new_cells[*column]).map(
                |column| {
                    format!(
                        "{path}: the cell of {} under {} shows \"{}\", and `write` gives \"{}\"",
                        new_cells[0], header[column], old_cells[column], new_cells[column]
                    )
                },
            ));
        } else {
            differences.push(format!(
                "{path}:{}: differs from what `write` gives",
                index + 1
            ));
        }
    }
    differences
}

/// The cells of the table row `line`, trimmed, or none where it is no row.
fn cells(line: &str) -> Vec<String> {
    line.strip_prefix('|')
        .and_then(|line| line.strip_suffix('|'))
        .map_or_else(Vec::new, |line| {
            line.split('|').map(|cell| cell.trim().to_owned()).collect()
        })
}

/// The table row of `cells`, with any `|` in them escaped.
pub(crate) fn row(cells: &[String]) -> String {
    let cells: Vec<String> = cells.iter().map(|cell| cell.replace('|', "\\|")).collect();
    format!("| {} |", cells.join(" | ")).replace("|  |", "| |")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_material::{demands, programme};

    const PATH: &str = "programmes/coverage-matrix.md";

    #[test]
    fn a_programme_with_one_unmet_demand_is_not_simulated_and_its_demand_is_listed() {
        // programmes/coverage#Programme with one unmet demand
        let written = matrix(&[programme()], &demands(), &[], Vec::new());
        assert!(
            written.contains(
                "| TOEFL ITP | no | `recording-plays-once-by-itself` |\n\nThe list of demands holds no practice demand.\n"
            ),
            "{written}"
        );
        assert!(
            written.contains(
                "| Demand | TOEFL ITP | Practice |\n|---|---|---|\n| `recording-plays-once-by-itself` | unmet | |\n| `time-limit-of-a-part` | met | |\n"
            ),
            "{written}"
        );
        let mut programme = programme();
        programme.verdicts["recording-plays-once-by-itself"] =
            json!({ "verdict": "met", "runs": ["recording.json"] });
        assert!(
            matrix(&[programme], &demands(), &[], Vec::new()).contains("| TOEFL ITP | yes | — |"),
            "a programme whose every demand is met is simulated"
        );
    }

    #[test]
    fn the_exception_of_a_demand_stands_beside_each_verdict() {
        // programmes/coverage#Board without the values of attempts in progress
        let mut demands = demands();
        demands["recording-plays-once-by-itself"]["exception"] =
            json!("no value of an attempt in progress");
        demands["recording-plays-once-by-itself"]["reason"] =
            json!("A candidate could learn whether an answer is right.");
        let mut programme = programme();
        programme.verdicts["recording-plays-once-by-itself"] =
            json!({ "verdict": "met", "runs": ["recording.json"] });
        let written = matrix(&[programme], &demands, &[], Vec::new());
        assert!(
            written.contains(
                "| `recording-plays-once-by-itself` | met, except: no value of an attempt in progress | |\n"
            ),
            "{written}"
        );
        assert!(written.contains("| TOEFL ITP | yes | — |"), "{written}");
        assert!(
            written.contains(
                "## Exceptions\n\n| Demand | Exception | Why |\n|---|---|---|\n| `recording-plays-once-by-itself` | no value of an attempt in progress | A candidate could learn whether an answer is right. |\n"
            ),
            "{written}"
        );
    }

    #[test]
    fn a_practice_demand_stands_in_its_column_and_one_outside_apart() {
        // programmes/coverage#Practice demand
        // programmes/coverage#Delivery without a server
        let mut demands = demands();
        demands["start-without-invigilator"] = json!({
            "statement": "A candidate starts without an invigilator.",
            "source": PRACTICE,
        });
        demands["offline-delivery"] = json!({
            "statement": "Answers are given without a connection.",
            "outside": "A simulation is taken online.",
        });
        let mut programme = programme();
        programme.journey["screens"][0]["statements"][0]["demands"] =
            json!(["recording-plays-once-by-itself", "offline-delivery"]);
        programme.verdicts["recording-plays-once-by-itself"] =
            json!({ "verdict": "met", "runs": ["recording.json"] });
        let written = matrix(&[programme], &demands, &[], Vec::new());
        assert!(
            written.contains("| `start-without-invigilator` | | no run |\n"),
            "{written}"
        );
        assert!(
            written.contains("Not every practice demand is met.\n"),
            "{written}"
        );
        assert!(written.contains("| TOEFL ITP | yes | — |"), "{written}");
        assert!(
            written.contains(
                "## Outside a simulation\n\n| Demand | Testing programmes | Why |\n|---|---|---|\n| `offline-delivery` | TOEFL ITP | A simulation is taken online. |\n"
            ),
            "{written}"
        );
        assert_eq!(
            written.matches("`offline-delivery`").count(),
            1,
            "{written}"
        );
    }

    #[test]
    fn a_placeholder_is_listed_under_its_programme_and_its_reason_written_once() {
        // programmes/coverage#Placeholder of a scaled score table
        let mut programme = programme();
        programme.format["total"] = json!({
            "rule": "sum",
            "maximum": 677,
            "placeholder": "ETS does not publish its table of scaled scores",
            "demands": [],
        });
        let reason = json!("ETS does not publish its table of scaled scores");
        for part in 0..2 {
            let maximum = &mut programme.format["parts"][part]["sections"][0]["maximum"];
            maximum["placeholder"] = reason.clone();
            maximum
                .as_object_mut()
                .expect("the maximum is an object")
                .remove("cites");
        }
        let mut another = self::programme();
        another.format["programme"] = json!("TOEIC");
        another.format["total"] = programme.format["total"].clone();
        let written = matrix(&[programme, another], &demands(), &[], Vec::new());
        assert!(
            written.contains(
                "| Testing programme | Values | Why |\n|---|---|---|\n| TOEFL ITP | `/parts/0/sections/0/maximum`, `/parts/1/sections/0/maximum`, `/total` | ETS does not publish its table of scaled scores |\n| TOEIC | `/total` | As TOEFL ITP at `/parts/0/sections/0/maximum` |\n"
            ),
            "{written}"
        );
    }

    #[test]
    fn a_score_the_owner_reports_and_no_candidate_reads_is_listed_with_its_reason() {
        // programmes/coverage#Percentile rank left out
        let mut programme = programme();
        assert!(
            matrix(&[self::programme()], &demands(), &[], Vec::new())
                .contains("Candidates read every score that the owners report.\n")
        );
        programme.format["reported"]
            .as_array_mut()
            .expect("the scores reported")
            .push(json!({
                "score": "The percentile rank",
                "leftOut": "It places a candidate among those of six earlier tests.",
                "cites": [],
                "demands": [],
            }));
        let written = matrix(&[programme], &demands(), &[], Vec::new());
        assert!(
            written.contains(
                "## Scores left out\n\n| Testing programme | Score its owner reports | Why no candidate reads it |\n|---|---|---|\n| TOEFL ITP | The percentile rank | It places a candidate among those of six earlier tests. |\n"
            ),
            "{written}"
        );
    }

    #[test]
    fn a_matrix_not_written_again_is_named_by_its_cell() {
        // programmes/coverage#Matrix not generated again
        let committed = matrix(&[programme()], &demands(), &[], Vec::new());
        let mut programme = programme();
        programme.verdicts["recording-plays-once-by-itself"] =
            json!({ "verdict": "met", "runs": ["recording.json"] });
        let written = matrix(&[programme], &demands(), &[], Vec::new());
        assert_eq!(
            differences(PATH, &committed, &written),
            [
                format!(
                    "{PATH}: the cell of TOEFL ITP under Simulated shows \"no\", and `write` gives \"yes\""
                ),
                format!(
                    "{PATH}: the cell of TOEFL ITP under Demands not met shows \"`recording-plays-once-by-itself`\", and `write` gives \"—\""
                ),
                format!(
                    "{PATH}: the cell of `recording-plays-once-by-itself` under TOEFL ITP shows \"unmet\", and `write` gives \"met\""
                ),
            ]
        );
        assert_eq!(differences(PATH, &written, &written), Vec::<String>::new());
        assert_eq!(
            differences(PATH, "# Matrix\n", "# Coverage matrix\n"),
            [format!("{PATH}:1: differs from what `write` gives")],
            "a line before the first table"
        );
    }

    #[test]
    fn a_demand_the_list_lacks_is_judged_by_its_verdict_and_left_to_the_check() {
        let mut demands = demands();
        demands
            .as_object_mut()
            .expect("the demands are an object")
            .remove("time-limit-of-a-part");
        let written = matrix(&[programme()], &demands, &[], Vec::new());
        assert!(
            written.contains("| TOEFL ITP | no | `recording-plays-once-by-itself` |"),
            "{written}"
        );
    }
}
