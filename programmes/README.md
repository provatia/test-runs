# Testing programmes

What each testing programme that Provatia simulates asks of what delivers it, drawn from what its owner publishes, as `specs/programmes/coverage` requires. The check is `tools/provatia-programmes`.

```mermaid
flowchart LR
  owner["The owner's documents"] -- "cited by" --> format["format.json<br/>parts, questions, time, scoring"]
  owner -- "cited by" --> journey["journey.json<br/>screens and what a candidate does"]
  format -- "name" --> demands["demands.json<br/>each demand once"]
  format -- "write" --> package["package/<br/>the reference simulation"]
  format -- "write" --> templates["The test templates<br/>of the assessment platform"]
  names["templates.json<br/>their names"] --> templates
  journey -- "name" --> demands
  practice["Practice tests"] -- "source practice" --> demands
  package -- "run by" --> runs["runs/<br/>scripts, and verdicts.json"]
  runs -- "judge" --> matrix["coverage-matrix.md"]
  demands --> matrix
```

## Commands

| Command | Does | Fails when |
|---|---|---|
| `pnpm check-programmes`, which `pnpm check` runs | Checks `demands.json`, the two sheets of every testing programme, and its reference simulation, as [What the check checks](#what-the-check-checks) says | A rule is broken |
| `cargo run --package provatia-programmes -- write <programme>` | Writes the [reference simulation](#reference-simulation) of the programme of that directory, such as `skd-cpns`, from its format sheet, replacing what `package/` held, and the [test templates](#test-templates) of every programme | The format sheet asks for what the command cannot write |
| `cargo run --package provatia-programmes -- run -- target/debug/provatia-runtime-adapter` | Runs every [script](#runs-and-verdicts) through the adapter given after `--`, after `cargo build --workspace`, and prints the verdict on each; with `--browser <directory>`, judges the runs in a browser whose results the directory holds too, and without it does not judge `unmet` a verdict that names one, which may be the run that fails | A verdict that its runs do not bear out |
| `pnpm test-with-kernel tools/end-to-end/simulations` | Takes each reference simulation as a candidate through the assessment platform, then runs every script and judges every verdict: the [suite `simulations`](../tools/end-to-end/README.md#simulations), which CI runs | A verdict that its runs do not bear out |
| `cargo run --package provatia-programmes -- matrix` | Writes the [coverage matrix](#coverage-matrix) from the sheets, `demands.json`, the verdicts, the packages, and `templates.json` | |
| `conformance/validate-documents.sh programmes crates/provatia-platform/src/content/test_templates/written` | Validates every reference simulation and test template against the XSDs, as CI does | A document does not validate |
| `cargo test --package provatia-programmes` | Tests each rule of the check, the writer, the agreement of verdicts with runs, what staff write themselves and what a template brings, and the matrix, on sheets the tests hold, and takes each [template filled](#test-templates) with the questions of its reference simulation | |

## Taking a reference simulation

The assessment platform imports a reference simulation as a ZIP archive of its `package/`, such as that of SKD CPNS:

```sh
(cd programmes/skd-cpns/package && rm -f /tmp/skd-cpns.zip && zip -q -r /tmp/skd-cpns.zip .)
```

| To take | Do |
|---|---|
| One, by hand | Run `pnpm serve-local` and follow the invitation link it prints ([Run the whole system locally](../README.md#run-the-whole-system-locally)). In the staff interface, import the archive under Questions, the candidates under Candidates, and create an examination of its test under Examinations, letting candidates in by their code alone; publish it, and enter one of its access codes at `candidate/` of the address `pnpm serve-local` printed |
| One, through the API | [An examination from import to result](../docs/platform-api/README.md#an-examination-from-import-to-result), with the archive in place of `content/examination`'s |
| One, as the suite `simulations` takes it | `pnpm test-with-kernel pnpm --filter @provatia/end-to-end exec playwright test --config simulations skd-cpns` |
| All, and judge every verdict | The suite `simulations`, in [Commands](#commands) |

Where the test declares the context variable `CHOSEN_PARTS`, a `chosen` part is presented to an entry whose value names it, and SKB CPNS reads the score of SKD from `SKD`; each entry is given its values on the examination's Candidates screen ([Context of the attempts](../docs/platform-api/examinations.md#context-of-the-attempts)). Where `cohort-scores.json` stands beside the package, the examination states them before it is published ([Cohort scores](../docs/platform-api/results.md#cohort-scores)).

## Layout

| Path | Holds |
|---|---|
| `demands.json` | Every [demand](#demands), once |
| `coverage-matrix.md` | The [coverage matrix](#coverage-matrix), which `matrix` writes |
| `templates.json` | The names of the [test templates](#test-templates), and the marks that none of them holds |
| `schemas/` | The JSON Schemas of the list of demands, of the two sheets, and of the verdicts, and the definitions the sheets share |
| `<programme>/format.json` | The [format sheet](#format-sheet) of one edition of the testing programme |
| `<programme>/journey.json` | Its [journey sheet](#journey-sheet) |
| `<programme>/package/` | Its [reference simulation](#reference-simulation), unpacked, which `write` writes |
| `<programme>/cohort-scores.json` | The cohort scores of its examinations, where the format sheet states them, which `write` writes beside the package |
| `<programme>/runs/` | Its [scripts, and `verdicts.json`](#runs-and-verdicts) |

| Directory | Testing programme | Owners |
|---|---|---|
| `seleksi-kedinasan/` | Seleksi Kedinasan, the selection of the schools of ministries and agencies: its SKD on CAT BKN, and the Seleksi Lanjutan of PKN STAN | Kementerian PANRB, which sets the format, BKN, which runs SKD, and PKN STAN, which sets its further tests |
| `simak-ui/` | SIMAK UI, the entrance test of Universitas Indonesia, in its graduate form: PEKA and English | Universitas Indonesia; the developers of Safe Exam Browser for the browser it requires |
| `skb-cpns/` | SKB CPNS, the Seleksi Kompetensi Bidang of Calon Pegawai Negeri Sipil, on CAT BKN | Kementerian PANRB, which sets the format, and BKN, which runs the test |
| `skd-cpns/` | SKD CPNS, the Seleksi Kompetensi Dasar of Calon Pegawai Negeri Sipil, on CAT BKN | Kementerian PANRB, which sets the format, and BKN, which runs the test |
| `ielts-for-ukvi/` | IELTS for UKVI, in its Academic and General Training forms | The IELTS partners |
| `ielts-general-training/` | IELTS General Training, on computer: Listening, Reading, and Writing | The IELTS partners |
| `jft-basic/` | JFT-Basic, the Japan Foundation Test for Basic Japanese | The Japan Foundation; Prometric, which delivers it and publishes the messages of its screen |
| `jlpt/` | JLPT, the Japanese-Language Proficiency Test, at level N5 | The Japan Foundation and Japan Educational Exchanges and Services |
| `pppk/` | PPPK, the Seleksi Kompetensi of Pegawai Pemerintah dengan Perjanjian Kerja, on CAT BKN | Kementerian PANRB, which sets the format, and BKN, which runs the test |
| `eps-topik/` | EPS-TOPIK, the Korean test of the Employment Permit System | HRD Korea, and KP2MI, which announces and hosts it in Indonesia |
| `ielts-academic/` | IELTS Academic, on computer: Listening, Reading, and Writing | The IELTS partners: British Council, IDP IELTS, and Cambridge University Press & Assessment |
| `pte-academic/` | PTE Academic, as taken after 7 August 2025 | Pearson |
| `tka/` | TKA, the Tes Kemampuan Akademik, at the levels of SMA/MA and SMK/MAK | Kementerian Pendidikan Dasar dan Menengah, and its Pusat Asesmen Pendidikan |
| `tka-sd-smp/` | TKA at the levels of SD/MI and SMP/MTs | The same |
| `ukbi-adaptif/` | UKBI Adaptif, the Uji Kemahiran Berbahasa Indonesia, in its three packages | Badan Pengembangan dan Pembinaan Bahasa |
| `tbs-lpdp/` | TBS LPDP, the Tes Bakat Skolastik of the scholarships of Lembaga Pengelola Dana Pendidikan | Lembaga Pengelola Dana Pendidikan |
| `toeic/` | TOEIC Listening and Reading, and TOEIC Speaking and Writing | ETS |
| `toefl-ibt/` | TOEFL iBT, as updated from 21 January 2026 | ETS |
| `toefl-itp/` | TOEFL ITP Level 1 | ETS |
| `utbk-snbt/` | UTBK SNBT, the Ujian Tulis Berbasis Komputer of Seleksi Nasional Berdasarkan Tes | Panitia SNPMB |

## What the check checks

| Of | Rule |
|---|---|
| Each file | It matches its JSON Schema |
| Each value of a format sheet, and each statement of a journey sheet | It cites a document of the format sheet's `documents`, or is a placeholder with a reason and no citation |
| Each document cited | Its address is on a host of the owners, or on a host below one, as `data-jdih.menpan.go.id` below `menpan.go.id` |
| Each document of a format sheet | A value or a statement of the two sheets cites it |
| Each demand a sheet names | `demands.json` holds it, and it is no practice demand |
| Each demand of `demands.json` | A sheet names it, unless it is a practice demand |
| Each reference simulation | It holds the files `write` writes from its format sheet, and no other, and `cohort-scores.json` beside it only where `write` writes one, as it writes it |
| The test of each reference simulation | It has the time limit of its format sheet, and the sheet's parts and their sections, each with the sheet's time limit, each section presenting the sheet's number of questions |
| Each [test template](#test-templates) | It holds what `write` writes from the format sheet and `templates.json`, and has the parts, sections, and time limits of the sheet; the reference simulation has questions for each of its sections and places; no mark stands in what it is found by, nor in a title or a label that a candidate reads |
| `templates.json` | Each testing programme has a template or a reason for none, and each part whose questions count is in one |
| Each score of the test of each reference simulation, as a number that the test itself sets | A script expects it above its least, its `normal-minimum`, or 0 where it has none |
| Each demand that a programme's sheets name, and each practice demand in `skd-cpns/` | It has a verdict, unless it is outside a simulation |
| Each verdict | It is on a demand that the programme's sheets name, or on a practice demand in `skd-cpns/`, and on none outside a simulation; each of its scripts is in `runs/`; and one `unmet` says what was `observed` |
| Each script | A verdict names it |
| Each outcome of the test of each reference simulation | `reported` or `unreported` of its format sheet names it, once, unless it holds the points of a score that they name on its scale, `_SCALED` or `_COHORT` |
| Each label in `reported` of a score computed from a placeholder: a section's points, a score of such sections, a score on its scale by a placeholder conversion, a cohort score by a placeholder method, a total of any of them or a placeholder total, a level or a pass of one, and a final score across stages on a placeholder scale | It holds `perkiraan`, `simulasi`, and `simulation estimate`, naming the score the simulation's estimate in Indonesian and in English, and not a score on the owner's scale |
| `coverage-matrix.md` | It is the matrix that `matrix` writes; a cell of the verdicts that differs is named by its demand and column |

A problem is printed as the file, the [JSON Pointer](https://www.rfc-editor.org/rfc/rfc6901) of the value in it, and what is wrong.

## Demands

`demands.json` maps each demand's identifier to:

| Member | Contents |
|---|---|
| `statement` | One sentence that a run shows to hold or not |
| `source` | `practice`, for a demand of practice tests that no owner publishes. Without it, the source is the testing programmes whose sheets name the demand |
| `outside` | The decision of `openspec/changes/archive/2026-12-25-provatia/design.md` that leaves the demand out, and its reason, such as a check of identity by fingerprints that no platform of examinations should hold. It then needs no run |
| `exception` | The part of the demand that Provatia does not meet, by a decision of `openspec/changes/archive/2026-12-25-provatia/design.md`, which every cell of the demand shows beside its verdict |
| `reason` | Why Provatia does not meet that part, which an `exception` needs |

A demand stands only where an owner or practice tests make it. `time-given-back-after-a-fault`, the minutes a fault of the system cost a candidate given back to them, was looked for in the documents the sheets cite and in the rules of conduct of TKA and of CAT BKN, and no owner makes it: on a fault, TKA moves the candidate to a make-up examination (the technical guide JT25 of the sheet of TKA, Bab V E), and BKN postpones the selection after three hours (Peraturan BKN Nomor 5 Tahun 2024, Pasal 11 ayat 4).

## Format sheet

| Member | Contents |
|---|---|
| `programme` | The name its owner gives the testing programme |
| `owners` | Each owner, with the `hosts` on which it publishes |
| `documents` | The documents of the owners that the two sheets cite, by a key such as `K674`: each with its `title`, its `address`, and the day it was `read` |
| `edition` | The edition the sheet states, such as the regulation from which it holds. A sheet is replaced when the owner changes the format; where two documents of the owner disagree, it follows the later and notes the other |
| `timeLimit` | The time limit of the whole test, in `seconds`, where its parts share one |
| `total` | How the test's score comes from those of its sections, and its `maximum`: by its `rule`, `sum` or `mean`, of the scores it names `of`, each its converted score where it has a `conversion`, or else the sum of the points of every section that counts; then multiplied by `multiply`, divided by `divide`, and rounded to the step `roundTo`, the half up, where it says so; and its `threshold`, the `minimum` total with which a candidate passes |
| `rank` | Where the owner ranks candidates: the scores to rank by, in `order`, `total` for the test's score, each later one breaking the ties of those before |
| `reported` | What the owner reports of a result, in the order a candidate reads it: each `score`, in words, with the outcomes that are `read` of it, each an `outcome` and the `label` it is read by, or the reason it is `leftOut`, with the `outcomes` the test computes for it all the same. What the owner's documents leave open is said there too, as `Open`. The reference simulation declares the outcomes read first, in that order, for the view `candidate`, with the label as the `interpretation` |
| `unreported` | The `outcomes` of the test that the owner reports no score for, each group with the `reason` |
| `cohortScore` | The score of each section that counts computed over an examination's candidates: its `scale`, by `mean` and `standardDeviation` or by `minimum` and `maximum`, and the `decimals` it is reported to; and its `method`, `standardised` or `irt_2pl`, with the `mean` and `standardDeviation` that place an ability on the scale |
| `stages` | The final score across stages, as its `identifier` and `title`: each `earlier` stage's score, which the context of the attempt holds under its `identifier`, with its `maximum` and `percent`, and the test's total with the `percent` of its own, each as that percent of its share of its maximum, on the `scale` up to its `maximum`; NULL where the context holds no earlier score. Each earlier score is also an outcome, its `identifier` followed by `_STAGE`, by which an examination breaks the ties of its rank |
| `scores` | Each score of several sections together, the sum of theirs: its `identifier` and `title`, the `sections` it sums, its `maximum`, and its `scale`, `conversion`, and `threshold` as a section's |
| `levels` | The levels scores give, an entry for the scores that share a table: the scores it is `of`, each by the identifier of its outcome; the `table` of rows of the least score of each level and its name, the least falling from row to row; and the name `below` the least of all, where the owner gives one. A level is an outcome, the score's identifier followed by `_LEVEL` |
| `parts` | Each test part: its `identifier` and `title`, its `timeLimit` in `seconds`, where it has one of its own, the `minimumTime` before which a candidate cannot end it, the `accommodatedTimeLimit` the owner gives some candidates, `chosen` where a candidate takes it only if they chose it, `recording` where one recording serves all its questions, its `navigation` `mode` `linear` where a question once left does not open again, the `routing` of a router part, to the part `upper` for a candidate whose points in its sections, and in those of the routers that route to it in turn, reach `atLeast`, and to the part `lower` for any other, who goes on past `upper` where there is no `lower`, routers of one part sharing their least, and its `sections` |

A section has its `identifier` and `title`; its `questions`, by `count`; its own `timeLimit` in `seconds`, where it has one within its part's, and the `questionTimeLimit` of each of its questions, and the `questionMinimumTime` before which none is left; `shuffled` where each candidate is given its questions in another order; its `parallelForms`, by `count`, where each candidate is given one of that many versions of each question; its `questionKinds` and their `sharing`, below; its `scoring`, by points for `correct` and `incorrect` answers or by the `weights` of the options, best first, and for an `unanswered` question, by the most a marker gives, `markedOutOf`, or by the `traits` a marker gives points for, each with the `outcome` that holds them, its `maximum`, and `decisive` where a response with none for it scores nothing for any other, which asks for a `maximum`, or `counted` false for questions that count for nothing; the `questionWeights` its questions' points count for in turn; its `maximum` in `points`, which gives it a score of its own; the `scale` its owner reports that score on, by `minimum` and `maximum`, and the `conversion` onto it, a `table` of rows of the least points and the score they give; and its `threshold`, the `minimum` with which a candidate passes, on the scale where it has a conversion.

A kind of question has:

| Member | Contents |
|---|---|
| `task` | The name its owner gives the task, where the section has several |
| `interaction` | How it is answered: a kind of the [reference simulation](#reference-simulation) |
| `count` | How many questions of the section are of the kind, following those of the kind before. Where no kind has a count, the kinds go in turn |
| `together` | How many questions one item holds, where more than one: the gaps of a text, the rows of a table, or the questions on one screen. The item states it as `data-questions`, so that the player numbers and counts its questions |
| `answers` | How many right parts one question has, where each scores by itself: the right options of a `multipleChoice`, the gaps of `dropDowns`, a `wordBank`, or `typedWords`, the pairs of neighbours of an `order`, the `wrongWords`, or the words of a `dictation` |
| `choices` | The options of a `choice` or a `multipleChoice`, the columns of a `match`, the list of a `matching` or of `headings`, the words to move of a `buildSentence` or a `wordBank`, the words offered for each gap of `dropDowns`, or the paragraphs of an `order` |
| `options` | What the options of a `choice` are, where not words of their own: `figures`; `heard`, said in the recording and only lettered on the screen; or the words themselves, such as `True`, `False`, and `Not given` |
| `sentence` | The sentence above the options: `blank` or `underlined` for one with a blank or a word underlined, `starred` for one of four blanks, one of them starred, and `dialogue` for two speakers and a blank |
| `figure`, `recording` | Whether it shows a figure, and whether it plays a recording of its own, its `plays` where more than one, `startedBy` `candidate` where it does not start by itself, and the `silentSeconds` with which it begins, in which the candidate reads the question |
| `material` | What a written or spoken answer answers to, such as an `emailTask` or the `posts` of a discussion |
| `text`, `furigana` | The language of its sentence, `en`, `ja`, or `ko`, where not Indonesian, and whether its kanji carry their reading |
| `directions` | The language of its directions, `en`, where they are translated into Indonesian for a candidate who asks for it |
| `wordLimit` | The most words of an answer in a gap of a `completeText` |
| `counter`, `clipboard` | `words` where an `extendedText` or a `dictation` counts them, and `interaction` where it keeps its text in its box |
| `preparationSeconds`, `responseSeconds` | The times of a `spokenAnswer` |

`sharing` lists what the questions share, from the section's first to its last: for each entry the number of `questions` of each of its groups, and what each group `shares`: a `passage`, a `gappedPassage` with a numbered blank for each question, a `recording`, or a `schedule`, and nothing where it says nothing. A passage has its `length` in words, or in characters in Japanese and Korean, its `paragraphs` where they are lettered, its `texts` where more than one, and its language as `text` and `furigana`.

Each of these values carries:

| Member | Contents |
|---|---|
| `cites` | The documents it is drawn from, each by its key as `document`, the place in it as `at`, such as a page or an article, and a short `quote` where it helps |
| `placeholder` | In place of `cites`, for a value that the owner keeps to itself and a reference simulation needs: the reason |
| `demands` | The identifiers of the demands it makes, or none |
| `note` | What a reader needs beside the value, such as another document of the owner that disagrees with it |

## Journey sheet

`screens` lists the screens of the testing programme in the order a candidate meets them, each with its name as `screen` and its `statements`. A statement says, as `statement`, what the candidate can do or what happens: how an answer is given, where the candidate may move, what the time does, or which tools there are. It never says how a screen looks. It carries `cites`, `demands`, and `note` as a value of the format sheet does, and cites the documents of the format sheet beside it.

## Runs and verdicts

A run is a script or a run in a browser. A script is a runtime fixture of the [conformance suite](../conformance/README.md#runtime-fixtures) run on the reference simulation: its `title`, its `subject`, `{"test": "../package/test.xml"}`, its `session`, and its `steps`, each input at its time and with the state expected after it, so a part of 100 minutes ends in a run of milliseconds. It cites nothing, since the format sheet does. `run` passes each to the adapter as the conformance runner passes a fixture, and compares what the adapter reports in the same way.

Behind the scores a script expects stand a right and a wrong answer, unless every option has a weight, and each value is one that the author worked out from the keys and tables of the package, never one copied from what the adapter reports. For a score on a scale, take points whose result no neighbouring row and no other table of the test gives. A score at its least in every script proves nothing, since a wrong key, sum, or table gives it too, and the check refuses it. A cohort score is computed over candidates, so a run in a browser shows it.

`runs/verdicts.json` maps each demand to:

| Member | Contents |
|---|---|
| `verdict` | `met` or `unmet` |
| `runs` | The runs that show it: a script by its file name, or a run in a browser of the [suite `simulations`](../tools/end-to-end/README.md#simulations) as `browser: <name>` |
| `observed` | For `unmet`, what the run observed in place of what the demand asks |

A verdict `met` holds when each of its runs passes, and `unmet` when one of them does not. `run` names each verdict that its runs do not bear out, either way, and one whose run did not run, so the change that meets a demand records it as met in the same commit. Each demand that a programme's sheets name has a verdict, and each practice demand one on the reference simulation of SKD CPNS.

| Script of SKD CPNS | Shows |
|---|---|
| `scores.json` | Each option's weight, 0 for a question unanswered, the score of each section and the total, an answer changed, and questions opened in any order across the sections |
| `threshold-met.json`, `threshold-missed.json` | `PASS` with each section at its threshold, and without it when TKP is one short |
| `time-limit.json` | The part closed at 6,000 seconds, and the answer given before it counted |
| `additional-time.json` | The part given 7,800 seconds with the 1,800 added for a blind applicant |

| Script of Seleksi Kedinasan | Shows |
|---|---|
| `scores.json` | Each option's weight in SKD, each question of the Seleksi Lanjutan its point or its weight, each section's score, and the total of SKD alone |
| `threshold-met.json`, `threshold-missed.json` | `PASS` with each section at the threshold of Seleksi Kedinasan, TKP's 156 among them, and without it when TKP is one short |
| `time-limit.json` | SKD closed at 6,000 seconds, going on to the Seleksi Lanjutan, and the answer given before counted |

| Script of SIMAK UI | Shows |
|---|---|
| `scores.json` | A right answer of PEKA scoring 4, a wrong one −1, and a blank one 0, and one of English 1 or 0, in one sitting; each subtest's score and the total |
| `time-limit.json` | Kemampuan Verbal closed at 1,800 seconds, going on to Kemampuan Kuantitatif, and no question of it opening again |
| `late-start.json` | A candidate who starts 15 minutes after the opening meeting the first subtest with the 15 minutes its clock has left |

| Script of SKB CPNS | Shows |
|---|---|
| `scores.json` | A right answer scoring 5 and a wrong one 0, and SKB the sum, with the added test presented to nobody whose entry does not name it |
| `added-test.json` | The added psychological test met after SKB where the entry names it, scored by the weights of its options and outside the total |
| `stages.json` | The final score, 40% of an SKD score of 440 that the entry holds and 60% of an SKB score of 100, each as a share of its maximum: 44 of 100; and the SKD score as an outcome |
| `order-seed-1.json`, `order-seed-2.json` | Two attempts of other seeds meeting other questions first |
| `time-limit.json`, `additional-time.json` | SKB closed at 5,400 seconds, and at 7,200 with the 30 minutes the decree adds for a blind applicant |

| Script of UKBI Adaptif | Shows |
|---|---|
| `routing-upper.json`, `routing-lower.json` | Six of the ten points of Mendengarkan's first testlet leading to the second, twelve of twenty to the third, and seventeen of thirty past the fourth to Merespons Kaidah; five of the first ten leading there at once, and four of the seven of Merespons Kaidah's first to Membaca |
| `scores.json` | A right answer scoring 1, a correction 1 only with its wrong part and its correction both right, the 20 points of Paket 1 giving 326 on the scale and the predikat VI Marginal |
| `every-testlet.json` | A right answer scoring 1 and a wrong one 0 in each of the twelve testlets of Paket 1, whose 52 points give 482 on the scale and the predikat IV Madya |
| `packages.json` | A candidate of Paket 3 meeting Menulis and then Berbicara, and the marks of the two tasks of each making its score once given |
| `time-limit.json` | The first testlet of Merespons Kaidah closed at 300 seconds after it started, going on to Membaca |
| `writing-time.json` | The first text of Menulis closed at its 900 seconds, refusing an answer, while Menulis went on to the second |

| Script of JFT-Basic | Shows |
|---|---|
| `level-a1.json`, `level-below.json` | 24 right answers over the four sections giving 145 and A1, and 23 giving 80 and ＊, the total being the scaled score, with a question of Script opened again and its answer changed |
| `recording.json` | A recording of Listening Comprehension started by the candidate and played twice, and a third play refused |
| `no-return.json` | No question of an ended section opening again, and in Listening Comprehension no question left |
| `time-limit.json` | The test closed at 3,600 seconds, whichever section was open, and the answer given before counted |

| Script of JLPT | Shows |
|---|---|
| `pass.json` | 30 right answers of Language Knowledge・Reading giving 90 and 7 of Listening 19, its sectional pass mark, and 109 passing, with A, B, and C for the shares of right answers in Vocabulary, Grammar, and Reading |
| `sectional-fail.json` | 120 in Language Knowledge・Reading failing with 0 in Listening, below its sectional pass mark |
| `time-limit.json` | Language Knowledge (Vocabulary) closed at 1,200 seconds, going on to Grammar・Reading |

| Script of EPS-TOPIK | Shows |
|---|---|
| `pass.json`, `fail.json` | A right answer scoring 2.5, 24 of them giving 60, the pass mark of manufacturing, and 23 falling short |
| `listening-hold.json` | A question of Listening held while its recording plays twice, closed at 27 seconds, and none left opening again |
| `time-limit.json` | Reading closed at 1,500 seconds, going on to Listening |

| Script of PPPK | Shows |
|---|---|
| `scores.json` | Teknis scored 5 or 0, Manajerial, Sosial Kultural, and Wawancara scored by the weights 4 to 1, the score of each section, of Manajerial and Sosial Kultural together, `MSK`, and the total, with an answer changed, questions opened in any order, and the interview after the first part |
| `time-limit.json` | The first part closed at 7,200 seconds, the interview at 600 seconds after it, and the answers given before each counted |
| `additional-time.json` | The first part given 9,000 seconds and the interview 900, as the decree sets for a blind applicant |

| Script of UTBK SNBT | Shows |
|---|---|
| `scores.json` | A right and a wrong answer in each subtest and of each kind of question, Penalaran Umum the sum of its three groups, each subtest's score, and the total, with the practice counting for nothing |
| `time-limit.json` | The practice closed at 300 seconds, Pengetahuan dan Pemahaman Umum at 900 seconds after it started, and Literasi Ilmu Pengetahuan at 2,550, each going on to the next subtest, and the answers given before counted |
| `timed-group.json` | Penalaran Induktif closed at 600 seconds after it started, refusing an answer, while Penalaran Umum went on |

| Script of TBS LPDP | Shows |
|---|---|
| `scores.json` | A right answer scoring 1, a wrong one and a blank one 0, in questions opened in any order and one answered twice; each subtest's score and their sum |
| `minimum-time.json` | Penalaran Verbal not ended at 50 seconds and ended at 61; the page of instructions held for 60 seconds of its own, and the 2,400 seconds of Penalaran Kuantitatif started after it |
| `time-limit.json` | The three subtests closed at 1,800, 2,400, and 1,200 seconds, with the answers given before counted |

| Script of TKA | Shows |
|---|---|
| `scores.json` | A candidate who chose Fisika and Biologi meets those two subjects alone after the compulsory ones; a right answer of each kind of question, each subject's score, and the total, with the practice and the surveys counting for nothing; and a score of 725.00 with the predikat Istimewa, and one of 724.99 without |
| `time-limit.json` | Bahasa Indonesia closed at 4,500 seconds after it started and Fisika at 3,600, each going on to the next part, and the answers given before counted |
| `no-subject.json` | A candidate who chose no subject ends with Matematika |
| `subjects.json` | A right and a wrong answer in each of the 20 subjects to choose from, and the total their sum; one candidate chooses all 20 here, which no candidate of TKA does |
| `smk-subject.json` | A candidate of SMK/MAK who chose Fisika and Teori Kompetensi Kejuruan meets those two subjects alone |

| Script of TKA SD/MI and SMP/MTs | Shows |
|---|---|
| `scores.json` | A right answer of each kind of question, each subject's points and its score from 0 to 100, and the total, with the practice and the surveys counting for nothing |
| `time-limit.json` | The practice closed at 600 seconds and Matematika dan Numerasi at 4,500 seconds after it started, each going on to the next part |
| `predikat.json` | 29 right answers of 30 with the predikat Istimewa, and 28 without |
| `form.json` | A form of 73 questions drawn from the 133 items, one version of each question of Matematika dan Numerasi and Bahasa Indonesia, which stays the attempt's to its end |

| Script of TOEFL ITP | Shows |
|---|---|
| `scores.json` | A right answer scoring 1 and a wrong one 0, each section's points and scaled score, and the total, the scaled scores' sum times ten thirds rounded, with an answer changed and questions of Reading opened in any order |
| `time-limit.json` | Listening Comprehension closed at 2,100 seconds and Structure and Written Expression at 1,500 seconds after it started, each going on, and the answers given before counted |
| `no-return.json` | No question of Listening Comprehension opened once it ended |
| `recording.json` | A question's recording played once, and a second play refused |

| Script of IELTS Academic | Shows |
|---|---|
| `scores.json` | A right answer of each kind, the points of Listening's four parts and of Reading, the bands from their tables, a marker's bands of the two tasks of Writing, Task 2 counting twice, and the overall band, the mean of the three rounded to the nearest half, with a question of Reading opened again and its answer changed |
| `time-limit.json` | Listening closed at 1,800 seconds, Reading at 3,600 seconds after it started, and Writing at 3,600 seconds after it started |

| Script of TOEIC | Shows |
|---|---|
| `listening-reading.json` | Ten right answers of Listening giving 60 on its scale, 25 of Reading 115 on its own, and the total 175, for a candidate who chose the two |
| `speaking-writing.json` | The raters' marks making Speaking and Writing, each converted to 0 to 200, 14 points of Speaking giving 90 and full marks of Writing 200, for a candidate who chose them |
| `listening-order.json` | In Listening no question left opening again, and a recording played once |
| `time-limit.json` | Questions of Reading opened in any order and an answer changed, and Reading closed at 4,500 seconds |
| `writing-time.json` | Questions 1 to 5 of Writing closed together at 480 seconds, and an email at its own 600 |

| Script of IELTS General Training | Shows |
|---|---|
| `scores.json`, `time-limit.json` | As those of IELTS Academic, with the table of General Training Reading |

| Script of IELTS for UKVI | Shows |
|---|---|
| `scores.json`, `time-limit.json` | As those of IELTS Academic, for a candidate who chose the Academic form |
| `general-training.json` | A candidate of the General Training form meeting its Reading and its Writing, their bands, and the overall band |

| Script of TOEFL iBT | Shows |
|---|---|
| `routing-upper.json`, `routing-lower.json` | 12 of the 20 points of Reading's first module leading to the upper module, and 11 to the lower |
| `scores.json` | The points of both modules of Reading and of Listening, Writing's sentence built of its words and its two texts a marker scores, Speaking's answer a marker scores, each section's band from its table, and the overall band, the mean of the four rounded to the nearest half, with the paragraph of Reading's first module opened again and a word of it changed |
| `question-time-limit.json` | A question of Listening closed at its 54 seconds, refusing an answer, with Next going on and no earlier question opening again |
| `recording.json` | A question's recording played once, and a second play refused |
| `time-limit.json` | Reading's first module closed at 1,260 seconds and its second 540 seconds after it started, no question of the first opening again, and Build a Sentence closed at 360 seconds after Writing started, going on to the email |

| Script of PTE Academic | Shows |
|---|---|
| `scores.json` | The personal introduction answered and counted nowhere; each kind of question answered, a right part of an answer giving a point, a wrong option or word taking one back and never more than the answer has; the traits of the spoken and the written answers marked, those of an answer without a point for its content or its form counting for nothing; a question of two skills giving its points to both; and the overall score and those of the four skills, each from its table |
| `question-time-limit.json` | A summary of a text closed at its 600 seconds, refusing an answer, with Next going on and no earlier question opening again |
| `recording.json` | A question's recording played once, and a second play refused |
| `time-limit.json` | Speaking and Writing closed at 5,040 seconds, Reading 1,380 seconds after it started, and Listening 1,860 seconds after it started, each going on to the next, no question of an ended part opening again |

## Coverage matrix

`coverage-matrix.md` names each testing programme that Provatia simulates, every demand of it `met`, and lists for any other the demands not met; it states whether every practice demand is met. Its table of verdicts has a row for each demand and a column for each programme and one for practice demands: a cell holds the verdict, `no run` where no verdict judges a demand the programme makes, and nothing where the programme makes none. The demands outside a simulation, those met with an exception, what the [test templates](#test-templates) leave out, and the placeholders of each format sheet, those sharing a reason in one row, stand apart. It is the statement of what the simulations cover, kept current by the check; what the owners' material did not show is [below](#what-the-owners-material-did-not-show).

Its table "Written or imported" states what of each reference simulation staff write themselves, what its [test templates](#test-templates) bring, and what only its import does. The assessment platform says so: the matrix has it read each question and write it again, has it fill each template with the questions, and compares both with the package. Titles are left out, since a template words its own. Whether questions are read is asked without their weights of item response theory, which have a row of their own. What an examination states, such as its rank, its cohort scores, and more time for a candidate, is not of the package. The check fails on an element or attribute of a test that no row concerns, so a new one is given its row in `tools/provatia-programmes/src/authoring/`.

## Reference simulation

A QTI content package that shows that the form of a testing programme runs on Provatia, and holds nothing of its owner: its questions teach nothing.

A question has the shape of the task it stands for: what is given, the interaction, how many gaps or options, what a candidate is told of the answer, what it shares with other questions, and how it scores. Its words alone are plain.

| File | Holds |
|---|---|
| `test.xml` | The sheet's parts in order, each nonlinear unless the sheet says linear, submitted together, showing its items' correct responses and feedback after the test, and with its time limit, and a part that is `chosen` presented only where the context variable `CHOSEN_PARTS` names its identifier, and to nobody where it is NULL, and the upper and lower parts of a router presented only where the points of its sections reach its least or fall short of it; their sections, each with its own time limit where the sheet gives one, and each question with its own; every time limit that ends on a question answered by speaking allowing late submission; for each section with a maximum an outcome named by its identifier, the sum of its items' scores, or of those of their traits, an item's only where each decisive one has points, each weighted where the sheet gives weights, one for each score of several sections, and, for each of those with a conversion, its score on the scale, named by its identifier and `_SCALED`, from an interpolation table of the conversion's rows; the total, `SCORE`, by the sheet's rule; NULL, once every other is set, for each of those of the sections of `chosen` parts alone, and for the total of them alone, where the candidate chose none of those parts, so that a part not presented has no score and no level; and, where sections, scores, or the total have thresholds, `PASS`, true when each reaches its own, on its scale where it has one; the final score across `stages`, from a context variable of each earlier stage; the questions of a `shuffled` section in an order of each attempt's own; for each question of a section of `parallelForms`, a section the candidate does not see that selects one of its versions; each level of the `levels`, from an interpolation table of its rows; and, where the sheet states a `cohortScore`, for each score of several sections and each other section with a maximum an outcome named by its identifier and `_COHORT`, which the assessment platform writes as the cohort score below and the kernel does not compute |
| `items/<section>-<n>.xml` | The item whose first question is the `n`-th of the section, or `items/<section>-<n>-<v>.xml` its `v`-th version in a section of `parallelForms`, each version the same. Its title is `Soal nomor` and its number through the test, or its first and last, which its prompt repeats in Indonesian, and it is answered as its kind below; a choice labels its options `A`, `B`, and so on, by the class `qti-labels-upper-alpha`. An item of several questions gives each its points. It scores as the sheet's scoring says, with nothing correct and no score in a section that counts for nothing, and holds an explanation, `Pembahasan soal nomor` and its number, as feedback that shows after the test. Where the cohort score is `irt_2pl`, a question that an ability is estimated from declares `IRT_A`, its discrimination, 1, and `IRT_B`, its difficulty, from -2 in the first item to 2 in the fifth and round again, which no owner publishes |
| `images/figure.svg` | The figure of the questions that show one |
| `images/circle.svg`, `square.svg`, `triangle.svg`, `cross.svg` | The options of the questions whose options are figures |
| `media/recording.wav`, `media/recording-after-<s>.wav` | The recording of the questions and the parts that play one: 10 seconds of a tone that sounds and rests by turns, after `s` seconds of silence where the sheet states `silentSeconds` |
| `stimuli/<section>-<n>-<what>.xml` | The stimulus of a group of questions whose first is the `n`-th of the section, to which each of them refers: their `passage`, `recording`, or `schedule`, in words written for this repository |
| `stimuli/<part>-recording.xml` | The stimulus that holds the one recording of a part, to which each of its questions refers: it starts by itself and offers no control that would pause it or play it again |
| `modules/recording.js` | The module of the recording interaction, for a player that does not run its own: it records nothing, and says so |
| `imsmanifest.xml` | The manifest of them all |

Beside the package, `write` writes `cohort-scores.json` where the sheet states a `cohortScore`: the `cohort_scores` that an examination of the simulation states, as the [platform API](../docs/platform-api/results.md#cohort-scores) takes them, one for each outcome `_COHORT`. A `standardised` one standardises the section's or the score's points; an `irt_2pl` one estimates the ability from the items of its section alone, or, for a score of several sections, from those of the whole test, and none for a score that a marker gives. Each is placed on the sheet's mean and standard deviation. The browser runs give them to the examination before its publication.

| Kind | The `n`-th question of a section |
|---|---|
| `choice` | One of the sheet's options, `A` on: the correct option, or the best weight, is `A` in the first item, `B` in the second, and so on round |
| `multipleChoice` | Every correct option of four, `A` to `D`: two are correct, the first `A` in the first item, `B` in the second, and so on round, and the next one after it. In an item of several questions, as many options as those are correct, and no more can be chosen. Where the kind states its `answers`, that many are correct |
| `match` | A table of three statements, `P1` to `P3`, each answered `Benar` or `Salah`: the first is `Benar` in the first item, `Salah` in the second, and so on, and each next statement the other |
| `matching` | A table with a row for each question of the item, each given one of the columns, the entries of the list; the first row's is the `n`-th entry, and each next row's the entry after it |
| `headings` | A list of headings, more than the questions of the item, each moved to the gap of a paragraph; correct as in `matching` |
| `textEntry` | A gap filled in with a whole number: `n` |
| `completeText` | Notes with a numbered gap for each question of the item, filled in with a word or two or a number |
| `completeWords` | A paragraph whose first sentence is whole and in which every second word after it lacks its second half, ten words in all; each gap shows a dash for each missing letter until the candidate types |
| `buildSentence` | A first speaker's sentence, and a reply into whose five gaps five of six words are moved; right only where every gap is |
| `dropDowns` | A text of five gaps, each filled from a list of four words of its own |
| `wordBank` | The same text, into whose five gaps five of eight words are moved |
| `typedWords` | The same text, which is heard, its five missing words typed as they are spelled |
| `order` | Five paragraphs, moved from the order they are shown in to that of the text: a point for each two that follow one another there as in the text |
| `wrongWords` | A transcript in which each word can be marked, five of them not those that are heard |
| `dictation` | A sentence of eight words that is heard and typed: a point for each word that the answer holds, wherever it stands and whatever the case of its first letter |
| `wrongPart` | The wrong one of the four underlined parts of a sentence, `A` in the first item, `B` in the second, and so on round |
| `extendedText` | A text written, which a marker scores, once or by its traits; its words counted where the sheet says so, by the class `qti-counter-up` and `data-counter-unit="words"`, and its text kept in its box by `data-clipboard="interaction"` |
| `correction` | The wrong part of a sentence, of two found as hottext, `A` in the first item, `B` in the second, and so on round, and its correction, one of four options, the next label round: right only where both are |
| `spokenAnswer` | An answer spoken, through the recording interaction `urn:provatia:interaction:recording` with its seconds of preparation and response, which a marker scores, once or by its traits. The player starts the preparation once the recording that asks for the answer has been heard. One whose `material` is an `introduction` is titled `Perkenalan diri` and stands for no question, as `instructions` do |
| `instructions` | A page that asks for no answer, titled `Petunjuk`, in a section that holds nothing else and does not count. It stands for no question, and so has no number ([interpretation INT-124](../conformance/interpretations.md#int-124-how-many-questions-an-item-stands-for)) |

An outcome that a marker sets is externally scored: `SCORE`, by `human`, or each trait's own, by `externalMachine`, which a program of the organisation or a person gives ([Marking](../docs/platform-api/marking.md)). A rubric tells the marker which traits are decisive, and the test adds the traits of a response only where each of these has points. Where the parts of a question score by themselves, one marked or chosen wrongly takes back the points the sheet gives an incorrect answer, and the question never has less than 0.

A question that plays a recording begins with a media interaction that starts it by itself and plays it once, or as its `plays` and `startedBy` say, playing again by itself while plays remain where it starts by itself, whose plays the response `PLAYS` counts. A question with a `text` shows a sentence written for this repository in that language before its interaction, and one whose `directions` are `en` gives its prompt in English with a catalog card of keyword translation into Indonesian.

## Test templates

A test template is the test of a testing programme without its questions, which an author fills with their own (`specs/platform/test-templates`). `write` writes the templates to `crates/provatia-platform/src/content/test_templates/written/`, from which the assessment platform takes them: `<id>.xml`, the test of each; `templates.json`, what an author reads of them; `instructions.xml`, the page of instructions that they hold; and `mod.rs`, which takes all of it in.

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
| A page of instructions | Kept in its place, with its least time, as a section of 0 questions; the page is the same in every template |
| Another section that does not count, such as practice or a survey | Left out |
| `parallelForms` | One version of each question |
| The items of a section | None; where each question has a weight or a time of its own, a reference for each, whose `href` names no file |
| A score, a level, or a label a candidate reads, of a section left out | Left out, and so is a total that combines nothing kept; a total of every section is of those kept |
| A cohort score by `irt_2pl` | `standardised`, since an author's questions carry no parameters |
| A `correction` | A question of one right answer |

`cargo test --package provatia-programmes` fills each template with the questions of the reference simulation and takes it beside that, input by input, as every script of the programme says. A template gives each score that a script states of the parts it has; what the templates leave out stands in the coverage matrix, with the reason.

## What the owners' material did not show

| Testing programme | Not read | Why |
|---|---|---|
| SKD CPNS | BKN's CAT simulation, `https://cat.bkn.go.id/simulasi` | It asks for an account and a captcha |
| SKD CPNS | The FAQ of SSCASN, `https://sscasn.bkn.go.id/faq` | Its page is drawn by a script and served no text |
| SKD CPNS | Keputusan Menteri PANRB Nomor 321 Tahun 2024, of the previous edition | The PDF is a scan without text |
| SKD CPNS | BKN's videos of the technical briefing and of the live score | Videos were not watched |
| TKA | The question screens of Ayo Coba TKA | They open only after a login, which was not made |
| TKA | Its installer for schools without a connection | Its download did not finish |
| TOEFL ITP | The Bring Your Own Proctor procedures for a test at home | The administering institution hands them out, and ETS publishes no copy |
| TOEFL ITP | A tutorial or a description of the screens of the digital Level 1 and Level 2 | None was found on ETS's hosts |
| TOEFL ITP | The interactive sample of the Speaking test | A web application that was not run; its transcript was read |
| TOEFL ITP | A practice test of Level 2 | ETS sells it, and publishes no free copy |
| IELTS Academic | The British Council's pages on highlighting and notes | They redirect to the page of IELTS on computer, and survive only as its videos |
| IELTS Academic | The guides that the page for organisations links under `ielts.org/cdn/ielts-guides/` | They answer 404; copies under `ielts-downloadable-assets/` were read |
| IELTS Academic | The single-task samples, the practice test of Writing on Paper, the Speaking sample tasks, and IELTS Ready | Not opened; IELTS Ready is behind an account |
| IELTS Academic, General Training, and for UKVI | `takeielts.britishcouncil.org`, on 21 and 22 December 2026 | It answered no request; its copy of 12 December 2026 in the Internet Archive was read |
| TOEFL iBT | The online practice tests | They open with an agreement not to disclose or otherwise use their questions, instructions, or other material, which recording their screens here would be; the agreement was not accepted, and the sheets rest on ETS's public documents |
| TOEFL iBT | The interactive sample | A web application that was not run |
| TOEFL iBT | The flyer for students, "Test at a Glance", and the lesson plan of Speaking | Their PDFs hold no text |
| PTE Academic | The screens of the test | Pearson's guides of tips picture some; no tutorial of the test was found, and its practice tests are behind an account |
| PTE Academic | Pearson's videos | Videos were not watched |
| PTE Academic | The weight of a question, the table from points to 10 to 90, and the Skills Profile | Pearson says that its points and its scores differ, and publishes neither; the sheet holds placeholders, and leaves the profile out |
| TKA | The booklet that invigilators read aloud | Not found online |
| TBS LPDP | The points of an answer, the greatest score, and the least score that passes | No document of LPDP read gives them; the sheet holds placeholders |
| TBS LPDP | The least time of each subtest | The guide says that each has one; its pictures give 5 minutes for the try-out and more for a test of 40 questions, and the sheet holds a placeholder |
| TBS LPDP | The screens as they are today | The guide's pictures are of 2022, of 2024, and without a date, and some are of another test |
| TBS LPDP | The guide of Tahap 2 of 2026 | It stands in the account of each applicant; the sheets rest on that of Tahap 1 |
| TBS LPDP | The help site `bantuan.lpdp.kemenkeu.go.id` | Its certificate is of another host, so it was not opened |
| UTBK SNBT | The question screen of the practice site of 2025 | The Internet Archive holds only its redirections, and the site no longer answers |
| UTBK SNBT | The owner's videos of the conduct of UTBK | Videos were not watched |
| UTBK SNBT | The participant card and the account | They are behind an account |
| UTBK SNBT | Whether Literasi Ilmu Pengetahuan of 2027 has one score or two | The certificate of 2026 gives Literasi dalam Bahasa Indonesia two, Saintek and Soshum, and no document of 2027 shows a certificate |
| Seleksi Kedinasan | The number of questions, the time, and the scoring of TPA, TBI, and the psychological test of PKN STAN | No document of PKN STAN read gives them; the sheet holds placeholders |
| Seleksi Kedinasan | The screens of the further tests of each school | No document of a school read shows them |
| SIMAK UI | The question screen, the movement within a subtest, and the end | No page of Universitas Indonesia read shows them; its simulation is behind the applicant's account |
| SIMAK UI | How the scores of the subtests make the result | Only behind the applicant's account at `enrollment.ui.ac.id`; the total is a placeholder |
| UKBI Adaptif | The questions of the two public samples, `https://ukbi.kemendikdasmen.go.id/simulasi` | They open past a form that asks for a name, a profession, and an answer to a check against automated readers; the start page names three sections, of 20 questions in all and of 30 for a deaf candidate, and a summary of results at the end |
| UKBI Adaptif | The screens of the test, its time, and the movement between sections | No page of Badan Bahasa read shows them |
| UKBI Adaptif | The questions of each testlet, the rule that leads from one to the next, and the parameters of its items | Badan Bahasa names multistage adaptive testing, the four testlets of each adaptive section, and item response theory, and no more; the sheet holds placeholders |
| JFT-Basic | The "Operating Guide" video | Videos were not watched |
| JFT-Basic | The real test screen | Only the images of the samples and the owner's slides were read |
| JLPT | Every page of `jlpt.jp` | The site was closed for maintenance from 19 December 2026, and still on the 24th; its pages were read in the Internet Archive's copies of December 2025 to October 2026 |
| JLPT | The sample booklets of N4 to N1 | Not opened; furigana are stated of N5 alone |
| EPS-TOPIK | The Open Test files and the attachments of KP2MI's announcements | The links of the first run scripts; the second are the schedules of candidates and a guide to printing the card, by their names, and were not opened |
| EPS-TOPIK | Whether the tablet shows a score at the end of the real test | HRD Korea's demonstration shows none; the manual of the tablet's application, under Unconfirmed, shows an end with a score to view and one without |
| EPS-TOPIK | The screens of the tablet itself | HRD Korea shows the demonstration of the test on a computer alone, from which the sheet takes a final answer, a Listening that moves on by itself, and an end once every question is answered |
| TOEIC | ETS's own screens of the computer form of Listening and Reading | Only ETS Global's handbook describes them |
| TOEIC | A handbook of 2026 on a host of ETS | A Czech university keeps the handbook of ETS EMEA of 8 July 2026, which says the same of every screen the sheet cites; the sheet cites the one of 20 August 2025, which ETS hosts |
| TOEIC | How the first unit of the adaptive version leads to the second, and a shorter TOEIC 4-Skills | The handbook gives no rule; the shorter test, announced for August 2026, is told of by test centres and news alone |
| SKB CPNS | A screen of the score of SKB | No document of BKN read shows one apart from that of SKD |
| SKB CPNS | The number of questions, the time, and the scoring of a psychological test an agency adds | Kementerian PANRB names the test and its weight alone; the sheet holds placeholders |
| PPPK | The decree of the selection of Sekolah Rakyat of 2026 | Not found in the legal database of Kementerian PANRB, whose search is drawn by a script |
| PPPK | The annex of Keputusan Menteri PANRB Nomor 652 Tahun 2023 with Teknis thresholds by job | Its scan lost the text in recognition |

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

Facts found only outside the owners' documents. None is a value of a sheet or makes a demand.

| Testing programme | Fact | Found in |
|---|---|---|
| SKD CPNS | A button "Ragu-ragu" that marks a question as doubtful | Tutoring and news sites |
| SKD CPNS | BKN's simulation is the same as the test | News sites |
| PPPK | The application closes by itself at the time limit | A news site, 2022 |
| UTBK SNBT | Login by participant number and NISN, a tutorial, white and green boxes in the list of questions, a stop at the time limit, and no early end | A rules sheet of one Pusat UTBK, whose author is not named |
| UTBK SNBT | Scoring by item response theory, and no points taken for a wrong answer | News and tutoring sites |
| TKA | The scale of 200 to 800 of 2026 from a two-parameter logistic model | News reposted by a unit of the ministry |
| TKA | A button "Ragu-ragu", a list of white and blue boxes, the time at the top, and "Selesai" on the last question | A news site's walk through the simulation of the Asesmen Nasional |
| EPS-TOPIK | On the tablet: Reading and Listening in one list of 40 questions with Previous and Next, answered ones in blue; a recording that the candidate starts and hears twice in a row, with no other question open while it plays; an image enlarged with two fingers; the answers submitted from 30 minutes after the start, and by themselves at the end of the time | The manual of the examinee's application, © 2022 of its maker NSDevil, on the site of Sri Lanka's bureau of foreign employment, `slbfe.lk` |
