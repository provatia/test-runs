# Simulation checks

`provatia-programmes` checks the [testing programmes](../../programmes/README.md), writes the reference simulation of each testing programme, the test templates, and the coverage matrix, and runs the scripts through the adapter of the conformance suite, with the runner of `provatia-conformance`. Its [commands](../../programmes/README.md#commands) are with the simulations.

## Layout

| File | Holds |
|---|---|
| `src/main.rs` | The commands |
| `src/sheets.rs` | Reading the testing programmes, and the check of their sheets and of the list of demands |
| `src/format_sheet.rs` | What the commands read of a format sheet |
| `src/layout.rs` | The items that a section's kinds of question fill, and the groups that share a passage, a recording, or a schedule |
| `src/package/` | Writing a reference simulation from its format sheet, and the check that a package holds what it writes; `test_document.rs` writes the test, `scores.rs` its outcome processing, `item.rs` an item around the kinds of question of `question.rs`, scored by the rules of `scoring_rules.rs`, `media.rs` the recordings, figures, and stimuli, `texts.rs` holds the words of the passages and tasks, and `refusal.rs` names what cannot be written |
| `src/templates.rs` | Writing the test templates from the format sheets and `programmes/templates.json`, and the check that the written ones are these, hold no mark, and serve every testing programme |
| `src/filled/` | Filling each template with the questions of a reference simulation; `scripts.rs` is the test that it then gives the scores that the scripts state |
| `src/compare.rs` | The comparison of the test of a reference simulation or of a template with its format sheet |
| `src/estimates.rs` | The check that a score computed from a placeholder is labelled as an estimate |
| `src/shown_scores.rs` | The check that a script moves each score of a test |
| `src/authoring/` | What of each reference simulation staff write themselves, and what its templates bring: `questions.rs` has the editor read each question, and `test.rs` and `scores.rs` state what a test asks for, by which a filled template is compared with the package |
| `src/verdicts.rs` | The check of the verdicts, and their agreement with the runs |
| `src/matrix.rs` | Writing the coverage matrix, and naming where the committed one differs |
| `src/test_material.rs` | A testing programme that every check passes, and temporary directories, for the tests |
