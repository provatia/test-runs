# Coverage matrix

Which demands of each testing programme, and which practice demands, Provatia meets, and what staff write themselves of each reference simulation. `cargo run --package provatia-programmes -- write` writes it from the sheets, `demands.json`, the verdicts, and `templates.json`, which [the README](README.md) describes.

## Testing programmes

In every simulation the questions are plain words, the pictures simple shapes, and the recordings tones, since none holds material of an owner; what to do at a question is said in Indonesian, also where the real test says it in another language, which JFT-Basic alone shows too; and a candidate is told which values are the simulation's estimates, but for the number of versions of a question. The table says how each differs from the real test besides; what an owner does around the test stands under [Outside a simulation](#outside-a-simulation), and what its report gives besides under [Scores left out](#scores-left-out).

| Testing programme | Edition simulated | Simulated | Demands not met | How the simulation differs from the real test |
|---|---|---|---|---|
| EPS-TOPIK | EPS-TOPIK on a tablet, as HRD Korea and KP2MI describe it for the rounds of 2026 | yes | — | its pass mark is that of manufacturing, 60, while the other sectors have 45 and the special case of fishery 30; the test of colour vision that follows the real one is left out; staff choose whether the score is shown at the end, since no document says whether the tablets of Indonesia show it; another question may be opened while a recording plays, which stops it and uses up that play |
| IELTS Academic | IELTS Academic on computer, as ielts.org states it in December 2026 | yes | — | there is no Speaking, so the overall band is the mean of the other three; the bands of Listening and Reading follow the averages that IDP publishes, from which the table of each real version varies slightly; every kind of question of Listening and Reading appears, while the real test varies them; the clock warns once, at the minutes before the end that staff set, while IDP names 10 and 5 |
| IELTS for UKVI | IELTS for UKVI on computer, in its Academic or its General Training form, as the partners state it in December 2026 | yes | — | there is no Speaking, so the overall band is the mean of the other three; the bands of Listening and Reading follow the averages that IDP publishes, from which the table of each real version varies slightly; every kind of question of Listening and Reading appears, while the real test varies them; the clock warns once, at the minutes before the end that staff set, while IDP names 10 and 5 |
| IELTS General Training | IELTS General Training on computer, as ielts.org states it in December 2026 | yes | — | there is no Speaking, so the overall band is the mean of the other three; the bands of Listening and Reading follow the averages that IDP publishes, from which the table of each real version varies slightly; every kind of question of Listening and Reading appears, while the real test varies them; the clock warns once, at the minutes before the end that staff set, while IDP names 10 and 5 |
| JFT-Basic | JFT-Basic from August 2026, which assesses A1, A2.1, and A2.2 | yes | — | the score rises evenly with the right answers, while the real one allows for how hard the questions were; the questions differ between candidates in Listening Comprehension alone, and in the real test in every section; the right answers of each section stand beside the score at once, while the real test sends their percentages within 5 business days |
| JLPT N5 | the JLPT at level N5, as its owners describe it in December 2026 | yes | — | it is taken on a screen, and the real test on paper and a mark sheet, with breaks between its sections; N5 is the only level simulated; the score rises evenly with the right answers, while the real one follows which questions were answered right; a section left empty gives 0 points, while whoever misses one of the real test gets no score; the examples that open each kind of question in Listening are left out |
| PPPK | the PPPK selection of the budget year 2024 for general and technical jobs, from Keputusan Menteri PANRB Nomor 347 Tahun 2024 | yes | — | it has the form of 2024, in which the rank alone decides who passes, while the regulation of November 2026 lets the next decree set least scores; it stands for a job with 90 questions of Kompetensi Teknis, of which each has one right answer, while Pengelola Umum Operasional has 45, and teachers of regional agencies have answers worth 1 to 5; the points that a teacher's certificate gives are not added; every candidate has the same questions, in an order of their own, while the real ones differ between neighbours; the board shows each result as its attempt ends, by entry number without the candidate's name, and no value of an attempt in progress |
| PTE Academic | the PTE Academic taken after 7 August 2025, with Summarize Group Discussion and Respond to a Situation | yes | — | the scores rise evenly with the marks, while Pearson adjusts these in ways it does not publish; every question after the introduction counts, while the real test holds some that do not, unmarked; a marker, or a program that the organisation chooses, scores what is written and spoken in place of Pearson's; the tone sounds before every spoken answer, also where the original has none, and the recording ends at its time or when the candidate goes on, and at no silence |
| Seleksi Kedinasan | Seleksi Kedinasan of the budget year 2026, from Peraturan Menteri PANRB Nomor 13 Tahun 2026 and Keputusan Menteri PANRB Nomor 406 Tahun 2026, with the Seleksi Lanjutan of PKN STAN of 2026 | yes | — | every candidate has the same questions, in an order of their own, while the real ones differ between neighbours; the further tests are those of PKN STAN alone; how many questions they have, their time, and their scoring are estimates; the further tests follow SKD at once, while PKN STAN holds them on a later day for those it admits; a candidate ends the break between the further tests when they are ready, while that of PKN STAN lasts from 11.40 to 13.30; the board shows each result as its attempt ends, by entry number without the candidate's name, and no value of an attempt in progress |
| SIMAK UI Pascasarjana | the graduate test of Universitas Indonesia, SIMAK Pascasarjana Gelombang 3 for 2026/2027; the test for undergraduate and vocational programmes is another | yes | — | it is the graduate test, and the one for undergraduate and vocational programmes, of 130 questions in 165 minutes, has no simulation; the total adds the points of the subtests, since Universitas Indonesia does not publish how they make the result; how many options a question has, and how the 50 questions of Reading divide among texts, are estimates; a part closes later for a candidate by their additional time for it, and by the time their attempt was suspended or granted in it or stayed in earlier parts past their close |
| SKB CPNS | SKB CPNS of the budget year 2026, from Keputusan Menteri PANRB Nomor 674 Tahun 2026, with the psychological test that BPKP adds | yes | — | it stands for a job with 100 questions, while one of mostly calculation has 80; of the further tests that agencies add it holds a psychological test like BPKP's, whose questions, time, and scoring are estimates; the 10% that some applicants from the selection of KDKMP and KNMP are given is left out; every candidate has the same questions, in an order of their own, while the real ones differ between neighbours; the board shows each result as its attempt ends, by entry number without the candidate's name, and no value of an attempt in progress |
| SKD CPNS | SKD CPNS of the budget year 2026, from Keputusan Menteri PANRB Nomor 674 Tahun 2026 | yes | — | every candidate has the same questions, in an order of their own, while the real ones differ between neighbours; the thresholds are those of the general need; the board shows each result as its attempt ends, by entry number without the candidate's name, and no value of an attempt in progress |
| TBS LPDP | the Tes Bakat Skolastik of Beasiswa LPDP Tahap 1 Tahun 2026 | yes | — | a right answer gives 1 point and any other 0, since LPDP does not publish its scoring; a candidate can end a subtest once half its time is over, where LPDP has a least time that it does not publish; the candidate may end the part with questions flagged; the last warning comes with a minute left; from then on the time is shown, also where the candidate hid it, and counts each second |
| TKA SMA/MA and SMK/MAK | TKA 2026 for SMA/MA and SMK/MAK, from Keputusan Menteri Pendidikan Dasar dan Menengah Nomor 56 Tahun 2026 and the schedule of Pusmendik | yes | — | the four days are one test, with one practice at its start; the scores rest on how hard the simulation takes each question to be, while the ministry's rest on answers it has measured; a question of several answers gives its point only when all are right, since the ministry does not publish its scoring; the 25 questions of each chosen subject are what news tells, and the two subjects come in the order of the ministry's list |
| TKA SD/MI and SMP/MTs | TKA 2026 for SD/MI and SMP/MTs, from Keputusan Menteri Pendidikan Dasar dan Menengah Nomor 56 Tahun 2026 | yes | — | the two days are one test, with one practice at its start; a question of several answers gives its point only when all are right, since the ministry does not publish its scoring; each question has two versions, while each district decides how many forms it has |
| TOEFL iBT | the TOEFL iBT test updated from 21 January 2026 | yes | — | the bands rise evenly with the points, while ETS allows for how hard the questions were; 12 of the 20 points of a first module lead to the harder second one, where ETS does not publish how many do; questions that do not count open both Reading and Listening, while the real test has them in one of the two; the time of each question of Listening, and that of Build a Sentence, are estimates; a marker scores what is written and spoken in place of ETS's program |
| TOEFL ITP Level 1 | TOEFL ITP Level 1, on paper or digital, as ETS's Test Content page and its handbook of 2025 state it | yes | — | Level 1 is the only level simulated; the scores follow the two practice tests that ETS publishes, while each real form has a table of its own; all 140 questions count, while some of the real test may not |
| TOEIC | the TOEIC Listening and Reading test of 200 questions, and the computer-delivered TOEIC Speaking and Writing tests, as ETS's handbooks of 2025 and 2026 state them | yes | — | the scores follow those that ETS's studies give, while each real form has a table of its own; the time of each question of Listening is that of recorded samples, since ETS does not publish it; after a spoken answer a candidate goes on themselves, while the real test goes on by itself; Question 11 of Speaking gives 45 seconds to prepare, as two documents of ETS do, while a third gives 15; the adaptive form of Listening and Reading is left out |
| UKBI Adaptif | UKBI Adaptif as Badan Bahasa's pages state it in December 2026 | yes | — | the questions follow a candidate's answers by a rule of the simulation, which never leads back to an easier level; each group of questions has a time of its own, while one time covers a section of the real test; each question has a page of its own, while those of a testlet share one in the real test; the recordings start by themselves, while a candidate starts those of the real test; the line from right answers to scores, and the points of what is written and spoken, are estimates |
| UTBK SNBT | UTBK SNBT 2027 | yes | — | the scores compare a candidate with the others of the examination, since Panitia SNPMB does not publish its rule; how many questions have each form, and how long the texts are, are estimates; Literasi Ilmu Pengetahuan gives one score, where the certificate of 2026 gives two for the subtest that it replaces |

