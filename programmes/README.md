# Testing programmes

What each testing programme that Provatia simulates asks of what delivers it, drawn from what its owner publishes, as `specs/programmes/coverage` requires. The check is `tools/provatia-programmes`.

```mermaid
flowchart LR
  owner["The owner's documents"] -- "cited by" --> format["format.json<br/>parts, questions, time, scoring"]
  owner -- "cited by" --> journey["journey.json<br/>screens and what a candidate does"]
  format -- "name" --> demands["demands.json<br/>each demand once"]
  format -- "write, when one is taken" --> simulation["The reference simulation"]
  format -- "write" --> templates["The test templates<br/>of the assessment platform"]
  names["templates.json<br/>their names"] --> templates
  journey -- "name" --> demands
  practice["Practice tests"] -- "source practice" --> demands
  simulation -- "run by" --> runs["runs/<br/>scripts"]
  runs -- "judged in" --> verdicts["verdicts.json"]
  verdicts --> matrix["coverage-matrix.md"]
  demands --> matrix
```

## Commands

| Command | Does | Fails when |
|---|---|---|
| `pnpm check-programmes`, which `pnpm check` runs | Checks `demands.json`, the two sheets of every testing programme, the reference simulation that its format sheet gives, and what `write` wrote, as [What the check checks](#what-the-check-checks) says | A rule is broken |
| `cargo run --package provatia-programmes -- write` | Writes what the repository holds of the sheets, the verdicts, and `templates.json`: the [coverage matrix](#coverage-matrix), and the [test templates](#test-templates) | A format sheet asks for what the command cannot write |
| `cargo run --package provatia-programmes -- write-simulations <directory> [<programme>...]` | Writes the [reference simulation](#reference-simulation) of each programme named, such as `skd-cpns`, or of all, to the directory of its name in `<directory>` | The same |
| `cargo run --package provatia-programmes -- run [<programme>...] -- target/debug/provatia-runtime-adapter` | Writes the reference simulation of each programme named, or of all, and runs every [script](#runs-and-verdicts) on it through the adapter given after `--`, after `cargo build --workspace`, and prints the verdict on each; with `--browser <directory>`, judges the runs in a browser whose results the directory holds too, and without it does not judge `unmet` a verdict that names one, which may be the run that fails | A verdict that its runs do not bear out |
| `pnpm test-with-kernel tools/end-to-end/simulations` | Takes each reference simulation as a candidate through the assessment platform, then runs every script and judges every verdict: the [suite `simulations`](../tools/end-to-end/README.md#simulations), which CI runs | A verdict that its runs do not bear out |
| `conformance/validate-documents.sh <directory> crates/provatia-authoring/src/templates/written` | Validates the reference simulations written to `<directory>`, and the test templates, against the XSDs, as CI does | A document does not validate |
| `cargo test --package provatia-programmes` | Tests, on sheets the tests hold, each rule of the check, what the writer refuses, and what a candidate sees of each kind of question, which no script tells; the agreement of verdicts with runs, what staff write themselves, the matrix, and the exit status; and takes each [template filled](#test-templates) with the questions of its reference simulation | |

## Taking a reference simulation

The repository holds no reference simulation, only the sheets it is written from: each script, test, and suite that takes one writes it first. To open one, such as that of SKD CPNS, write it, and make the ZIP archive that the assessment platform imports:

```sh
cargo run --package provatia-programmes -- write-simulations /tmp/simulations skd-cpns
(cd /tmp/simulations/skd-cpns/package && rm -f /tmp/skd-cpns.zip && zip -q -r /tmp/skd-cpns.zip .)
```

| To take | Do |
|---|---|
| One, by hand | Run `pnpm serve-local` and follow the invitation link it prints ([Run the whole system locally](../README.md#run-the-whole-system-locally)). In the staff interface, import the archive under Questions, the candidates under Candidates, and create an examination of its test under Examinations, letting candidates in by their code alone; publish it, and enter one of its access codes at `candidate/` of the address `pnpm serve-local` printed |
| One, through the API | [An examination from import to result](../docs/platform-api/README.md#an-examination-from-import-to-result), with the archive in place of `content/examination`'s |
| One, as the suite `simulations` takes it | `pnpm test-with-kernel pnpm --filter @provatia/end-to-end exec playwright test --config simulations skd-cpns` |
| All, and judge every verdict | The suite `simulations`, in [Commands](#commands) |

Where the test declares the context variable `CHOSEN_PARTS`, a `chosen` part is presented to an entry whose value names it ([Context of the attempts](../docs/platform-api/examinations.md#context-of-the-attempts)), and SKB CPNS adds the scores of SKD and of an interview, which staff give ([Scores from elsewhere](../docs/platform-api/results.md#scores-from-elsewhere)); both are given to each entry on its page of the examination. Whoever sits SKB without the psychological test has no interview: their result awaits its score until the platform's API gives `WAWANCARA` the value `null`. Where `cohort-scores.json` stands beside the package, the examination states them before it is published ([Cohort scores](../docs/platform-api/results.md#cohort-scores)).

## Layout

| Path | Holds |
|---|---|
| `demands.json` | Every [demand](#demands), once |
| `coverage-matrix.md` | The [coverage matrix](#coverage-matrix), which `write` writes |
| `templates.json` | The names of the [test templates](#test-templates), and the marks that none of them holds |
| `<programme>/format.json` | The [format sheet](#format-sheet) of one edition of the testing programme |
| `<programme>/journey.json` | Its [journey sheet](#journey-sheet) |
| `<programme>/runs/` | Its [scripts](#runs-and-verdicts) |
| `<programme>/verdicts.json` | Its [verdicts](#runs-and-verdicts) |

| Directory | Testing programme | Owners |
|---|---|---|
| `eps-topik/` | EPS-TOPIK, the Korean test of the Employment Permit System | HRD Korea, and KP2MI, which announces and hosts it in Indonesia |
| `ielts-academic/` | IELTS Academic, on computer: Listening, Reading, and Writing | The IELTS partners: British Council, IDP IELTS, and Cambridge University Press & Assessment |
| `ielts-for-ukvi/` | IELTS for UKVI, in its Academic and General Training forms | The IELTS partners |
| `ielts-general-training/` | IELTS General Training, on computer: Listening, Reading, and Writing | The IELTS partners |
| `jft-basic/` | JFT-Basic, the Japan Foundation Test for Basic Japanese | The Japan Foundation; Prometric, which delivers it and publishes its rules and the messages of its screen |
| `jlpt/` | JLPT, the Japanese-Language Proficiency Test, at level N5 | The Japan Foundation and Japan Educational Exchanges and Services, and the test's hosts in Indonesia |
| `pppk/` | PPPK, the Seleksi Kompetensi of Pegawai Pemerintah dengan Perjanjian Kerja, on CAT BKN | Kementerian PANRB, which sets the format, BKN, which runs the test, and Kementerian Sosial, which recruited teachers by it in 2026 |
| `pte-academic/` | PTE Academic, as taken after 7 August 2025 | Pearson |
| `seleksi-kedinasan/` | Seleksi Kedinasan, the selection of the schools of ministries and agencies: its SKD on CAT BKN, and the Seleksi Lanjutan of PKN STAN | Kementerian PANRB, which sets the format, BKN, which runs SKD, PKN STAN, which sets its further tests, and BPSDM Perhubungan, which selects for the schools of transport |
| `simak-ui/` | SIMAK UI, the entrance test of Universitas Indonesia, in its graduate form: PEKA and English | Universitas Indonesia; the developers of Safe Exam Browser for the browser it requires |
| `skb-cpns/` | SKB CPNS, the Seleksi Kompetensi Bidang of Calon Pegawai Negeri Sipil, on CAT BKN | Kementerian PANRB, which sets the format, BKN, which runs the test, and BPKP, whose psychological test stands for those that agencies add |
| `skd-cpns/` | SKD CPNS, the Seleksi Kompetensi Dasar of Calon Pegawai Negeri Sipil, on CAT BKN | Kementerian PANRB, which sets the format, BKN, which runs the test, and Kementerian Kesehatan, which publishes the decree on doctors |
| `tbs-lpdp/` | TBS LPDP, the Tes Bakat Skolastik of the scholarships of Lembaga Pengelola Dana Pendidikan | Lembaga Pengelola Dana Pendidikan |
| `tka/` | TKA, the Tes Kemampuan Akademik, at the levels of SMA/MA and SMK/MAK | Kementerian Pendidikan Dasar dan Menengah, and its Pusat Asesmen Pendidikan |
| `tka-sd-smp/` | TKA at the levels of SD/MI and SMP/MTs | The same |
| `toefl-ibt/` | TOEFL iBT, as updated from 21 January 2026 | ETS |
| `toefl-itp/` | TOEFL ITP Level 1 | ETS |
| `toeic/` | TOEIC Listening and Reading, and TOEIC Speaking and Writing | ETS, and IIBC, which gives the test in Japan |
| `ukbi-adaptif/` | UKBI Adaptif, the Uji Kemahiran Berbahasa Indonesia, in its three packages | Badan Pengembangan dan Pembinaan Bahasa |
| `utbk-snbt/` | UTBK SNBT, the Ujian Tulis Berbasis Komputer of Seleksi Nasional Berdasarkan Tes | Panitia SNPMB |

## What the check checks

What the [spec](../openspec/specs/programmes/coverage/spec.md) asks of these files; that each has the members that its [types](#format-sheet) know, and no blank text; and that nothing in them is unused or unknown: a document that no value names, a demand that no sheet names, a script that no verdict names, a name for an outcome that the test does not declare.

A problem is printed as the file, the [JSON Pointer](https://www.rfc-editor.org/rfc/rfc6901) of the value in it, and what is wrong.

## Demands

A demand stands only where an owner or practice tests make it. `time-given-back-after-a-fault`, the minutes a fault of the system cost a candidate given back to them, was looked for in the documents the sheets cite and in the rules of conduct of TKA and of CAT BKN, and no owner makes it: on a fault, TKA moves the candidate to a make-up examination (the technical guide JT26 of the sheet of TKA, Bab VI E) and, where it stopped many, holds the subject again (its circular SE22), BKN postpones the selection after three hours (Peraturan BKN Nomor 5 Tahun 2024, Pasal 11 ayat 4), and UKBI shows the time that has passed and lets the candidate take the test again (PU23 of its sheet, pp. 24 and 35).

## Format sheet

The types of [`format_sheet.rs`](../tools/provatia-programmes/src/format_sheet.rs) are the reference of its members: which it may have, what each means, and what may stand there. The journey sheet and `demands.json` have theirs in [`sheets.rs`](../tools/provatia-programmes/src/sheets.rs), and `verdicts.json` in [`verdicts.rs`](../tools/provatia-programmes/src/verdicts.rs).

Each value of a format sheet, and each statement of a journey sheet, carries:

| Member | Contents |
|---|---|
| `cites` | The documents it is drawn from, each by its key as `document`, the place in it as `at`, such as a page or an article, and a short `quote` where it helps, which holds the number of a time, of a scale, and of a pass mark |
| `placeholder` | In place of `cites`, for a value that the owner keeps to itself and a reference simulation needs: the `reason`, which begins with `Unconfirmed: ` and names the source where only others tell the value and the owner upholds nothing better; and, as `sought`, the owner's documents that were looked through for it. Owners publish in more places than their handbook: research, statistics, samples, practice books, and the pages of a region |
| `unsaid` | In place of both, in the `day` of a journey sheet: the documents that were looked through and do not say it |
| `demands` | The identifiers of the demands it makes, where it makes one |
| `note` | What a reader needs beside the value, such as another document of the owner that disagrees with it |

## Journey sheet

Its `day` answers what a candidate asks of the day of the test, and its `screens` say what they can do and what happens on each: how an answer is given, where they may move, what the time does, or which tools there are. It never says how a screen looks. It cites the documents of the format sheet beside it.

## References

Where the owner says that two testing programmes share a value, or a sheet has one value or one reason in several places, one place holds it and the others refer to it: `{ "$ref": "../ielts-academic/format.json#/parts/0" }` in another sheet, `{ "$ref": "#/parts/0/sections" }` in its own, the path from the sheet and a [JSON Pointer](https://www.rfc-editor.org/rfc/rfc6901). A reference stands for the whole value: where one member differs, the sheet writes that member and refers for the others. The value is checked as one of the sheet that refers to it, so its citations name documents of that sheet. Values that are alike by chance are each written.

## Runs and verdicts

A run is a script or a run in a browser. A script is a runtime fixture of the [conformance suite](../conformance/README.md#runtime-fixtures) run on the test of the reference simulation, and so without a `subject`: its `title`, which says what it shows, its `session`, and its `steps`, each input at its time and with the state expected after it, so a part of 100 minutes ends in a run of milliseconds. Its `scenarios` name what of the specs it alone shows, and it cites nothing, since the format sheet does. `grep '"title"' programmes/*/runs/*.json` lists what every script shows. `run` passes each to the adapter as the conformance runner passes a fixture, and compares what the adapter reports in the same way.

A step may answer whole sections in place of its `input`: its `answers` gives a section, by its identifier, the letter of the option or of the underlined part chosen for each question in turn, `+` for the right answer to a question of any kind, or a dot for one left unanswered.

```json
{ "at": "2027-01-11T08:15:40+07:00", "answers": { "TWK": "ABCDE.........................", "TKP": "C............................................" } }
```

The tool writes it out as a candidate's inputs, all at that time: a move to each question answered, its beginning where it has not begun, and its response. A failed run counts the steps so written. To a question of which each candidate meets one of several versions it moves by going on from the first of the part. An input has a step of its own only for what letters do not say, such as an answer that is right in part or taken back, or the time a question takes.

In the same way the `marks` of a step give each item, by its identifier, the points of each outcome that a marker scores.

Behind the scores a script expects stand a right and a wrong answer, unless every option has a weight, and each value is one that the author worked out from the keys and tables of the package, never one copied from what the adapter reports. For a score on a scale, take points whose result no neighbouring row and no other table of the test gives. A score at its least in every script proves nothing, since a wrong key, sum, or table gives it too, and the check refuses it. A cohort score is computed over candidates, so a run in a browser shows it.

`verdicts.json` gives each demand its verdict, with the runs that show it. Who is admitted, by whom, and with which code is the same for every programme, so a demand on it, which `demands.json` marks with `admission`, is run on SKD CPNS alone, and the verdict of any other programme names that run: `skd-cpns/browser: refused at the check`.

A verdict `met` holds when each of its runs passes, and `unmet` when one of them does not. `run` names each verdict that its runs do not bear out, either way, and one whose run did not run, so the change that meets a demand records it as met in the same commit. Each demand that a programme's sheets name has a verdict, and each practice demand one on the reference simulation of SKD CPNS.

## Coverage matrix

`coverage-matrix.md` names each testing programme that Provatia simulates, every demand of it `met`, and lists for any other the demands not met; it says how each simulation still differs from the real test; it states whether every practice demand is met. Its table of verdicts has a row for each demand and a column for each programme and one for practice demands: a cell holds the verdict, `no run` where no verdict judges a demand the programme makes, and nothing where the programme makes none. The demands outside a simulation, those met with an exception, what the [test templates](#test-templates) leave out, and the placeholders of each format sheet, those sharing a reason in one row, stand apart. It is the statement of what the simulations cover, kept current by the check; what the owners' material did not show is [below](#what-the-owners-material-did-not-show).

Its table "Written or imported" states which questions of each reference simulation staff write themselves in the editor, and which only its import brings, as the assessment platform says by reading a question and writing it again. The first item of each kind of a section speaks for the others. It is read without its weights of item response theory, which have a row of their own.

## Reference simulation

A QTI content package that shows that the form of a testing programme runs on Provatia, and holds nothing of its owner: its questions teach nothing.

A question has the shape of the task it stands for: what is given, the interaction, how many gaps or options, what a candidate is told of the answer, what it shares with other questions, and how it scores. Its words alone are plain. What the owners leave open or vary, the writer settles alike for all: the kinds of a section take turns where its sheet gives none a `count`, a table has three statements, and a question of several answers has two right options unless its sheet states `answers`.

| File | Holds |
|---|---|
| `test.xml` | The parts of the sheet in order, and the [outcomes](#outcomes) |
| `items/<section>-<n>.xml` | The item whose first question is the `n`-th of the section, or `items/<section>-<n>-<v>.xml` its `v`-th version in a section of `parallelForms`, each version the same |
| `images/figure.svg` | The figure of the questions that show one |
| `images/circle.svg`, `square.svg`, `triangle.svg`, `cross.svg`, `hexagon.svg` | The options of the questions whose options are figures |
| `media/recording-<n>.wav`, `media/recording-<n>-after-<s>.wav` | A recording: `n` seconds of a tone that sounds and rests by turns, after `s` seconds of silence where the sheet states `silentSeconds` |
| `stimuli/<section>-<n>-<what>.xml` | The stimulus of a group of questions whose first is the `n`-th of the section, to which each of them refers: their `passage`, `recording`, or `schedule`, in words written for this repository |
| `stimuli/<part>-recording.xml` | The stimulus that holds the one recording of a part, to which each of its questions refers: it starts by itself and offers no control that would pause it or play it again |
| `modules/recording.js` | The module of the recording interaction, for a player that does not run its own: it records once the candidate starts it, where that player gives it the microphone ([`recording.js`](../crates/provatia-authoring/src/questions/recording.js)) |
| `imsmanifest.xml` | The manifest of them all |

These are the simulation's `package/`. Beside it, `write-simulations` writes `cohort-scores.json` where the sheet states a `cohortScore`: the `cohort_scores` that an examination of the simulation states, as the [platform API](../docs/platform-api/results.md#cohort-scores) takes them, one for each outcome `_COHORT`. A `standardised` one standardises the section's or the score's points; an `irt_2pl` one estimates the ability from the items of its section alone, or, where scores have several sections, one ability from those of the whole test, `SCORE_COHORT`; a score that a marker gives has none. Each is placed on the sheet's mean and standard deviation. The browser runs give the file to the examination before its publication, on the screen of its cohort scores.

Above the questions of each section the test tells a candidate, in Indonesian and in English, which of the values they meet there are placeholders, and so estimates of the simulation, and what the sheet's `told` says of the real test. On a page of instructions it says what the next part is. [`directions.rs`](../tools/provatia-programmes/src/package/directions.rs) has the words.

What each kind of question looks like, and which of its answers are right, stands where the writer makes it, in [`question.rs`](../tools/provatia-programmes/src/package/question.rs) and [`right_parts.rs`](../tools/provatia-programmes/src/package/right_parts.rs).

### Outcomes

A sheet names the outcomes of the test in its `reported`, `levels`, and `rank`, and a script in what it expects:

| Outcome | Holds |
|---|---|
| `<section>`, `<score>` | The points of a section with a maximum, and of a score of several sections, or, where the sheet states `questionMarks`, the marks that these count for |
| `<section>_SCALED`, `<score>_SCALED` | The same on its scale, where it has a conversion; what the scale has as `unanswered`, for a candidate who answered none of its questions |
| `<section>_COHORT`, `<score>_COHORT`, `SCORE_COHORT` | Where the sheet has a `cohortScore`, the score that the assessment platform computes, from the points of all candidates or from the answers of one |
| `<outcome>_LEVEL`, or `<outcome>_<ending>` | What a score gives by the table of `levels` of it: its level, or, by one with an `ending` of its own, another score |
| `SCORE` | The total |
| `PASS` | Whether each score with a threshold reaches it; NULL where one is NULL and the others reach theirs |
| The identifier of `stages` | The final score across the stages |
| The identifier of a score `given` to `stages` | The score of another stage, which staff give each entry under its title |

A score, and its level, is NULL for a candidate who was given none of its parts, and each score that a candidate reads for one who answered nothing in a group of parts that `needsAnswers` names.

## Test templates

A test template is the test of a testing programme without its questions, which an author fills with their own (`specs/platform/test-templates`). `write` writes the templates to `crates/provatia-authoring/src/templates/written/`, from which the assessment platform takes them: `<id>.xml`, the test of each; `templates.json`, what an author reads of them; `instructions.xml`, the page of instructions that they hold; and `mod.rs`, which takes all of it in.

`templates.json` here holds:

| Member | Holds |
|---|---|
| `marks` | The names of testing programmes and of their owners, which stand in no text of a template: a product that is sold names a test by what it is for |
| `withoutTemplate` | Each testing programme without a template of its own; the templates of others that serve its candidates, `servedBy`, each with the `parts` of the programme that its own stand for, in order; and the `reason`, which the coverage matrix gives |
| `templates` | The templates, in the order they are offered |

Each of `templates` has:

| Member | Holds |
|---|---|
| `programme` | The directory of the testing programme |
| `id`, `group`, `name`, `description`, `searchWords` | What the template is found and chosen by, its name and description in English, `en`, and in Indonesian, `id` |
| `parts` | The parts it keeps, where candidates choose among those of the programme; without it, each part that no candidate chooses |

A template departs from the test of the reference simulation in this:

| Of the format sheet | In the template |
|---|---|
| A `chosen` part | Presented to every candidate, or left out |
| A page of instructions | Kept in its place, with its least time, as a section of 0 questions; the page is the same in every template, and above it the test says what the next part is, but for the questions and their points |
| Another section that does not count, such as practice or a survey | Left out, and with it the share that its questions have of the time of its part |
| `parallelForms` | One version of each question |
| `told` | Left out, since it is a rule of the owner's test, and none of an author's |
| `needsAnswers` | Left out, since it asks for the answers to each question, and an author has yet to write these |
| `questionMinimumTime`, and a `questionTimeLimit` beside it or `afterRecording` | Left out, since they rest on the length of the simulation's recordings; the time of the part stays |
| The items of a section | None; where each question has marks or a time of its own, a reference for each, whose `href` names no file |
| A score, a level, or a label a candidate reads, of a section left out | Left out, and so is a total that combines nothing kept; a total of every section is of those kept, and a total or a final score with a form for each choice of parts is that of the parts kept |
| A cohort score | Left out where no candidate reads it; one by `irt_2pl` is `standardised`, since an author's questions carry no parameters, and has no level, since it says where a candidate stands among the others; its points are read beside it |

`cargo test --package provatia-programmes` fills each template with the questions of the reference simulation and takes it beside that, without the questions and the times that a template leaves out, input by input, as every script of the programme says. A template gives each score that a script states of the parts it has; what the templates leave out stands in the coverage matrix, with the reason.

## What the owners' material did not show

| Testing programme | Not read | Why |
|---|---|---|
| EPS-TOPIK | Whether the tablets of Indonesia show the score at the end | The manual of the tablet's application shows an end with a score to view and one without, and no document read says where each is used; the journey sheet states both |
| EPS-TOPIK | The attachments of KP2MI's announcements | By their names, lists of candidates and of those who passed, and a guide to printing the exam card; they were not opened |
| IELTS Academic | The British Council's pages on highlighting and notes | They redirect to the page of IELTS on computer, and survive only as its videos |
| IELTS Academic, General Training, and for UKVI | The practice tests of IELTS Ready | They are behind an account |
| IELTS Academic, General Training, and for UKVI | `takeielts.britishcouncil.org`, from 21 to 27 December 2026 | It answered no request; its copy of 12 December 2026 in the Internet Archive was read |
| JFT-Basic | The "Operating Guide" video | Videos were not watched |
| JFT-Basic | The real test screen | Only the images of the samples and the owner's slides were read |
| JLPT | The pages and booklets of `jlpt.jp`, and the answers of the hosts in Indonesia on `jlptonline.or.id` | Neither opened on 27 December 2026; read in the Internet Archive's copies of April to November 2026 |
| JLPT | The sample booklets of N4 to N1 | Not opened; furigana are stated of N5 alone |
| PPPK | The decree of the selection of Sekolah Rakyat, Keputusan Menteri PANRB Nomor 215 Tahun 2026 | The announcement of Kementerian Sosial names it, and no public body was found to publish it; the sheet holds the national format of 2024 |
| PTE Academic | The screens of the test | Pearson's guides of tips picture some; no tutorial of the test was found, and its practice tests are behind an account |
| PTE Academic | Pearson's videos | Videos were not watched |
| PTE Academic | What the marks of some kinds of question are adjusted by, the line from marks to 10 to 90, and the Skills Profile | Pearson publishes the marks of each kind, and none of these; the sheet holds placeholders, and leaves the profile out |
| Seleksi Kedinasan | The questions of TPA, TBI, and the psychological test of PKN STAN, their number, time, and scoring | No document of PKN STAN read gives them; the sheet holds placeholders |
| Seleksi Kedinasan | The screens of the further tests of each school | No document of a school read shows them |
| SIMAK UI | The question screen, the movement within a subtest, and the end | No page of Universitas Indonesia read shows them; its simulation is behind the applicant's account |
| SIMAK UI | How the scores of the subtests make the result | Only behind the applicant's account at `enrollment.ui.ac.id`; the total is a placeholder |
| SKB CPNS | A screen of the score of SKB | No document of BKN read shows one apart from that of SKD |
| SKB CPNS | The number of questions, the time, and the scoring of the psychological test of BPKP | Its announcement gives the weight and the least score alone; the sheet holds placeholders |
| SKD CPNS | BKN's CAT simulation, `https://cat.bkn.go.id/simulasi` | It asks for an account and a captcha |
| SKD CPNS | The FAQ of SSCASN, `https://sscasn.bkn.go.id/faq` | Its page is drawn by a script and served no text |
| SKD CPNS | BKN's videos of the technical briefing and of the live score | Videos were not watched |
| SKD CPNS, SKB CPNS, PPPK, and Seleksi Kedinasan | From how many questions those of a candidate are drawn | The ministry's page on CAT gives each candidate other questions than their neighbour, and no document read says how many there are; the simulation gives every candidate the same ones, each in an order of their own |
| SKD CPNS, SKB CPNS, Seleksi Kedinasan, and PPPK | The decrees and regulations of Kementerian PANRB on `data-jdih.menpan.go.id`, from 25 to 27 December 2026 | The ministry's name servers know no such host. What the sheets cite stands in the copies of `casn.pertanian.go.id` (K674), `jdih.kemenkoinfra.go.id` (P18), `peraturan.bpk.go.id` (P13), and `kepegawaian.tanimbar.go.id` (K347 and K348), and in the Internet Archive's of 13 October 2026 (K406) |
| TBS LPDP | The points of an answer, the greatest score, and the least score that passes | No document of LPDP read gives them, nor its help site, `bantuanlpdp.kemenkeu.go.id`; the sheet holds placeholders |
| TBS LPDP | The least time of each subtest | The guide says that each has one; its pictures give 5 minutes for the try-out and more than 18 for a test of 40 questions, and the sheet holds a placeholder |
| TBS LPDP | The screens as they are today | The guide's pictures are of 2022, of 2024, and without a date, and some are of another test |
| TBS LPDP | The guide of Tahap 2 of 2026 | It stands in the account of each applicant; the sheets rest on that of Tahap 1 |
| TKA | The question screens of Ayo Coba TKA | They open only after a login, which was not made |
| TKA | The booklet that invigilators read aloud | Not found online |
| TOEFL iBT | The online practice tests | They open with an agreement not to disclose or otherwise use their questions, instructions, or other material, which recording their screens here would be; the agreement was not accepted, and the sheets rest on ETS's public documents |
| TOEFL iBT | The interactive sample | A web application that was not run |
| TOEFL ITP | The Bring Your Own Proctor procedures for a test at home | The administering institution hands them out, and ETS publishes no copy |
| TOEFL ITP | A tutorial or a description of the screens of the digital Level 1 and Level 2 | None was found on ETS's hosts |
| TOEIC | ETS's own screens of the computer form of Listening and Reading | Only ETS Global's handbook describes them |
| TOEIC | How the first unit of the adaptive version of Listening and Reading leads to the second | The handbook gives no rule |
| UKBI Adaptif | The questions of the two public samples, `https://ukbi.kemendikdasmen.go.id/simulasi` | They open past a form that asks for a name, a profession, and an answer to a check against automated readers; the start page names three sections, of 20 questions in all and of 30 for a deaf candidate, and a summary of results at the end |
| UKBI Adaptif | The answers that lead from a testlet to an easier, an equal, or a harder one, the parameters of the items, and how Menulis and Berbicara are rated | Badan Bahasa's guide for candidates of 2023 draws the levels and the ways between them, and its guidelines of 2020 bind the raters to keep their parameters secret; the sheet holds placeholders |
| UKBI Adaptif | How many questions Membaca has | The page on the parts of the test says 40, which the sheet takes, and that of common questions 30 |
| UTBK SNBT | The question screen of the practice site of 2025 | The Internet Archive holds only its redirections, and the site no longer answers |
| UTBK SNBT | The owner's videos of the conduct of UTBK | Videos were not watched |
| UTBK SNBT | Whether Literasi Ilmu Pengetahuan of 2027 has one score or two | The certificate of 2026 gives Literasi dalam Bahasa Indonesia two, Saintek and Soshum, and no document of 2027 shows a certificate |

The only document of the owners that shows the screens of CAT BKN is BKN's guide for committees of 2018, of 100 questions in 90 minutes. The journey sheets of SKD CPNS, SKB CPNS, PPPK, and Seleksi Kedinasan take their screens from it, which BKN wrote for the CPNS selection, and their counts and times from the decrees.

## Waiting for their owners' sources

These testing programmes have no sheets until their owners publish their format in a form that can be read. Each was read on 19 December 2026, unless its row gives another day.

| Testing programme | Owner | What could not be read, and why |
|---|---|---|
| Rekrutmen Bersama BUMN | Kementerian BUMN with Forum Human Capital Indonesia | The portals of Forum Human Capital Indonesia of 2024 to 2026 refused every connection, and that of 2023 answered with its host's name alone; the ministry's press release names the parts of the test, and no count, time, scale, or screen |
| UM-PTKIN | Panitia Nasional PMB PTKIN, Kementerian Agama | The technical guide of 2026, read on 25 December 2026, names four subjects, tes potensi akademik, penalaran matematika, literasi membaca, and literasi ajaran Islam, and no count, time, or scoring; on that day the simulation of the test at `simulasi-sse.ptkin.ac.id` led to a login page that answered 404 |
| UM UGM | Universitas Gadjah Mada | Its pages give the parts and the subjects of each study programme, and no count, time, scoring, or screen |
| UKOM and UKMPPD | Kementerian Kesehatan, and the national committee of UKMPPD | The page of Kementerian Kesehatan on the national procedure of competency tests answered with an error on every try, its circular gave no text, and no page of the national committee of UKMPPD was found |

## Unconfirmed

Facts found only outside the owners' documents, which are no value of a sheet and make no demand. One that a reference simulation takes all the same is a placeholder, and stands in the [coverage matrix](coverage-matrix.md).

| Testing programme | Fact | Found in |
|---|---|---|
| SKD CPNS | A button "Ragu-ragu" that marks a question as doubtful | Tutoring and news sites |
| SKD CPNS | BKN's simulation is the same as the test | News sites |
| PPPK | At the time limit, the application closes by itself, beyond taking the answers as they stand | A news site, 2022 |
| UTBK SNBT | Come 30 minutes before the start, and nobody is let in once the test has begun; no calculator, paper, book, telephone, watch, or camera; login by participant number and NISN, a tutorial, white and green boxes in the list of questions, and a stop at the time limit; in the first and the last, nobody leaves the room before the end | The rules for 2026 of three centres: [ISI Yogyakarta](https://www.isi.ac.id/wp-content/uploads/2026/04/TATA-TERTIB-UTBK-2026-1.pdf), [Universitas Tadulako](https://untad.ac.id/wp-content/uploads/2026/04/TATIB-UTBK-SNBT-2026-.pdf), and [Universitas Diponegoro](https://utbk.undip.ac.id/tata-tertib-ujian/) |
| UTBK SNBT | Scoring by item response theory, and no points taken for a wrong answer | News and tutoring sites |
| TKA | A button "Ragu-ragu", a list of white and blue boxes, the time at the top, and "Selesai" on the last question | A news site's walk through the simulation of the Asesmen Nasional |
