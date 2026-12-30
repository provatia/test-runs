//! The coverage matrix, written from the sheets, the list of demands, and the
//! verdicts.

use crate::authoring::{self, Authoring};
use crate::format_sheet::Reported;
use crate::sheets::{Demand, Demands, Programme};
use crate::verdicts::{Recorded, SHARED_PROGRAMME};

/// The file of the coverage matrix, from the repository root.
pub(crate) const MATRIX: &str = "programmes/coverage-matrix.md";

/// The cell of a demand that Provatia meets.
const MET: &str = "met";

/// The coverage matrix of `programmes` and `demands`, with what staff write
/// themselves of the reference simulations, `authoring`, and the section
/// `templates` on what the test templates leave out.
pub(crate) fn matrix(
    programmes: &[Programme],
    demands: &Demands,
    authoring: &[Authoring],
    templates: Vec<String>,
) -> String {
    let coverage = Coverage {
        programmes,
        demands,
        practice: programmes
            .iter()
            .find(|programme| programme.name == SHARED_PROGRAMME),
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
    demands: &'a Demands,
    /// The programme whose verdicts judge the practice demands.
    practice: Option<&'a Programme>,
}

impl Coverage<'_> {
    /// The verdict of `programme` on `demand`, or that it has none.
    fn verdict(programme: Option<&Programme>, demand: &str) -> &'static str {
        match programme.and_then(|programme| programme.verdicts.get(demand)) {
            Some(Recorded::Met { .. }) => MET,
            Some(Recorded::Unmet { .. }) => "unmet",
            None => "no run",
        }
    }

    /// Whether `demand` is outside a simulation; a demand that the list
    /// lacks, which the check names, is not.
    fn is_outside(&self, demand: &str) -> bool {
        let demand = self.demands.get(demand);
        demand.is_some_and(|demand| demand.outside.is_some())
    }

    /// Which programmes are simulated, the demands of each not met, how its
    /// simulation differs from the real test, and whether every practice
    /// demand is met.
    fn programmes(&self) -> Vec<String> {
        let mut lines = vec![
            String::new(),
            "## Testing programmes".to_owned(),
            String::new(),
            "In every simulation the questions are plain words, the pictures simple shapes, and the recordings tones, since none holds material of an owner, and a candidate is told which values are the simulation's estimates. The table says how each differs from the real test besides; what an owner does around the test stands under [Outside a simulation](#outside-a-simulation), and what its report gives besides under [Scores left out](#scores-left-out).".to_owned(),
            String::new(),
            "| Testing programme | Simulated | Demands not met | How the simulation differs from the real test |".to_owned(),
            "|---|---|---|---|".to_owned(),
        ];
        for programme in self.programmes {
            let not_met: Vec<String> = programme
                .demands()
                .into_iter()
                .filter(|demand| !self.is_outside(demand))
                .filter(|demand| Self::verdict(Some(programme), demand) != MET)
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
                self.differences(programme).join("; "),
            ]));
        }
        let mut practice_demands = self
            .demands
            .iter()
            .filter(|(_, entry)| entry.is_practice())
            .peekable();
        let summary = if practice_demands.peek().is_none() {
            "The list of demands holds no practice demand.".to_owned()
        } else if practice_demands.all(|(demand, _)| Self::verdict(self.practice, demand) == MET) {
            "Every practice demand is met.".to_owned()
        } else {
            "Not every practice demand is met.".to_owned()
        };
        lines.extend([String::new(), summary]);
        lines
    }

    /// What `programme` says differs, and the exception of each demand it
    /// makes.
    fn differences<'a>(&'a self, programme: &'a Programme) -> Vec<&'a str> {
        let demands = programme.demands().into_iter();
        let exceptions = demands.filter_map(|demand| self.demands.get(demand)?.exception.as_ref());
        let differs = programme.sheet.differs.iter().chain(exceptions);
        differs.map(String::as_str).collect()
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
            let judged = |programme: Option<&Programme>| {
                let verdict = Self::verdict(programme, demand);
                match &entry.exception {
                    Some(exception) => format!("{verdict}, except: {exception}"),
                    None => verdict.to_owned(),
                }
            };
            cells.extend(self.programmes.iter().map(|programme| {
                if programme.demands().contains(demand.as_str()) {
                    judged(Some(programme))
                } else {
                    String::new()
                }
            }));
            cells.push(if entry.is_practice() {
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
                let reason = entry.outside.clone()?;
                let makers: Vec<&str> = self
                    .programmes
                    .iter()
                    .filter(|programme| programme.demands().contains(demand.as_str()))
                    .map(Programme::title)
                    .collect();
                Some(row(&[format!("`{demand}`"), makers.join(", "), reason]))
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
            .filter_map(|(id, demand)| {
                let Demand {
                    exception, reason, ..
                } = demand;
                Some(row(&[
                    format!("`{id}`"),
                    exception.clone()?,
                    reason.clone()?,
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
        let of_programme = |programme: &Programme| -> Vec<String> {
            let reported = programme.sheet.reported.iter();
            let rows = reported.filter_map(|reported| match &**reported {
                Reported::Read { .. } => None,
                Reported::LeftOut {
                    score, left_out, ..
                } => Some(row(&[
                    programme.title().to_owned(),
                    score.clone(),
                    left_out.clone(),
                ])),
            });
            rows.collect()
        };
        let rows = self.programmes.iter().flat_map(of_programme).collect();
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

/// The table row of `cells`, with any `|` in them escaped.
pub(crate) fn row(cells: &[String]) -> String {
    let cells: Vec<String> = cells.iter().map(|cell| cell.replace('|', "\\|")).collect();
    format!("| {} |", cells.join(" | ")).replace("|  |", "| |")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_material::{Sheets, cited, demand, demands, programme};

    /// The matrix of `programmes` and `demands`, without what staff write and
    /// what the templates leave out.
    fn written(programmes: &[&Sheets], demands: &Demands) -> String {
        let programmes: Vec<Programme> = programmes.iter().map(|sheets| sheets.read()).collect();
        matrix(&programmes, demands, &[], Vec::new())
    }

    #[test]
    fn a_programme_with_one_unmet_demand_is_not_simulated_and_its_demand_is_listed() {
        // programmes/coverage#Programme with one unmet demand
        let matrix = written(&[&programme()], &demands());
        assert!(
            matrix.contains(
                "| TOEFL ITP | no | `recording-plays-once-by-itself` | the real test is on paper |\n\nThe list of demands holds no practice demand.\n"
            ),
            "{matrix}"
        );
        assert!(
            matrix.contains(
                "| Demand | TOEFL ITP | Practice |\n|---|---|---|\n| `recording-plays-once-by-itself` | unmet | |\n| `time-limit-of-a-part` | met | |\n"
            ),
            "{matrix}"
        );
        let mut programme = programme();
        programme.verdicts["recording-plays-once-by-itself"] =
            json!({ "verdict": "met", "runs": ["recording.json"] });
        assert!(
            written(&[&programme], &demands()).contains("| TOEFL ITP | yes | — |"),
            "a programme whose every demand is met is simulated"
        );
    }

    #[test]
    fn the_exception_of_a_demand_stands_beside_each_verdict_and_with_what_differs() {
        // programmes/coverage#Board without the values of attempts in progress
        // programmes/coverage#Real test on paper
        let mut demands = demands();
        let heard = demands
            .get_mut("recording-plays-once-by-itself")
            .expect("the demand");
        heard.exception = Some("no value of an attempt in progress".to_owned());
        heard.reason = Some("A candidate could learn whether an answer is right.".to_owned());
        let mut programme = programme();
        programme.verdicts["recording-plays-once-by-itself"] =
            json!({ "verdict": "met", "runs": ["recording.json"] });
        let matrix = written(&[&programme], &demands);
        assert!(
            matrix.contains(
                "| `recording-plays-once-by-itself` | met, except: no value of an attempt in progress | |\n"
            ),
            "{matrix}"
        );
        assert!(
            matrix.contains(
                "| TOEFL ITP | yes | — | the real test is on paper; no value of an attempt in progress |\n"
            ),
            "{matrix}"
        );
        assert!(
            matrix.contains(
                "## Exceptions\n\n| Demand | Exception | Why |\n|---|---|---|\n| `recording-plays-once-by-itself` | no value of an attempt in progress | A candidate could learn whether an answer is right. |\n"
            ),
            "{matrix}"
        );
    }

    #[test]
    fn a_practice_demand_stands_in_its_column_and_one_outside_apart() {
        // programmes/coverage#Practice demand
        // programmes/coverage#Delivery without a server
        let mut demands = demands();
        demands.insert(
            "start-without-invigilator".to_owned(),
            demand(json!({ "statement": "A candidate starts alone.", "source": "practice" })),
        );
        demands.insert(
            "offline-delivery".to_owned(),
            demand(json!({ "statement": "Offline.", "outside": "A simulation is taken online." })),
        );
        let mut programme = programme();
        programme.journey["screens"][0]["statements"][0]["demands"] =
            json!(["recording-plays-once-by-itself", "offline-delivery"]);
        programme.verdicts["recording-plays-once-by-itself"] =
            json!({ "verdict": "met", "runs": ["recording.json"] });
        let matrix = written(&[&programme], &demands);
        assert!(
            matrix.contains("| `start-without-invigilator` | | no run |\n"),
            "{matrix}"
        );
        assert!(
            matrix.contains("Not every practice demand is met.\n"),
            "{matrix}"
        );
        assert!(matrix.contains("| TOEFL ITP | yes | — |"), "{matrix}");
        assert!(
            matrix.contains(
                "## Outside a simulation\n\n| Demand | Testing programmes | Why |\n|---|---|---|\n| `offline-delivery` | TOEFL ITP | A simulation is taken online. |\n"
            ),
            "{matrix}"
        );
        assert_eq!(matrix.matches("`offline-delivery`").count(), 1, "{matrix}");
    }

    #[test]
    fn a_placeholder_is_listed_under_its_programme_and_its_reason_written_once() {
        // programmes/coverage#Placeholder of a scaled score table
        let mut programme = programme();
        let reason = json!({
            "reason": "ETS does not publish its table of scaled scores",
            "sought": ["HB"],
        });
        programme.format["total"] = json!({ "rule": "sum", "maximum": 677, "placeholder": reason });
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
        let matrix = written(&[&programme, &another], &demands());
        assert!(
            matrix.contains(
                "| Testing programme | Values | Why |\n|---|---|---|\n| TOEFL ITP | `/parts/0/sections/0/maximum`, `/parts/1/sections/0/maximum`, `/total` | ETS does not publish its table of scaled scores |\n| TOEIC | `/total` | As TOEFL ITP at `/parts/0/sections/0/maximum` |\n"
            ),
            "{matrix}"
        );
    }

    #[test]
    fn a_score_the_owner_reports_and_no_candidate_reads_is_listed_with_its_reason() {
        // programmes/coverage#Skills profile left out
        let mut programme = programme();
        assert!(
            written(&[&self::programme()], &demands())
                .contains("Candidates read every score that the owners report.\n")
        );
        programme.format["reported"]
            .as_array_mut()
            .expect("the scores reported")
            .push(cited(json!({
                "score": "The percentile rank",
                "leftOut": "It places a candidate among those of six earlier tests." })));
        let matrix = written(&[&programme], &demands());
        assert!(
            matrix.contains(
                "## Scores left out\n\n| Testing programme | Score its owner reports | Why no candidate reads it |\n|---|---|---|\n| TOEFL ITP | The percentile rank | It places a candidate among those of six earlier tests. |\n"
            ),
            "{matrix}"
        );
    }

    #[test]
    fn a_demand_the_list_lacks_is_judged_by_its_verdict_and_left_to_the_check() {
        let mut demands = demands();
        demands.remove("time-limit-of-a-part");
        let matrix = written(&[&programme()], &demands);
        assert!(
            matrix.contains("| TOEFL ITP | no | `recording-plays-once-by-itself` |"),
            "{matrix}"
        );
    }
}