Every practice demand is met.

## Verdicts

| Demand | EPS-TOPIK | IELTS Academic | IELTS for UKVI | IELTS General Training | JFT-Basic | JLPT N5 | PPPK | PTE Academic | Seleksi Kedinasan | SIMAK UI Pascasarjana | SKB CPNS | SKD CPNS | TBS LPDP | TKA SMA/MA and SMK/MAK | TKA SD/MI and SMP/MTs | TOEFL iBT | TOEFL ITP Level 1 | TOEIC | UKBI Adaptif | UTBK SNBT | Practice |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `admission-closes` | met | met | met | met | met | met | met | met | met | | met | met | | met | met | met | met | met | met | | |
| `answered-count-always-shown` | met | | | | | | met | | met | | met | met | | | | | | | | | |
| `attempt-paused-by-invigilator` | | | | | | | | | | | | | met | | | | | | | | |
| `audio-played-at-most-twice` | | | | | met | | | | | | | | | | | | | | | | |
| `audio-plays-twice-once-started` | met, except: another question may be opened while a recording plays, which stops it and uses up that play | | | | | | | | | | | | | | | | | | | | |
| `cancel-scores-at-end` | | | | | | | | | | | | | | | | met | | | | | |
| `candidate-photo-at-check-in` | | met | met | met | met | | met | met | met | | met | met | | met | met | met | | met | | | |
| `chosen-subjects-per-candidate` | | | met | | | | | | | | met | | | met | | | | met | met | | |
| `confirm-before-end` | met | | | | met | | met | | met | | met | met | met | | | | | | | | |
| `content-hidden-until-start` | | | | | | | met | | met | | met | met | | | | | | | | | |
| `contrast-and-text-size-for-every-candidate` | | met | met | met | | | | | | | | | met | | | | | | | | |
| `correct-answer-of-each-question` | | | | | | | | | | | | | | | | | | | | | met |
| `decisive-traits` | | | | | | | | met | | | | | | | | | | | | | |
| `device-check-before-start` | met | met | met | met | met | | | met | | | | | | | | met | | met | met | | |
| `different-items-per-examination` | | | | | | | | | | | | | | met | | | | | | met | |
| `directions-in-candidates-language` | | | | | met | | | | | | | | | | | | | | | | |
| `end-only-when-all-answered` | | | | | | | met | | met | | met | met | | | | | | | | | |
| `examination-report` | | | | | | | met | | met | | met | met | | met | met | | | | | | |
| `explanation-of-each-question` | | | | | | | | | | | | | | | | | | | | | met |
| `extra-time-per-part` | | | | | | | met | | | | met | met | | | | | | | | | |
| `flag-for-review` | | met | met | met | met | | | | | | | | met | | | | | met | | | |
| `flags-cleared-before-the-end` | | | | | | | | | | | | | met, except: the candidate may end the part with questions flagged | | | | | | | | |
| `form-to-blueprint-recorded` | | met | | met | met | | | | | | | | | | met | | | | | | |
| `free-movement-within-a-part` | met | met | met | met | met | | met | | met | | met | met | met | | | met | met | met | | | |
| `furigana-shown` | | | | | | met | | | | | | | | | | | | | | | |
| `highlight-and-notes` | | met | met | met | | | | | | | | | | | | | | | | | |
| `identity-check-before-start` | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | | met | |
| `identity-confirmed-before-start` | met | | | | met | | met | | met | | met | met | met | met | met | met | | | | | |
| `instructions-before-the-next-part` | | | | | | | | | | | | | met | | | | | | | | |
| `kinds-of-question` | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | |
| `level-from-score` | | met | met | met | met | met | | | | | | | | met | met | met | | met | met | | |
| `live-score-board` | | | | | | | met, except: the board shows each result as its attempt ends, by entry number without the candidate's name, and no value of an attempt in progress | | met, except: the board shows each result as its attempt ends, by entry number without the candidate's name, and no value of an attempt in progress | | met, except: the board shows each result as its attempt ends, by entry number without the candidate's name, and no value of an attempt in progress | met, except: the board shows each result as its attempt ends, by entry number without the candidate's name, and no value of an attempt in progress | | | | | | | | | |
| `make-up-examination` | | | | | | | | | | | | | | met | met | | | | met | | |
| `marker-scored-response` | | met | met | met | | | | met | | | | | | | | met | | met | met | | |
| `microphone-tone-and-silence` | | | | | | | | met, except: the tone sounds before every spoken answer, also where the original has none, and the recording ends at its time or when the candidate goes on, and at no silence | | | | | | | | | | | | | |
| `minimum-time-of-a-part` | met | | | | | | | | | | | | met | | | | met | | met | | |
| `move-on-confirmed-when-unanswered` | | | | | met | | | | | | | | | | | | | | | | |
| `multistage-adaptive` | | | | | | | | | | | | | | | | | | | met | | |
| `neighbours-see-different-items` | | | | | | | met | | met | | met | met | | | | | | | | | |
| `no-links-out-of-attempt` | | | | | | | | | | met | | | | | | | | | | | |
| `no-rank-when-terminated` | | | | | | | | | | | | | | | | | | | | met | |
| `no-report-when-terminated` | | | | | | | | | | | | | | | | | met | met | | met | |
| `no-return-to-ended-part` | | | | | met | | | met | met | met | | | met | | | met | met | met | | | |
| `no-return-to-previous-question` | | | | | met | | | met | | | | | | | | met | | met | | | |
| `no-scores-without-an-answer` | | | | | | | | | | | | | | | | met | | | | | |
| `non-latin-scripts-shown` | met | | | | met | met | | | | | | | | | | | | | | | |
| `overall-from-part-scores` | met | met | met | met | met | met | met | | met | | met | met | | | | met | met | met | | | |
| `part-score` | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | |
| `part-scores-shown-to-candidate` | | met | met | met | met | met | met | met | met | | | met | met | met | met | met | met | met | | met | |
| `points-for-each-right-part` | | | | | | | | met | | | | | | | | | | | | | |
| `practice-before-test` | | | | | | | | | | | | | | met | met | | | | | met | |
| `preparation-then-response` | | | | | | | | | | | | | | | | | | met | met | | |
| `proctoring-service-linked` | | | | | | | | | | met | | | | | | | | | | | |
| `question-counts-for-two-skills` | | | | | | | | met | | | | | | | | | | | | | |
| `question-held-to-its-end` | | | | | | | | | | | | | | | | | | met | | | |
| `question-list-marks-answered` | met | met | met | met | met | | met | | met | | met | met | met | | | | | met | | | |
| `question-list-shows-chosen-option` | | | | | | | met | | met | | met | met | met | | | | | | | | |
| `quota-cut-by-rank` | met | | | | | | | | met | | | met | | | | | | | | | |
| `rank-among-candidates` | met | | | | | | met | | met | | met | met | | | | | | | | | |
| `rank-shown-to-candidate` | | | | | | | | | | | | | | | | | | | | | met |
| `reading-time-before-recording` | | | | | | | | met | | | | | | | | | | met | | | |
| `recording-continues-across-questions` | | met | met | met | | met | | | | | | | | | | | | | | | |
| `recording-plays-once-by-itself` | | | | | | | | met | | | | | | | | met | met | met | met | | |
| `remaining-time-shown` | met | met | met | met | met | | met | met | met | | met | met | met | | | met | | met | met | | |
| `report-downloaded-by-candidate` | | | | | | | met | met | met | | met | met | met | | | met | | met | met | met | |
| `report-printed-by-staff` | | | | | | | | | | | | | | met | met | | | | | | |
| `report-verified-by-code` | | | | | | | met | met | met | | met | met | | met | met | | | met | | | |
| `response-marked-by-a-program` | | | | | | | | met | | | | | | | | | | | | | |
| `result-lookup-by-number` | | met | met | met | | | | | | | | | | met | met | | | | | | |
| `results-released-later` | met | met | met | met | | met | | met | | met | | | | met | met | | met | met | | met | |
| `scaled-ability-at-completion` | | | | | | | | | | | | | | | | | | | met | | |
| `scaled-score-from-a-table` | | met | met | met | met | met | | met | | | | | | | met | met | met | met | met | | |
| `score-at-end-equals-published` | | | | | | | | | met | | | met | | | | | | | | | |
| `score-by-option-weight` | met | | | | | | met | | met | met | met | met | | | | | | | | | |
| `score-from-irt-model` | | | | | | | | | | | | | | met | | | | | | | |
| `score-shown-at-end` | met | | | | met | | met | | met | | met | met | met | | | met | | | met | | |
| `screen-reader-operation` | | | | | | | | | | | | | | met | met | | | | | met | |
| `seb-browser-exam-key` | | | | | | | | | | met | | | | | | | | | | | |
| `seb-config-at-start` | | | | | | | | | | met | | | | | | | | | | | |
| `seb-config-key` | | | | | | | | | | met | | | | | | | | | | | |
| `seb-mismatch-stops` | | | | | | | | | | met | | | | | | | | | | | |
| `seb-quit` | | | | | | | | | | met | | | | | | | | | | | |
| `slip-with-photo` | | | | | | | | | | | | | | met | met | | | | | met | |
| `spoken-answer-at-own-pace` | | | | | | | | | | | | | | | | | | | met | | |
| `spoken-response-recorded` | | | | | | | | met | | | | | | | | met | | met | | | |
| `staff-roles-of-an-examination` | | | | | | | | | | | | | | met | met | | | | | | |
| `standard-score-across-candidates` | | | | | | | | | | | | | | | | | | | | met | |
| `start-code` | | | | | | | met | | met | | met | met | met | met | met | | | | | | |
| `start-without-invigilator` | | | | | | | | | | | | | | | | | | | | | met |
| `subtests-on-the-clock` | | | | | | | | | | met, except: a part closes later for a candidate by their additional time for it, and by the time their attempt was suspended or granted in it or stayed in earlier parts past their close | | | | | | | | | | | |
| `tablet-delivery` | met | | | | | | | | | | | | | | | | | | | | |
| `threshold-per-part` | met | | | | | met | | | met | | met | met | | | | | | | | | |
| `time-limit-of-a-part` | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | |
| `time-limit-per-question` | | | | | | | | met | | | | | | | | met | | met | | | |
| `time-warning-before-the-end` | | met | met | met | | | | | | | | | | | | | | | | | |
| `timed-group-within-a-part` | | | | | | | | | | | | | | | | | | | met | met | |
| `timer-hidden-by-candidate` | | | | | | | | | | | | | | | | met | | met | | | |
| `total-across-stages` | | | | | | | | | | | met | | | | | | | | | | |
| `traits-of-one-response` | | met | met | met | | | | met | | | | | | | | | | met | met | | |
| `two-stage-adaptive` | | | | | | | | | | | | | | | | met | | | | | |
| `unscored-items` | | | | | met | | | met | | | | | | met | met | met | | | | | |
| `volume-control` | met | met | met | met | | | | met | | | | | | | | met | | | met | | |
| `warning-in-the-last-seconds` | | | | | | | | | | | | | met, except: the last warning comes with a minute left; from then on the time is shown, also where the candidate hid it, and counts each second | | | | | | | | |
| `word-count-shown` | | met | met | met | | | | met | | | | | | | | met | | met | met | | |
| `writing-box-keeps-text-in` | | | | | | | | met | | | | | | | | met | | met | | | |

## Outside a simulation

| Demand | Testing programmes | Why |
|---|---|---|
| `biometric-identity` | EPS-TOPIK, IELTS Academic, IELTS for UKVI, IELTS General Training, PPPK, PTE Academic, Seleksi Kedinasan, SKB CPNS, SKD CPNS, TOEFL iBT, TOEIC | The design decision "What Provatia leaves out, and why", under fingerprints and faces. |
| `booked-slot` | UKBI Adaptif | The design decision "What Provatia leaves out, and why", under booking. |
| `color-vision-test` | EPS-TOPIK | The design decision "What Provatia leaves out, and why", under a test of colour vision. |
| `examiner-interview` | IELTS Academic, IELTS for UKVI, IELTS General Training | The design decision "What Provatia leaves out, and why", under an interview that a person holds. |
| `identity-typed-at-start` | TBS LPDP, TKA SMA/MA and SMK/MAK, TKA SD/MI and SMP/MTs | The design decision "What Provatia leaves out, and why", under a birth date typed at the start; the platform holds none to compare it with. |
| `in-person-practical` | Seleksi Kedinasan, SKB CPNS | The design decision "What Provatia leaves out, and why", under a practical test or an interview that a person holds. |
| `offline-delivery` | TKA SMA/MA and SMK/MAK, TKA SD/MI and SMP/MTs | The design decision "What Provatia leaves out, and why", under delivery without a connection. |
| `registration-and-payment` | PTE Academic, UKBI Adaptif | The design decision "What Provatia leaves out, and why", under registration and payment. |
| `retake-after-a-wait` | JFT-Basic, UKBI Adaptif | The design decision "What Provatia leaves out, and why", under who may register again. |
| `time-held-while-a-question-opens` | TBS LPDP | The design decision "What Provatia leaves out, and why", under a clock that stands still. |
| `video-proctoring-in-provatia` | EPS-TOPIK, IELTS for UKVI, SIMAK UI Pascasarjana, TBS LPDP, UKBI Adaptif | The design decision "What Provatia leaves out, and why", under recordings of the candidate's camera or screen. |

## Exceptions

| Demand | Exception | Why |
|---|---|---|
| `audio-plays-twice-once-started` | another question may be opened while a recording plays, which stops it and uses up that play | Whoever started it by mistake, or cannot hear it, would lose the time that it takes (design decision "The same behaviour, not the same look"). |
| `flags-cleared-before-the-end` | the candidate may end the part with questions flagged | A flag is a note that the candidate's device keeps for them and tells nobody, so nothing that decides an end can ask for it (design decision "The same behaviour, not the same look"). |
| `live-score-board` | the board shows each result as its attempt ends, by entry number without the candidate's name, and no value of an attempt in progress | A value that moves as a candidate answers would tell the candidate, and anyone beside them, whether an answer is right; and a name beside a score publishes more of a candidate than the entry number, which they know as their own, needs to. |
| `microphone-tone-and-silence` | the tone sounds before every spoken answer, also where the original has none, and the recording ends at its time or when the candidate goes on, and at no silence | A silence of some seconds may be a candidate who thinks or who stutters, and an answer is recorded once (design decision "The same behaviour, not the same look"). |
| `subtests-on-the-clock` | a part closes later for a candidate by their additional time for it, and by the time their attempt was suspended or granted in it or stayed in earlier parts past their close | WCAG 2.2 success criterion 2.2.1 asks that a time limit extend for who needs it, and an invigilator expects a suspension and a grant to keep a candidate's time (design decision "The same behaviour, not the same look"). |
| `warning-in-the-last-seconds` | the last warning comes with a minute left; from then on the time is shown, also where the candidate hid it, and counts each second | WCAG 2.2 success criterion 2.2.1 gives a person at least 20 seconds to act on a warning (design decision "The same behaviour, not the same look"). |

## Ranks

| Testing programme | Its owner ranks by |
|---|---|
| EPS-TOPIK | Total (`SCORE`) |
| PPPK | Total (`SCORE`), then Kompetensi Teknis (`TEKNIS`), then Kompetensi Manajerial dan Sosial Kultural (`MSK`), then Wawancara (`WAWANCARA`) |
| Seleksi Kedinasan | Total (`SCORE`), then Tes Karakteristik Pribadi (`TKP`), then Tes Intelegensia Umum (`TIU`), then Tes Wawasan Kebangsaan (`TWK`) |
| SKB CPNS | Nilai akhir (`NILAI_AKHIR`), then Nilai SKD (`SKD`) |
| SKD CPNS | Total (`SCORE`), then Tes Karakteristik Pribadi (`TKP`), then Tes Intelegensia Umum (`TIU`), then Tes Wawasan Kebangsaan (`TWK`) |

## Written or imported

Who writes the questions of each reference simulation: `written`, staff write all of them in the editor of questions; a number, they write that many; `import`, only a package brings them. A test comes with its [template](README.md#test-templates).

| Asked for | EPS-TOPIK | IELTS Academic | IELTS for UKVI | IELTS General Training | JFT-Basic | JLPT N5 | PPPK | PTE Academic | Seleksi Kedinasan | SIMAK UI Pascasarjana | SKB CPNS | SKD CPNS | TBS LPDP | TKA SMA/MA and SMK/MAK | TKA SD/MI and SMP/MTs | TOEFL iBT | TOEFL ITP Level 1 | TOEIC | UKBI Adaptif | UTBK SNBT |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Questions | written | 47 of 49 | 48 of 52 | 49 of 51 | 56 of 62 | written | written | 24 of 65 | written | written | written | written | written | 585 of 598 | 120 of 133 | 96 of 114 | written | 217 of 219 | 120 of 124 | 160 of 163 |
| Questions of the kind `one_answer` | 40 | 21 | 25 | 29 | 52 | 67 | 145 | 7 | 145 | 190 | 110 | 110 | 60 | 209 | 40 | 70 | 115 | 200 | 120 | 57 |
| Questions of the kind `several_answers` | | 3 | 2 | 1 | | | | 4 | | | | | | 188 | 40 | | | | | |
| Questions of the kind `statements` | | 5 | 5 | 5 | | | | | | | | | | 188 | 40 | | | | | 54 |
| Questions of the kind `typed` | | | | | | | | | | | | | | | | | | | | 49 |
| Questions of the kind `essay` | | | | | | | | | | | | | | | | 2 | | 8 | | |
| Questions of the kind `spoken` | | | | | | | | | | | | | | | | 11 | | 9 | | |
| Questions of the kind `gaps` | | 18 | 16 | 14 | | | | 11 | | | | | | | | 13 | | | | |
| Questions of the kind `words` | | | | | | | | 2 | | | | | | | | | 25 | | | |
| Questions of the kind `parts` | | | | | 4 | | | | | | | | | | | | | | | |
| Passages that questions share | written | written | written | written | written | written | | written | written | written | | | | written | written | written | written | written | written | written |
| Questions with a sound of their own | written | | | | written | | | written | | | | | | | | written | written | written | | |
| Questions with parameters of item response theory | | | | | | | | | | | | | | import | | | | | import | |

## Questions the editor does not write

| Testing programme | Questions | Why |
|---|---|---|
| IELTS Academic | 2 | a marker gives points for each criterion |
| IELTS for UKVI | 4 | a marker gives points for each criterion |
| IELTS General Training | 2 | a marker gives points for each criterion |
| JFT-Basic | 6 | the question does not count, and has no right answer |
| PTE Academic | 36 | a marker gives points for each criterion |
| PTE Academic | 3 | each word that the candidate types gives points, without a marker |
| PTE Academic | 2 | the candidate puts paragraphs in order |
| TKA SMA/MA and SMK/MAK | 13 | the question does not count, and has no right answer |
| TKA SD/MI and SMP/MTs | 13 | the question does not count, and has no right answer |
| TOEFL iBT | 18 | the question does not count, and has no right answer |
| TOEIC | 2 | a marker gives points for each criterion |
| UKBI Adaptif | 4 | a marker gives points for each criterion |
| UTBK SNBT | 3 | the question does not count, and has no right answer |

## Left out of the templates

| Left out | Testing programmes | Why |
|---|---|---|
| The whole test | IELTS for UKVI | Its candidates choose the Academic or the General Training form, and each form is the test of a testing programme of its own, whose template serves it. The template gives the CEFR level of the overall band, and none of each skill. |
| Sections that count for nothing, such as practice and surveys | JFT-Basic, PTE Academic, TKA SMA/MA and SMK/MAK, TKA SD/MI and SMP/MTs, TOEFL iBT, UTBK SNBT | An author fills what gives points. |
| The edition, and what else a candidate is told of the real test | EPS-TOPIK, IELTS Academic, IELTS General Training, JFT-Basic, JLPT N5, PPPK, PTE Academic, Seleksi Kedinasan, SIMAK UI Pascasarjana, SKB CPNS, SKD CPNS, TBS LPDP, TKA SMA/MA and SMK/MAK, TKA SD/MI and SMP/MTs, TOEFL iBT, TOEFL ITP Level 1, TOEIC, UKBI Adaptif, UTBK SNBT | It is of the owner's test, and not of an author's. |
| The choice of parts | SKB CPNS, TKA SMA/MA and SMK/MAK, TOEIC, UKBI Adaptif | A template is whole for one candidate, and each choice has its own. |
| The total of every part that a candidate takes | TKA SMA/MA and SMK/MAK | The total of a template is of its own parts. |
| The versions of a question, of which each candidate meets one | IELTS Academic, IELTS General Training, JFT-Basic, TKA SD/MI and SMP/MTs | An author writes a question for every candidate of the test. |
| The times of a question that its recording sets | TOEFL iBT, TOEIC | An author's recordings have lengths of their own, and the time of the test part stays. |
| That a candidate without an answer has no score | TOEFL iBT | It is asked of the answers to each question, and an author has yet to write these. |
| A score for each trait of a response | IELTS Academic, IELTS General Training, PTE Academic, TOEIC, UKBI Adaptif | A question of the editor has one score, which its marker gives for the traits together. |
| A score computed from abilities, and its level | TKA SMA/MA and SMK/MAK, UKBI Adaptif | An author's question has no parameters of item response theory. A score that candidates read is standardised over the cohort, says where one stands among the others and not what they can do, and has the points beside it. |

## Scores left out

| Testing programme | Score its owner reports | Why no candidate reads it |
|---|---|---|
| EPS-TOPIK | Whether the candidate passed | HRD Korea lists those who passed by merit within the number sought, which the rank of an examination and its cut say. PASS says only that the least score is reached. |
| EPS-TOPIK | What the result sheet gives beside the total | Open: the sheet opens with the passport number and the birthday of who took the test, so whether it gives Reading and Listening is not known. |
| IELTS Academic | The band score of Speaking | The simulation holds no Speaking, which an examiner hears in an interview. |
| IELTS Academic | The form after One Skill Retake | It joins one skill, taken again once and within 60 days, to the three others of the first test, and a result is of one test. |
| IELTS for UKVI | The band score of Speaking | The simulation holds no Speaking, which an examiner hears in an interview. |
| IELTS for UKVI | The summary of the performance | It says which CEFR levels all four skills reach, and the simulation holds no Speaking. |
| IELTS for UKVI | The form after One Skill Retake | It joins one skill, taken again once and within 60 days, to the three others of the first test, and a result is of one test. |
| IELTS General Training | The band score of Speaking | The simulation holds no Speaking, which an examiner hears in an interview. |
| IELTS General Training | The form after One Skill Retake | It joins one skill, taken again once and within 60 days, to the three others of the first test, and a result is of one test. |
| PTE Academic | The Skills Profile | Pearson publishes neither how it is computed nor its scale. |
| Seleksi Kedinasan | The scores of the further tests of PKN STAN | Open: PKN STAN weighs these scores into who passes, and names no place where a participant reads them. |
| SKB CPNS | The scores of the further tests that BPKP adds | Open: BPKP weighs them into the final score, and names no place where a participant reads them. |
| TBS LPDP | Whether the candidate passes the selection | LPDP announces it days after the test, and publishes neither the least score nor the rule. |
| TKA SD/MI and SMP/MTs | The categories Baik, Memadai, and Kurang | The guide publishes no score at which any of the three begins. |
| TOEFL iBT | MyBest scores | They join the best section scores of several test dates, and a result is of one. |
| TOEIC | The share of right answers in each ability of Listening and Reading | The handbook names ten abilities, and not which questions measure each. |
| TOEIC | The levels of pronunciation and of intonation and stress | ETS does not say how the level, low, medium, or high, follows from the scores of the two texts read aloud. |
| TOEIC | The descriptions of the ability at each score | They are texts of ETS, which a simulation does not copy. |

## Placeholders

| Testing programmes | Values | Why |
|---|---|---|
| EPS-TOPIK | the points of an answer | HRD Korea gives 50 points to the 20 questions of each section and does not say how many points a question has; the reference simulation gives each the same. |
| IELTS Academic, IELTS for UKVI, IELTS General Training | the conversion of points into a score | The partners publish no table of a test version. IDP gives "the average number of marks required to achieve a particular IELTS band score", which "may vary slightly between tests" (LB, RB): the reference simulation takes those steps and, below the lowest of them, a straight line from band 1. |
| IELTS Academic, IELTS General Training | the number of versions of a question | The partners say that large item banks keep two test takers from seeing the same questions, and not how large a bank is; the reference simulation holds two versions of each question of Reading, and gives each candidate one of them. |
| IELTS Academic, IELTS for UKVI, IELTS General Training | the conversion of points into a score | The partners state that Task 2 counts twice as much as Task 1, and not how the Writing band is rounded; the reference simulation rounds (Task 1 + 2 × Task 2) / 3 to the nearest half band, the half up, and gives whoever has any mark band 1 at least. |
| JFT-Basic | the greatest score, the points of an answer, a score of several sections, the conversion of points into a score | The Japan Foundation scores by a Rasch model and equating, and publishes neither the points of a question nor a table from them to its scale; the reference simulation gives each question a point, and places the points on a straight line over the scale. |
| JFT-Basic | the number of versions of a question | The Japan Foundation says that candidates are given different questions, and not from how many; the reference simulation holds two versions of each question of Listening Comprehension, and gives each candidate one of them. |
| JFT-Basic | the form of the questions | The Japan Foundation does not publish the questions of the survey; the reference simulation asks for one of four options. |
| JFT-Basic | the number of questions | The Japan Foundation says that a survey asks about the time, the difficulty, the operation, Your Language, and how clear the questions, the pictures, and the sound are, and not in how many questions; the reference simulation asks six. |
| JLPT N5 | the greatest score, the points of an answer, the conversion of points into a score, a score of several sections | The owners score the pattern of the answers by item response theory, by which two candidates with as many right answers may get different scores, and publish neither the points of a question nor a table from them to the scaled scores; the reference simulation gives each question a point, and places the points on a straight line over the scale. |
| PPPK | the form of the questions | BKN's guide shows a question of SKD on CAT BKN with the options A to E (G2018, p. 18, Gambar 3), and the decree gives an answer of the other parts 1 to 4 points; no document states how many options a question of PPPK has. |
| PTE Academic | the points of an answer | Pearson gives Pronunciation and Oral Fluency 0 to 5 (SG, pp. 15 and 16), and says of Content only that its maximum "depends on the length of the question prompt" (SG, p. 15); the reference simulation gives it 5 too. |
| PTE Academic | the conversion of points into a score | Pearson publishes the marks of each kind of question, and neither the adjustments that it makes to some of them (CC, p. 12), nor how the traits of an answer share its marks, nor how marks become a score. The reference simulation shares them by the points of each trait, and draws a straight line, from 10 for none to 90 for all, each rounded to the nearest whole number, the half up. |
| Seleksi Kedinasan | the greatest score, the number of questions, the points of an answer | PKN STAN publishes what its further tests are of, and neither how many questions each has nor what an answer scores; the reference simulation gives each five, of 1 point. |
| Seleksi Kedinasan | the form of the questions | PKN STAN names its further tests (STAN, p. 6, huruf G angka 3), shows no question of them, and states no number of options; the reference simulation gives five, as SKD on CAT BKN has. |
| Seleksi Kedinasan | the texts or recordings that questions share | PKN STAN names Reading Comprehension and publishes no question of it; the reference simulation gives its five questions one text. |
| Seleksi Kedinasan | the time limit | PKN STAN holds TPA and TBI from 08.00 to 11.40 (STAN6, p. 4), and says neither how long a candidate has within these 220 minutes nor for how many questions; the reference simulation gives 90 seconds to each of its 25. |
| Seleksi Kedinasan | the greatest score, the points of an answer | PKN STAN says that a candidate must meet the criteria of the psychological test, and not what they are; the reference simulation scores an answer by the place it has on its scale, from 5 to 1. |
| Seleksi Kedinasan | the form of the questions | PKN STAN names what each subtest of the psychological test measures (STAN, p. 6, huruf G angka 3) and shows no question of either; statements, each answered on a scale of five, stand for them. |
| Seleksi Kedinasan | the time limit | PKN STAN holds the psychological test from 13.30 to 17.10 (STAN6, p. 4), and says neither how long a candidate has within these 220 minutes nor for how many questions; the reference simulation gives 90 seconds to each of its 10. |
| SIMAK UI Pascasarjana | whether one can go back | Universitas Indonesia does not say whether a candidate may go back to a question; the reference simulation opens any question of a subtest until its time is over. |
| SIMAK UI Pascasarjana | the form of the questions | Universitas Indonesia does not publish the number of options of a question. |
| SIMAK UI Pascasarjana | the texts or recordings that questions share | Universitas Indonesia names Vocabulary and Reading Comprehension, and publishes neither a question of it nor how many texts it has; the reference simulation asks ten questions without a text, then five on each of eight texts of 300 words. |
| SIMAK UI Pascasarjana | the total | Universitas Indonesia gives the scoring of each subtest, and how they make the result only behind the account of each applicant at enrollment.ui.ac.id. |
| SKB CPNS | the form of the questions | BKN's guide shows a question of SKD on CAT BKN with the options A to E (G2018, p. 18, Gambar 3); no document states how many options a question of SKB has. |
| SKB CPNS | the conversion of points into a score, the greatest score, the form of the questions, the number of questions, the scale of a score, the points of an answer, the time limit | BPKP publishes the weight of its psychological test and its least score of 61 (p. 4), and neither its questions, nor its time, nor how its score is reached; the reference simulation gives ten statements, each answered on a scale worth 5 to 1 points, in 30 minutes, and doubles the points for a score of at most 100. |
| TBS LPDP | the least time | LPDP says that each subtest has a least time, and not how long it is. In a picture of its guide, p. 19, a candidate with 44 minutes left must still wait 18 minutes and 40 seconds; the reference simulation takes half of the time limit. |
| TBS LPDP | the greatest score, the points of an answer | LPDP publishes neither the points of an answer, nor whether a wrong one costs any, nor the greatest score of a subtest; the reference simulation gives a right answer 1 point and any other 0. |
| TBS LPDP | the form of the questions | LPDP does not publish the number of options of a question. The one of its own test that its guide pictures, pp. 18 and 19, has four; the one with five, p. 17, is of a training. |
| TBS LPDP | the total | The result that LPDP shows lists a score for each subtest and none for the whole test; the reference simulation sums the subtests' points into SCORE, which staff read. |
| TKA SMA/MA and SMK/MAK | the place of an ability on the scale | The ministry publishes neither the parameters of its items nor how an ability is placed on the scale, and of the candidates of 2026 the mean in three subjects: 547.71 in Bahasa Inggris, 500.28 in Bahasa Indonesia, and 491.47 in Matematika (SP1072, p. 1). The reference simulation gives each item the discrimination 1 and a difficulty from -2 to 2, and places an ability at a mean of 500 and a standard deviation of 100, which put 200 and 800 three deviations away. |
| TKA SMA/MA and SMK/MAK | the form of the questions | A question of this form has several statements, each answered with one of two words (KA45, p. 9). No document says how many questions of a subject have each of the three forms; the reference simulation asks them in turn. |
| TKA SMA/MA and SMK/MAK | the number of questions | No document of the ministry says what the practice holds; the reference simulation asks one question of each kind. |
| TKA SMA/MA and SMK/MAK | the greatest score, the points of an answer | The ministry does not publish how a response is scored, nor whether a question of several answers earns part of its points; the reference simulation gives a right answer 1 point and any other answer 0, from which the subject's score is computed over the candidates. |
| TKA SMA/MA and SMK/MAK | the texts or recordings that questions share | KA45 says how long a text is: in Bahasa Indonesia 250 to 300 words (p. 9), and 300 to 350 in the advanced subject (p. 21); in Bahasa Inggris 250 to 350 at level B1 and 200 to 300 at A2 (p. 19), and in its advanced subject 300 to 400 at B2 and 250 to 350 at B1 (p. 29). It asks three questions on each text of its samples (pp. 90 to 124), and says that some questions stand alone (p. 8), but not how many texts a test has, nor how many of each level; the reference simulation asks three questions on each, the 25th on a text of its own, and gives a text the middle of its length, in English that of the higher level. |
| TKA SMA/MA and SMK/MAK | the form of the questions, the number of questions | The ministry publishes neither the questions of its surveys nor how many there are; the reference simulation asks five, each of four options. |
| TKA SMA/MA and SMK/MAK | the number of questions | Unconfirmed: 25 for each subject a candidate chooses, as the education office of Jawa Barat quotes the ministry's Instagram account on 1 September 2026 (https://piradio.jabarprov.go.id/detail_artikel/jadwal-dan-durasi-tka-sma-2026-dari-60-menit-menjadi-75-menit), and Medcom and detik report since May. The ministry's own pages give no number of 2026; its plan of February had 30 for every subject (KEPRI), which it has since lowered to 25 in Matematika (JABAR), and Biologi had 30 in 2025 (TAK25, p. 4). |
| TKA SMA/MA and SMK/MAK | the total | The ministry reports a score for each subject and none for the whole test; the reference simulation sums the points of the subjects a candidate takes into SCORE, which staff read. It has no maximum, since each choice of subjects has another. |
| TKA SD/MI and SMP/MTs | the form of the questions | A question of this form has several statements, each answered with one of two words (KA47, p. 8). No document says how many questions of a subject have each of the three forms; the reference simulation asks them in turn. |
| TKA SD/MI and SMP/MTs | the number of questions | Neither K56 nor SP256 says what the ten minutes of practice hold; the reference simulation asks one question of each kind of SD/MI and SMP/MTs. |
| TKA SD/MI and SMP/MTs | the conversion of points into a score | SP428 names the scoring of SD/MI and SMP/MTs of 2026 classical, on a scale of 0 to 100, and gives no formula; the reference simulation reports the share of the 30 points earned, times 100, to two decimals. |
| TKA SD/MI and SMP/MTs | the greatest score, the points of an answer | The ministry calls its scoring of 2026 classical and does not publish how a response is scored, nor whether a question of several answers earns part of its points; the reference simulation gives a right answer 1 point and any other answer 0. |
| TKA SD/MI and SMP/MTs | the number of versions of a question | K56 leaves the number of parallel forms of a subject to each district, at least one; the reference simulation gives each candidate one of two versions of each question, of its kind and with its answer. |
| TKA SD/MI and SMP/MTs | the form of the questions, the number of questions | The surveys are not published, nor how many questions they have; the reference simulation asks five, each of four options. |
| TKA SD/MI and SMP/MTs | the texts or recordings that questions share | KA47 says how long a text is, 150 to 200 words in SD/MI (p. 9) and 200 to 250 in SMP/MTs (p. 16), and asks three questions on each text of its samples (pp. 25 and 36). It does not say how many texts a test has; the reference simulation asks three questions on each, of the 200 words that both levels know. |
| TKA SD/MI and SMP/MTs | the total | The ministry reports a score for each subject and none for the whole test; the reference simulation sums the points of the two subjects into SCORE, which staff read. |
| TOEFL iBT | which part follows | ETS does not publish the points of the first module that lead to the upper second module; the reference simulation routes a candidate with 12 of its 20 points, 60%, to the upper module. |
| TOEFL iBT | the time of each question | ETS says that a clock shows the time of each question of Listening, and not how long it is; the reference simulation shares out evenly among the questions of a module what its recordings leave of its time. |
| TOEFL iBT | whether one can go back | ETS does not say whether a candidate may go back in Writing; the reference simulation leads through its tasks in order. |
| TOEFL iBT | the time limit | ETS says that one clock times the ten questions, and not for how long; the reference simulation gives them the 6 minutes of Writing's 23 that the other two tasks leave. |
| TOEFL iBT | whether one can go back | ETS does not say whether a candidate may go back in Speaking; the reference simulation leads through its questions in order. |
| TOEFL iBT | the conversion of points into a score | ETS converts the points of both modules, weighing the difficulty of the second, by equating based on item response theory (TF Q11), and publishes no table; the reference simulation draws a straight line, from band 1 for no points to band 6 for all, each rounded to the nearest half band, the half up. |
| TOEFL iBT | the conversion of points into a score | ETS converts the raw points of Writing and of Speaking by weighted equipercentile linking (TF Q11) and publishes no table; the reference simulation draws a straight line, from band 1 for no points to band 6 for all, each rounded to the nearest half band, the half up. |
| TOEFL ITP Level 1 | the conversion of points into a score | ETS equates each form apart (HB, p. 11), and publishes the table of none it sets. The line goes through the ends of the ranges that it gives for its two practice forms (PT, p. 141). |
| TOEIC | the time of each question | ETS says that each question of Listening has a deadline, and not when it falls (HB26, p. 18); the reference simulation gives the pauses of IIBC's recorded samples: 5 seconds after a question of Photographs or of Question-Response, and 8 after each question on a conversation or a talk, which a voice reads in 5. |
| TOEIC | the conversion of points into a score | ETS converts the number of right answers by a table of each form, and publishes none (HLR, p. 5); the reference simulation goes straight from one to the next of the numbers of right answers whose scores ETS's studies give (RR, p. 23, and ST, p. 7.13). |
| TOEIC | the conversion of points into a score | ETS rounds the marks to a whole number (DF, p. 10.4) and converts them by a table of each form, and publishes none; the reference simulation goes straight from 0 for 2 marks to 200 for 23 of Speaking and for 24 of Writing, which gives every pair of marks and score that ETS's studies give (RR, pp. 21 and 22, and ST, p. 7.13). |
| UKBI Adaptif | the place of an ability on the scale | No document gives the parameters of an item, or says how an ability is placed on the scale. The reference simulation gives each item the discrimination 1 and a difficulty from -2 to 2, and places an ability from -4 to 4 on 200 to 800. |
| UKBI Adaptif | the least time, the texts or recordings that questions share, the time limit | UM gives Mendengarkan 30 minutes. JS23, p. 20, pictures the clock of a testlet at 1:44 beside a recording of 1:29, and one of 2:49 beside questions 21 to 25, and PU23, p. 23, one of 1:45; no document gives the length of another. In the reference simulation the recordings of the first testlets, and of the one with which the section ends, last 105 seconds, and the later ones 245, each with 15 seconds after it, so that the whole way takes the 30 minutes. |
| UKBI Adaptif | which part follows | PU23 (p. 3) leads from a testlet to an easier, an equal, or a harder one, and ends the section at the second equal one in a row; no document says which answers lead where. The reference simulation leads a candidate with 6 in 10 of a section's points so far to the next domain, in the order in which MSAT names them, and any other to one more testlet, with which the section ends. |
| UKBI Adaptif | the greatest score, the number of questions | PU23 (p. 3) gives Mendengarkan and Membaca at most eight testlets of five questions, and decides after each. The reference simulation gives each of the four domains two of them at once, and one to the testlet with which a section ends. |
| UKBI Adaptif | the greatest score, the number of questions | UM gives Merespons Kaidah 25 questions, in testlets of five (PU23 p. 3). The reference simulation gives the first domain two of them, and one to each other and to the testlet with which the section ends. |
| UKBI Adaptif | the time limit | UM gives Merespons Kaidah 20 minutes for its 25 questions, as one time over the section (JS23 p. 21). The reference simulation limits each testlet to 48 seconds for each of its questions. |
| UKBI Adaptif | the texts or recordings that questions share | No document gives the length of a text. Those pictured in the guides, a letter (PU23 p. 27) and an advertisement with a letter (JS23 p. 23), have some 120 words; the reference simulation gives as many to those of the first testlet and of the one with which the section ends, and 250 to the others. |
| UKBI Adaptif | the time limit | UM gives Membaca 45 minutes for its 40 questions, as one time over the section (JS23 p. 23). The reference simulation gives each testlet its share, in whole seconds. |
| UKBI Adaptif | the points of an answer, a score of several sections | PU23 names what is rated of a text and of an answer spoken, its content, its flow, its vocabulary, and its grammar (pp. 29 and 33), and no document says on what scale: the raters keep it secret (PED p. 71). The reference simulation gives each 0 to 5 points. |
| UKBI Adaptif | the conversion of points into a score | PS22 gives the scores of the test before UKBI Adaptif: the mean 500 and the deviation 100 for 20 right of 40, with a deviation of 6.67, in Mendengarkan and Membaca, and for 12.5 right of 25, with 4.17, in Merespons Kaidah. No document says that UKBI Adaptif keeps them, but each score of a section in the pictures of its guides is one of theirs (PU23 p. 37, JS23 p. 27). The reference simulation takes the line of these tables, from 200 with nothing right to 800 with everything right, and a question that a candidate was never given adds nothing. |
| UKBI Adaptif | the conversion of points into a score | No document says how the ratings of a text or of an answer spoken become the score of its section, and the raters keep the parameters secret (PED p. 71). The reference simulation places their points on the line of the other sections, rounded to a whole number first, since the tables of PS22 have a score for each whole number alone. |
| UKBI Adaptif | the total | No document says how the scores of the sections become that of the test. It is their mean in a certificate (PU23 p. 37: 380, 200, and 215 give 265), in a result (JS23 p. 27: 545, 800, and 470 give 605), in the examples of PS22, and in a certificate of the test before, over five sections (PED p. 91), so the reference simulation gives the mean of the sections of the package. |
| UTBK SNBT | the method of a score that depends on the other candidates | Panitia SNPMB does not state how a subtest's score is formed; the reference simulation standardises the subtest's points over the examination's candidates to the scale's mean and standard deviation. |
| UTBK SNBT | whether one can go back | No document of Panitia SNPMB says whether a candidate may go back to a question; the reference simulation opens any question of a subtest, or of a group of Penalaran Umum, until its time is over. |
| UTBK SNBT | the form of the questions | The simulation of 2025 names a gap to fill beside a question of five options and a table of two choices, for the whole test and for no subtest (SIM25, home page), and no document says how many there are of each; the reference simulation asks the three in turn in every subtest. |
| UTBK SNBT | the number of questions | WP26 gives five minutes of practice before the test, and no document says what the practice holds; the reference simulation asks one question of each kind. |
| UTBK SNBT | the points of an answer, the greatest score | Panitia SNPMB does not publish how a response is scored; the reference simulation gives a right answer 1 point and any other answer 0. |
| UTBK SNBT | the texts or recordings that questions share | The framework describes three forms, short questions, short texts with one question, and long texts with several (FW26, uraian Pengetahuan dan Pemahaman Umum), and neither how many there are of each nor how long a text is; the reference simulation asks five short questions, one on each of five texts of 80 words, and five on each of two of 300. |
| UTBK SNBT | the texts or recordings that questions share | The framework bases the subtest on reading and states neither the number of questions of a text nor its length; the reference simulation gives each text five. |
| UTBK SNBT | the total | Panitia SNPMB reports a score for each subtest and none for the whole test; the reference simulation sums the subtests' points into SCORE, which staff read. |
