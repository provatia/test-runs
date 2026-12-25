# Coverage matrix

Which demands of each testing programme, and which practice demands, Provatia meets, and what staff write themselves of each reference simulation. `cargo run --package provatia-programmes -- matrix` writes it from the sheets, `demands.json`, the verdicts, the packages, and `templates.json`, which [the README](README.md) describes.

## Testing programmes

| Testing programme | Simulated | Demands not met |
|---|---|---|
| EPS-TOPIK | yes | — |
| IELTS Academic | yes | — |
| IELTS for UKVI | yes | — |
| IELTS General Training | yes | — |
| JFT-Basic | yes | — |
| JLPT | yes | — |
| PPPK | yes | — |
| PTE Academic | yes | — |
| Seleksi Kedinasan | yes | — |
| SIMAK UI | yes | — |
| SKB CPNS | yes | — |
| SKD CPNS | yes | — |
| TBS LPDP | yes | — |
| TKA | yes | — |
| TKA SD/MI and SMP/MTs | yes | — |
| TOEFL iBT | yes | — |
| TOEFL ITP | yes | — |
| TOEIC | yes | — |
| UKBI Adaptif | yes | — |
| UTBK SNBT | yes | — |

Every practice demand is met.

## Verdicts

| Demand | EPS-TOPIK | IELTS Academic | IELTS for UKVI | IELTS General Training | JFT-Basic | JLPT | PPPK | PTE Academic | Seleksi Kedinasan | SIMAK UI | SKB CPNS | SKD CPNS | TBS LPDP | TKA | TKA SD/MI and SMP/MTs | TOEFL iBT | TOEFL ITP | TOEIC | UKBI Adaptif | UTBK SNBT | Practice |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `admission-closes-before-start` | |  | |  | |  | met | | met | | met | met | |  | |  | |  | |  | |
| `answer-locked-once-chosen` | met, except: an option chosen becomes the answer once the candidate confirms it, and may be changed until then | |  | |  | |  | |  | |  | |  | |  | |  | |  | |  |
| `answered-count-always-shown` | |  | |  | |  | met | | met | | met | met | |  | |  | |  | |  | |
| `attempt-paused-by-invigilator` | |  | |  | |  | |  | |  | |  | met | |  | |  | |  | |  |
| `audio-played-at-most-twice` | |  | |  | met | |  | |  | |  | |  | |  | |  | |  | |  |
| `audio-repeats-then-moves-on` | met | |  | |  | |  | |  | |  | |  | |  | |  | |  | |  |
| `cancel-scores-at-end` | |  | |  | |  | |  | |  | |  | |  | | met | |  | |  | |
| `candidate-photo-at-check-in` | | met | met | met | |  | met | | met | | met | met | | met | |  | |  | |  | |
| `chosen-subjects-per-candidate` | |  | met | |  | |  | |  | | met | |  | met | |  | | met | met | |  |
| `confirm-before-end` | |  | |  | met | | met | | met | | met | met | met | |  | |  | |  | |  |
| `content-hidden-until-start` | |  | |  | |  | met | | met | | met | met | |  | |  | |  | |  | |
| `contrast-and-text-size-for-every-candidate` | | met | met | met | |  | |  | |  | |  | met | |  | |  | |  | |  |
| `correct-answer-of-each-question` | |  | |  | |  | |  | |  | |  | |  | |  | |  | |  | met |
| `decisive-traits` | |  | |  | |  | | met | |  | |  | |  | |  | |  | |  | |
| `device-check-before-start` | |  | |  | |  | | met | | met | |  | |  | |  | |  | |  | |
| `different-items-per-examination` | |  | |  | |  | |  | |  | |  | | met | |  | |  | | met | |
| `directions-in-candidates-language` | |  | |  | met | |  | |  | |  | |  | |  | |  | |  | |  |
| `end-only-when-all-answered` | met | |  | |  | | met | | met | | met | met | |  | |  | |  | |  | |
| `examination-report` | |  | |  | |  | met | | met | | met | met | | met | |  | |  | |  | |
| `explanation-of-each-question` | |  | |  | |  | |  | |  | |  | |  | |  | |  | |  | met |
| `extra-time-per-part` | |  | |  | |  | met | |  | | met | met | |  | |  | |  | |  | |
| `flag-for-review` | | met | met | met | met | |  | |  | |  | | met | |  | |  | met | |  | |
| `flags-cleared-before-the-end` | |  | |  | |  | |  | |  | |  | met, except: the candidate may end the part with questions flagged | |  | |  | |  | |  |
| `form-to-blueprint-recorded` | |  | |  | |  | |  | |  | |  | |  | met | |  | |  | |  |
| `free-movement-within-a-part` | | met | met | met | met | | met | | met | | met | met | met | |  | met | met | met | |  | |
| `furigana-shown` | |  | |  | | met | |  | |  | |  | |  | |  | |  | |  | |
| `highlight-and-notes` | | met | met | met | |  | |  | |  | |  | |  | |  | |  | |  | |
| `identity-check-before-start` | met | | met | |  | | met | met | met | | met | met | met | met | |  | |  | | met | |
| `identity-confirmed-before-start` | met | |  | |  | | met | | met | | met | met | met | met | met | |  | |  | |  |
| `instructions-before-the-next-part` | |  | |  | |  | |  | |  | |  | met | |  | |  | |  | |  |
| `item-exposure-limit` | | met | | met | |  | |  | |  | |  | |  | |  | |  | |  | |
| `kinds-of-question` | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | |
| `level-from-score` | |  | |  | met | met | |  | |  | |  | | met | met | |  | | met | |  |
| `live-score-board` | |  | |  | |  | met, except: the board shows each result as its attempt ends, by entry number without the candidate's name, and no value of an attempt in progress | | met, except: the board shows each result as its attempt ends, by entry number without the candidate's name, and no value of an attempt in progress | | met, except: the board shows each result as its attempt ends, by entry number without the candidate's name, and no value of an attempt in progress | met, except: the board shows each result as its attempt ends, by entry number without the candidate's name, and no value of an attempt in progress | |  | |  | |  | |  | |
| `make-up-examination` | |  | |  | |  | |  | |  | |  | | met | |  | |  | |  | |
| `marker-scored-response` | | met | met | met | |  | | met | |  | |  | |  | | met | | met | met | |  |
| `microphone-tone-and-silence` | |  | |  | |  | | met, except: the screen says that the recording runs and how long it still does, without a tone, and it ends at its time or when the candidate goes on, and at no silence | |  | |  | |  | |  | |  | |  | |
| `minimum-time-of-a-part` | |  | |  | |  | |  | |  | |  | met | |  | |  | |  | |  |
| `move-on-confirmed-when-unanswered` | |  | |  | met | |  | |  | |  | |  | |  | |  | |  | |  |
| `multistage-adaptive` | |  | |  | |  | |  | |  | |  | |  | |  | |  | met | |  |
| `neighbours-see-different-items` | |  | |  | |  | |  | |  | met | |  | |  | |  | |  | |  |
| `no-links-out-of-attempt` | |  | |  | |  | |  | | met | |  | |  | |  | |  | |  | |
| `no-rank-when-terminated` | |  | |  | |  | |  | |  | |  | |  | |  | |  | | met | |
| `no-report-when-terminated` | |  | |  | |  | |  | |  | |  | |  | |  | |  | | met | |
| `no-return-to-ended-part` | |  | |  | met | |  | met | | met | |  | met | |  | met | met | met | |  | |
| `no-return-to-previous-question` | met | |  | | met | |  | met | |  | |  | |  | | met | | met | |  | |
| `non-latin-scripts-shown` | met | |  | | met | met | |  | |  | |  | |  | |  | |  | |  | |
| `overall-from-part-scores` | met | met | met | met | met | met | met | | met | | met | met | |  | | met | met | met | met | |  |
| `part-score` | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | |
| `part-scores-shown-to-candidate` | | met | met | met | met | met | met | met | met | |  | met | met | met | met | met | met | met | | met | |
| `points-for-each-right-part` | |  | |  | |  | | met | |  | |  | |  | |  | |  | |  | |
| `practice-before-test` | |  | |  | |  | |  | |  | |  | | met | met | |  | |  | met | |
| `preparation-then-response` | |  | |  | |  | |  | |  | |  | |  | |  | | met | met | |  |
| `proctoring-service-linked` | |  | |  | |  | |  | | met | |  | |  | |  | |  | |  | |
| `question-counts-for-two-skills` | |  | |  | |  | | met | |  | |  | |  | |  | |  | |  | |
| `question-list-marks-answered` | | met | met | met | met | | met | | met | | met | met | met | |  | |  | met | |  | |
| `question-list-shows-chosen-option` | |  | |  | |  | met | | met | | met | met | met | |  | |  | |  | |  |
| `quota-cut-by-rank` | met | |  | |  | |  | | met | |  | met | |  | |  | |  | |  | |
| `rank-among-candidates` | met | |  | |  | | met | | met | | met | met | |  | |  | |  | |  | |
| `rank-shown-to-candidate` | |  | |  | |  | |  | |  | |  | |  | |  | |  | |  | met |
| `reading-time-before-recording` | |  | |  | |  | | met | |  | |  | |  | |  | |  | |  | |
| `recording-continues-across-questions` | | met | met | met | |  | |  | |  | |  | |  | |  | |  | |  | |
| `recording-plays-once-by-itself` | |  | |  | |  | | met | |  | |  | |  | | met | met | met | |  | |
| `remaining-time-shown` | | met | met | met | met | | met | met | met | | met | met | met | |  | |  | met | |  | |
| `report-downloaded-by-candidate` | |  | |  | |  | met | met | met | | met | met | met | |  | |  | met | | met | |
| `report-verified-by-code` | |  | |  | |  | met | met | met | | met | met | | met | |  | | met | |  | |
| `response-marked-by-a-program` | |  | |  | |  | | met | |  | |  | |  | |  | |  | |  | |
| `result-lookup-by-number` | | met | met | met | |  | |  | |  | |  | | met | |  | |  | |  | |
| `results-released-later` | met | met | met | met | | met | | met | | met | |  | | met | met | | met | met | | met | |
| `scaled-ability-at-completion` | |  | |  | |  | |  | |  | |  | |  | |  | |  | met | |  |
| `scaled-score-from-a-table` | | met | met | met | met | met | | met | |  | |  | |  | met | met | met | met | met | |  |
| `score-at-end-equals-published` | |  | |  | |  | |  | met | |  | met | |  | |  | |  | |  | |
| `score-by-option-weight` | met | |  | |  | | met | | met | met | met | met | |  | |  | | met | |  | |
| `score-from-irt-model` | |  | |  | |  | |  | |  | |  | | met | |  | |  | |  | |
| `score-shown-at-end` | |  | |  | met | | met | | met | | met | met | met | |  | met | |  | met | |  |
| `screen-reader-operation` | |  | |  | |  | |  | |  | |  | | met | |  | |  | |  | |
| `seb-browser-exam-key` | |  | |  | |  | |  | | met | |  | |  | |  | |  | |  | |
| `seb-config-at-start` | |  | |  | |  | |  | | met | |  | |  | |  | |  | |  | |
| `seb-config-key` | |  | |  | |  | |  | | met | |  | |  | |  | |  | |  | |
| `seb-mismatch-stops` | |  | |  | |  | |  | | met | |  | |  | |  | |  | |  | |
| `seb-quit` | |  | |  | |  | |  | | met | |  | |  | |  | |  | |  | |
| `slip-with-photo` | |  | |  | |  | |  | |  | |  | | met | |  | |  | |  | |
| `spoken-response-recorded` | |  | |  | |  | | met | |  | |  | |  | | met | | met | |  | |
| `staff-roles-of-an-examination` | |  | |  | |  | |  | |  | |  | | met | |  | |  | |  | |
| `standard-score-across-candidates` | |  | |  | |  | |  | |  | |  | |  | |  | |  | | met | |
| `start-code` | |  | |  | |  | met | | met | | met | met | met | met | met | |  | |  | |  |
| `start-without-invigilator` | |  | |  | |  | |  | |  | |  | |  | |  | |  | |  | met |
| `subtests-on-the-clock` | |  | |  | |  | |  | | met, except: a part closes later for a candidate by their additional time for it, and by the time their attempt was suspended or granted in it or stayed in earlier parts past their close | |  | |  | |  | |  | |  | |
| `tablet-delivery` | met | |  | |  | |  | |  | |  | |  | |  | |  | |  | |  |
| `threshold-per-part` | met | |  | |  | met | |  | met | |  | met | |  | |  | |  | |  | |
| `time-limit-of-a-part` | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | met | |
| `time-limit-per-question` | |  | |  | |  | | met | |  | |  | |  | | met | | met | |  | |
| `time-warning-before-the-end` | | met | met | met | |  | |  | |  | |  | |  | |  | |  | |  | |
| `timed-group-within-a-part` | |  | |  | |  | |  | |  | |  | |  | |  | |  | met | met | |
| `timer-hidden-by-candidate` | |  | |  | |  | |  | |  | |  | |  | |  | | met | |  | |
| `total-across-stages` | |  | |  | |  | |  | |  | met | |  | |  | |  | |  | |  |
| `traits-of-one-response` | |  | |  | |  | | met | |  | |  | |  | |  | |  | |  | |
| `two-stage-adaptive` | |  | |  | |  | |  | |  | |  | |  | | met | |  | |  | |
| `unscored-items` | |  | |  | |  | | met | |  | |  | | met | met | |  | |  | |  |
| `volume-control` | | met | met | met | |  | | met | |  | |  | |  | | met | |  | |  | |
| `warning-in-the-last-seconds` | |  | |  | |  | |  | |  | |  | met, except: the last warning comes with a minute left; from then on the time is shown, also where the candidate hid it, and counts each second | |  | |  | |  | |  |
| `word-count-shown` | | met | met | met | |  | | met | |  | |  | |  | | met | | met | |  | |
| `writing-box-keeps-text-in` | |  | |  | |  | | met | |  | |  | |  | | met | | met | |  | |

## Outside a simulation

| Demand | Testing programmes | Why |
|---|---|---|
| `biometric-identity` | EPS-TOPIK, IELTS Academic, IELTS for UKVI, IELTS General Training, PPPK, PTE Academic, Seleksi Kedinasan, SKB CPNS, SKD CPNS, TOEIC | The design decision "What Provatia leaves out, and why" leaves out fingerprints and the recognition of faces: an invigilator checks who sits against the photo the organisation holds. |
| `booked-slot` | UKBI Adaptif | The design decision "What Provatia leaves out, and why" leaves the booking of a session in each owner's portal. |
| `examiner-interview` | IELTS Academic, IELTS for UKVI, IELTS General Training | The design decision "What Provatia leaves out, and why" leaves out an interview that a person holds in a room: the simulations of IELTS hold no Speaking. |
| `identity-typed-at-start` | TBS LPDP, TKA, TKA SD/MI and SMP/MTs | The design decision "What Provatia leaves out, and why" leaves out a birth date typed at the start: the platform holds no birth date, and an invigilator checks who sits against the photo. |
| `in-person-practical` | Seleksi Kedinasan, SKB CPNS | The design decision "What Provatia leaves out, and why" leaves out an interview held by video inside Provatia and a test that a person holds in a room, whose score enters as a context value of the entry. |
| `offline-delivery` | TKA | The design decision "What Provatia leaves out, and why" leaves out delivery without a connection to the installation: its answer key and clock would sit on a machine in the room, where whoever takes or watches the examination can read and change them. |
| `registration-and-payment` | PTE Academic, UKBI Adaptif | The design decision "What Provatia leaves out, and why" leaves registration, payment, and documents in each owner's portal, from which candidates are imported. |
| `retake-after-a-wait` | JFT-Basic, UKBI Adaptif | The design decision "What Provatia leaves out, and why" leaves who may register again, and when, to each owner's portal. |
| `time-held-while-a-question-opens` | TBS LPDP | The design decision "What Provatia leaves out, and why" leaves out a clock that waits for the candidate's browser: whoever holds the browser could hold the time. An invigilator gives a candidate whose connection failed more time. |
| `video-proctoring-in-provatia` | IELTS for UKVI, SIMAK UI, TBS LPDP | The design decision "What Provatia leaves out, and why" leaves out recordings of the candidate's camera or screen: a programme that proctors at home links a proctoring service of its own. |

## Exceptions

| Demand | Exception | Why |
|---|---|---|
| `answer-locked-once-chosen` | an option chosen becomes the answer once the candidate confirms it, and may be changed until then | WCAG 2.2 success criterion 3.3.4 asks that a response that cannot be changed be confirmed first (design decision "Rules of an examination are settings of the delivery"). |
| `flags-cleared-before-the-end` | the candidate may end the part with questions flagged | A flag is a note that the candidate's device keeps for them and tells nobody, so nothing that decides an end can ask for it (design decision "Rules of an examination are settings of the delivery"). |
| `live-score-board` | the board shows each result as its attempt ends, by entry number without the candidate's name, and no value of an attempt in progress | A value that moves as a candidate answers would tell the candidate, and anyone beside them, whether an answer is right; and a name beside a score publishes more of a candidate than the entry number, which they know as their own, needs to. |
| `microphone-tone-and-silence` | the screen says that the recording runs and how long it still does, without a tone, and it ends at its time or when the candidate goes on, and at no silence | A silence of some seconds may be a candidate who thinks or who stutters, and an answer is recorded once (design decision "The same behaviour, not the same look"). |
| `subtests-on-the-clock` | a part closes later for a candidate by their additional time for it, and by the time their attempt was suspended or granted in it or stayed in earlier parts past their close | WCAG 2.2 success criterion 2.2.1 asks that a time limit extend for who needs it, and an invigilator expects a suspension and a grant to keep a candidate's time (design decision "Rules of an examination are settings of the delivery"). |
| `warning-in-the-last-seconds` | the last warning comes with a minute left; from then on the time is shown, also where the candidate hid it, and counts each second | WCAG 2.2 success criterion 2.2.1 gives a person at least 20 seconds to act on a warning (design decision "Rules of an examination are settings of the delivery"). |

## Written or imported

Who brings what each reference simulation asks for: `written`, staff write all of it in the editor of questions; `template`, a [test template](README.md#test-templates) brings all of it; a number, one of these brings that many of those asked for; `import`, only a package brings it. What the templates leave out stands with its reason [below](#left-out-of-the-templates).

| Asked for | EPS-TOPIK | IELTS Academic | IELTS for UKVI | IELTS General Training | JFT-Basic | JLPT | PPPK | PTE Academic | Seleksi Kedinasan | SIMAK UI | SKB CPNS | SKD CPNS | TBS LPDP | TKA | TKA SD/MI and SMP/MTs | TOEFL iBT | TOEFL ITP | TOEIC | UKBI Adaptif | UTBK SNBT |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Questions | written | 54 of 60 | 52 of 59 | 46 of 54 | written | written | written | 24 of 65 | written | written | written | written | written | 685 of 698 | 120 of 133 | 93 of 96 | written | written | 84 of 109 | 160 of 163 |
| Questions of the kind `one_answer` | 40 | 45 | 41 | 37 | 44 | 67 | 145 | 7 | 140 | 190 | 110 | 110 | 60 | 229 | 40 | 70 | 115 | 200 | 80 | 57 |
| Questions of the kind `several_answers` | | 1 | 1 | 1 | |  | | 4 | |  | |  | | 228 | 40 | |  | |  | |
| Questions of the kind `statements` | | 4 | 4 | 4 | |  | |  | |  | |  | | 228 | 40 | |  | |  | 54 |
| Questions of the kind `typed` | |  | |  | |  | |  | |  | |  | |  | |  | |  | | 49 |
| Questions of the kind `essay` | | 2 | 4 | 2 | |  | |  | |  | |  | |  | | 2 | | 8 | 2 | |
| Questions of the kind `spoken` | |  | |  | |  | |  | |  | |  | |  | | 11 | | 11 | 2 | |
| Questions of the kind `gaps` | | 2 | 2 | 2 | |  | | 11 | |  | |  | |  | | 10 | |  | |  |
| Questions of the kind `words` | |  | |  | |  | | 2 | |  | |  | |  | |  | 25 | |  | |
| Questions of the kind `parts` | |  | |  | 2 | |  | |  | |  | |  | |  | |  | |  | |
| Passages that questions share | written | written | written | written | written | written | | written | written | written | |  | | written | written | written | written | written | written | written |
| Questions with a sound of their own | written | |  | | written | written | | written | |  | |  | |  | | written | written | written | |  |
| Questions with weights of item response theory | |  | |  | |  | |  | |  | |  | | import | |  | |  | import | |
| Test parts and sections, with their questions in order | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template |
| Sections that count for nothing, such as practice and surveys | |  | |  | |  | | import | |  | |  | template | import | import | |  | |  | import |
| Moving freely within a test part, or only onwards | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template |
| Time limits | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template |
| Least times | template | |  | |  | |  | |  | |  | | template | |  | |  | |  | |
| Answers taken after a time limit | |  | |  | |  | |  | |  | |  | |  | | template | | template | template | |
| Answers and explanations shown after the test | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template |
| Questions drawn or shuffled for each attempt | |  | |  | |  | |  | |  | template | |  | |  | |  | |  | |
| Versions of one question, of which each attempt draws one | | import | | import | |  | |  | |  | |  | |  | import | |  | |  | |
| Scores that sum the points of questions | template | template | template | template | template | template | template | import | template | template | template | template | template | 23 of 24 | template | template | template | template | template | template |
| Names by which candidates read scores | template | template | 5 of 6 | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template | template |
| Pass marks | template | |  | |  | template | |  | template | |  | template | |  | |  | |  | |  |
| Weights of questions in a score | | template | template | template | |  | |  | |  | |  | |  | |  | |  | |  |
| Scores and levels from a table | | template | template | template | template | template | | template | |  | |  | | template | template | template | template | template | template | |
| Totals computed from other scores | | template | import | template | | template | |  | |  | |  | |  | | template | template | template | |  |
| Scores computed over all candidates | |  | |  | |  | |  | |  | |  | | template | |  | |  | template | template |
| Scores that count an earlier stage | |  | |  | |  | |  | |  | template | |  | |  | |  | |  | |
| Test parts that a candidate chooses | |  | import | |  | |  | |  | | import | |  | import | |  | | import | import | |
| Test parts that follow from the points before | |  | |  | |  | |  | |  | |  | |  | | template | |  | template | |

## Questions the editor does not write

| Testing programme | Questions | Why |
|---|---|---|
| IELTS Academic | 6 | aria-label of qti-text-entry-interaction is nothing a question of the assessment platform states so |
| IELTS for UKVI | 7 | aria-label of qti-text-entry-interaction is nothing a question of the assessment platform states so |
| IELTS General Training | 8 | aria-label of qti-text-entry-interaction is nothing a question of the assessment platform states so |
| PTE Academic | 3 | qti-correct-response is nothing a question of the assessment platform holds there; and 3 more |
| PTE Academic | 2 | qti-order-interaction is nothing a question of the assessment platform holds there |
| PTE Academic | 27 | qti-outcome-declaration CONTENT is nothing a question of the assessment platform holds there; and 3 more |
| PTE Academic | 2 | qti-outcome-declaration CONTENT is nothing a question of the assessment platform holds there; and 4 more |
| PTE Academic | 1 | qti-outcome-declaration CONTENT is nothing a question of the assessment platform holds there; and 5 more |
| PTE Academic | 1 | qti-outcome-declaration CONTENT is nothing a question of the assessment platform holds there; and 7 more |
| PTE Academic | 5 | qti-outcome-declaration VOCABULARY is nothing a question of the assessment platform holds there; and 1 more |
| TKA | 12 | qti-correct-response is missing, which a question of the assessment platform states |
| TKA | 1 | the right column of a statement in qti-correct-response is missing, which a question of the assessment platform states |
| TKA SD/MI and SMP/MTs | 12 | qti-correct-response is missing, which a question of the assessment platform states |
| TKA SD/MI and SMP/MTs | 1 | the right column of a statement in qti-correct-response is missing, which a question of the assessment platform states |
| TOEFL iBT | 3 | placeholder-text of qti-text-entry-interaction is nothing a question of the assessment platform states so; and 1 more |
| UKBI Adaptif | 25 | identifier of qti-variable is nothing a question of the assessment platform states so; and 7 more |
| UTBK SNBT | 2 | qti-correct-response is missing, which a question of the assessment platform states |
| UTBK SNBT | 1 | the right column of a statement in qti-correct-response is missing, which a question of the assessment platform states |

## Left out of the templates

| Left out | Testing programmes | Why |
|---|---|---|
| The whole test | IELTS for UKVI | Its candidates choose the Academic or the General Training form, and each form is the test of a testing programme of its own, whose template serves it. |
| Sections that count for nothing, such as practice and surveys | PTE Academic, TKA, TKA SD/MI and SMP/MTs, UTBK SNBT | An author fills what gives points. |
| The choice of parts | SKB CPNS, TKA, TOEIC, UKBI Adaptif | A template is whole for one candidate, and each choice has its own. |
| The total of every part that a candidate takes | TKA | The total of a template is of its own parts. |
| The versions of a question, of which each candidate meets one | IELTS Academic, IELTS General Training, TKA SD/MI and SMP/MTs | An author writes a question for every candidate of the test. |
| A correction that two answers make right | UKBI Adaptif | A question of the editor has one right answer among its options. |
| A score for each trait of a response | PTE Academic | A question of the editor has one score, which its marker gives for the traits together. |
| A score computed from abilities | TKA, UKBI Adaptif | An author's question has no parameters of item response theory; the score is standardised over the cohort. |

## Scores left out

| Testing programme | Score its owner reports | Why no candidate reads it |
|---|---|---|
| EPS-TOPIK | Whether the candidate passed | HRD Korea lists those who passed by merit within the number sought, which the rank of an examination and its cut say. PASS says only that the least score is reached. |
| EPS-TOPIK | What the result sheet gives beside the total | Open: the sheet opens with the passport number and the birthday of who took the test, so whether it gives Reading and Listening is not known. |
| IELTS Academic | The band score of Speaking | The simulation holds no Speaking, which an examiner hears in an interview. |
| IELTS for UKVI | The band score of Speaking | The simulation holds no Speaking, which an examiner hears in an interview. |
| IELTS General Training | The band score of Speaking | The simulation holds no Speaking, which an examiner hears in an interview. |
| JLPT | The percentile rank | It places a candidate among those of the six latest tests, whose scores the owners alone hold. |
| PTE Academic | The Skills Profile | Pearson publishes neither how it is computed nor its scale. |
| Seleksi Kedinasan | The scores of the further tests of PKN STAN | Open: PKN STAN weighs these scores into who passes, and names no place where a participant reads them. |
| TBS LPDP | Whether the candidate passes the selection | LPDP announces it days after the test, and publishes neither the least score nor the rule. |
| TKA | The categories Baik, Memadai, and Kurang | The guide publishes no score at which any of the three begins. |
| TKA SD/MI and SMP/MTs | The categories Baik, Memadai, and Kurang | The guide publishes no score at which any of the three begins. |
| TOEFL iBT | The comparable overall score of 0 to 120 | ETS reports it for two years after January 2026 as the midpoint of a range, and publishes the lower end of each range alone. |
| TOEFL iBT | MyBest scores | They join the best section scores of several test dates, and a result is of one. |
| TOEIC | The share of right answers in each ability of Listening and Reading | The handbook names ten abilities, and not which questions measure each. |
| TOEIC | The levels of pronunciation and of intonation and stress | A marker gives each spoken answer one score, from which no such level follows. |
| TOEIC | The descriptions of the ability at each score | They are texts of ETS, which a simulation does not copy. |

## Placeholders

| Testing programme | Values | Why |
|---|---|---|
| IELTS Academic | `/parts/1/sections/0/conversion` | The partners publish no table of a test version, only the average marks out of 40 for bands 5 to 8, which "will vary slightly from test version to test version" (SD); the reference simulation's table passes through those averages, 15 marks for band 5, 23 for 6, 30 for 7, and 35 for 8, and runs linearly between them, to 0 at 0 marks and 9 at 40, each band rounded to the nearest half, the half up. |
| IELTS Academic | `/parts/1/sections/0/parallelForms` | The partners say that large item banks keep two test takers from seeing the same questions, and not how large a bank is; the reference simulation holds two versions of each question of Reading, so that two candidates can be given a paper with no question in common. |
| IELTS Academic | `/parts/2/sections/0/conversion` | The partners state that Task 2 counts twice as much as Task 1, and not how the Writing band is rounded; the reference simulation rounds (Task 1 + 2 × Task 2) / 3 to the nearest half band, the half up. |
| IELTS Academic | `/scores/0/conversion` | The partners publish no table of a test version, only the average marks out of 40 for bands 5 to 8, which "will vary slightly from test version to test version" (SD); the reference simulation's table passes through those averages, 16 marks for band 5, 23 for 6, 30 for 7, and 35 for 8, and runs linearly between them, to 0 at 0 marks and 9 at 40, each band rounded to the nearest half, the half up. |
| IELTS for UKVI | `/parts/1/sections/0/conversion` | The table of Reading of IELTS Academic, the form a candidate of IELTS for UKVI takes there; the partners publish none of a test version. |
| IELTS for UKVI | `/parts/2/sections/0/conversion` | The table of Reading of IELTS General Training, the form a candidate of IELTS for UKVI takes there; the partners publish none of a test version. |
| IELTS for UKVI | `/parts/3/sections/0/conversion`, `/parts/4/sections/0/conversion` | The rounding of Writing of IELTS Academic, which both forms of IELTS for UKVI score alike; the partners do not say how the Writing band is rounded. |
| IELTS for UKVI | `/scores/0/conversion` | The table of Listening of IELTS Academic, which IELTS for UKVI shares; the partners publish none of a test version. |
| IELTS General Training | `/parts/1/sections/0/conversion` | The partners publish no table of a test version, only the average marks out of 40 of General Training Reading for bands 4 to 7, which "will vary slightly from test version to test version" (SD); the reference simulation's table passes through those averages, 15 marks for band 4, 23 for 5, 30 for 6, and 35 for 7, and runs linearly between them, to 0 at 0 marks and 9 at 40, each band rounded to the nearest half, the half up. |
| IELTS General Training | `/parts/1/sections/0/parallelForms` | The partners do not say how large the bank of Reading is; the simulation holds two versions of each question, as that of IELTS Academic does. |
| IELTS General Training | `/parts/2/sections/0/conversion` | The rounding of Writing of IELTS Academic, which General Training scores alike; the partners do not say how the Writing band is rounded. |
| IELTS General Training | `/scores/0/conversion` | The table of Listening of IELTS Academic, whose Listening is the same test; the partners publish none of a test version. |
| JFT-Basic | `/parts/0/sections/0/maximum`, `/parts/0/sections/0/scoring`, `/parts/1/sections/0/maximum`, `/parts/1/sections/0/scoring`, `/parts/2/sections/0/maximum`, `/parts/2/sections/0/scoring`, `/parts/3/sections/0/maximum`, `/parts/3/sections/0/scoring`, `/scores/0`, `/scores/0/conversion` | The Japan Foundation scores by equating, and publishes neither the points of a question nor a table from them to its scale. |
| JLPT | `/parts/0/sections/0/maximum`, `/parts/0/sections/0/scoring`, `/parts/1/sections/0/maximum`, `/parts/1/sections/0/scoring`, `/parts/1/sections/1/maximum`, `/parts/1/sections/1/scoring`, `/parts/2/sections/0/conversion`, `/parts/2/sections/0/maximum`, `/parts/2/sections/0/scoring`, `/scores/0`, `/scores/0/conversion` | The owners score by item response theory and equating, and publish neither the points of a question nor a table from them to the scaled scores. |
| PTE Academic | `/parts/1/sections/0/maximum`, `/parts/1/sections/0/scoring` | Pearson gives Pronunciation and Oral Fluency 0 to 5 (SG pp. 15 and 16), and says of Content only that its maximum "depends on the length of the question prompt" (SG p. 15); the reference simulation gives it 5 too. |
| PTE Academic | `/scores/0/conversion`, `/scores/1/conversion`, `/scores/2/conversion`, `/scores/3/conversion`, `/scores/4/conversion` | Pearson publishes neither the weight of a question nor a conversion of points to the scale; the reference simulation counts every point alike and converts them linearly, none to 10 and all to 90, each to the step of 5 at or below it. |
| Seleksi Kedinasan | `/parts/1/sections/0/maximum`, `/parts/1/sections/0/questions`, `/parts/1/sections/0/scoring`, `/parts/1/sections/1/maximum`, `/parts/1/sections/1/questions`, `/parts/1/sections/1/scoring`, `/parts/1/sections/2/maximum`, `/parts/1/sections/2/questions`, `/parts/1/sections/2/scoring`, `/parts/1/sections/3/maximum`, `/parts/1/sections/3/questions`, `/parts/1/sections/3/scoring`, `/parts/1/sections/4/maximum`, `/parts/1/sections/4/questions`, `/parts/1/sections/4/scoring`, `/parts/1/sections/5/maximum`, `/parts/1/sections/5/questions`, `/parts/1/sections/5/scoring`, `/parts/1/timeLimit` | PKN STAN publishes the parts of its Seleksi Lanjutan, and neither their number of questions, their time, nor their scoring. |
| Seleksi Kedinasan | `/parts/1/sections/4/sharing/0` | PKN STAN names Reading Comprehension and publishes no question of it; the reference simulation gives its five questions one text. |
| SIMAK UI | `/parts/0/sections/0/questionKinds/0`, `/parts/1/sections/0/questionKinds/0`, `/parts/2/sections/0/questionKinds/0`, `/parts/3/sections/0/questionKinds/0`, `/parts/4/sections/0/questionKinds/0` | Universitas Indonesia does not publish the number of options of a question. |
| SIMAK UI | `/parts/4/sections/0/sharing/0` | Universitas Indonesia names Vocabulary and Reading Comprehension and publishes no question of it; the reference simulation asks ten questions without a text. |
| SIMAK UI | `/parts/4/sections/0/sharing/1` | Universitas Indonesia publishes neither the number of texts nor the questions of each; the reference simulation gives each text five. |
| SIMAK UI | `/total` | Universitas Indonesia gives the scoring of each subtest, and how they make the result only behind the account of each applicant at enrollment.ui.ac.id. |
| SKB CPNS | `/parts/1/sections/0/maximum`, `/parts/1/sections/0/questions`, `/parts/1/sections/0/scoring`, `/parts/1/timeLimit` | Neither Kementerian PANRB nor BKN publishes the number of questions, the time, or the scoring of a psychological test that an agency adds to SKB. |
| SKB CPNS | `/stages/scale` | Kementerian PANRB states the weight of each stage, and not the scale on which the two are added; the reference simulation takes each score as a share of its maximum, on a scale of 100. |
| TBS LPDP | `/parts/0/minimumTime`, `/parts/2/minimumTime`, `/parts/4/minimumTime` | LPDP says that each subtest has a least time, and of none how long it is. In a picture of 2024 in its guide, p. 16, the instructions of its try-out give 5 minutes; the reference simulation takes one, so that a run of it stays short. |
| TBS LPDP | `/parts/0/sections/0/maximum` | The 23 questions of the subtest at 1 point each, since LPDP does not publish the greatest score. |
| TBS LPDP | `/parts/0/sections/0/questionKinds/0`, `/parts/2/sections/0/questionKinds/0`, `/parts/4/sections/0/questionKinds/0` | LPDP does not publish the number of options of a question. The question in the picture of its present screens, p. 17 of the guide, has five, and the instructions of its try-out, p. 16, say that its questions do not show the real ones. |
| TBS LPDP | `/parts/0/sections/0/scoring`, `/parts/2/sections/0/scoring`, `/parts/4/sections/0/scoring` | LPDP publishes neither the points of an answer nor whether a wrong one costs any. |
| TBS LPDP | `/parts/2/sections/0/maximum` | The 25 questions of the subtest at 1 point each, since LPDP does not publish the greatest score. |
| TBS LPDP | `/parts/4/sections/0/maximum` | The 12 questions of the subtest at 1 point each, since LPDP does not publish the greatest score. |
| TBS LPDP | `/total` | The result that LPDP shows lists a score for each subtest and none for the whole test; the reference simulation sums the subtests' points into SCORE, which staff read. |
| TKA | `/cohortScore/method` | TAK25 states that TKA of 2025 was scored by a two-parameter logistic model and scaled to 0 to 100; K56 states the scale of 200 to 800 for 2026 and no method, and the ministry publishes no item parameters. The reference simulation estimates the ability by that model and places it at a mean of 500 and a standard deviation of 100, which put 200 and 800 three deviations away. |
| TKA | `/parts/0/sections/0/questions` | No document of the ministry says what the practice holds; the reference simulation asks one question of each kind. |
| TKA | `/parts/1/sections/0/maximum`, `/parts/3/sections/0/maximum`, `/parts/6/sections/0/maximum`, `/parts/7/sections/0/maximum`, `/parts/8/sections/0/maximum`, `/parts/9/sections/0/maximum`, `/parts/10/sections/0/maximum`, `/parts/11/sections/0/maximum`, `/parts/12/sections/0/maximum`, `/parts/13/sections/0/maximum`, `/parts/14/sections/0/maximum`, `/parts/15/sections/0/maximum`, `/parts/16/sections/0/maximum`, `/parts/17/sections/0/maximum`, `/parts/18/sections/0/maximum`, `/parts/19/sections/0/maximum`, `/parts/20/sections/0/maximum`, `/parts/21/sections/0/maximum`, `/parts/22/sections/0/maximum`, `/parts/23/sections/0/maximum`, `/parts/24/sections/0/maximum`, `/parts/25/sections/0/maximum` | The subject's 30 questions at the placeholder scoring. |
| TKA | `/parts/1/sections/0/scoring`, `/parts/3/sections/0/scoring`, `/parts/5/sections/0/scoring`, `/parts/6/sections/0/scoring`, `/parts/7/sections/0/scoring`, `/parts/8/sections/0/scoring`, `/parts/9/sections/0/scoring`, `/parts/10/sections/0/scoring`, `/parts/11/sections/0/scoring`, `/parts/12/sections/0/scoring`, `/parts/13/sections/0/scoring`, `/parts/14/sections/0/scoring`, `/parts/15/sections/0/scoring`, `/parts/16/sections/0/scoring`, `/parts/17/sections/0/scoring`, `/parts/18/sections/0/scoring`, `/parts/19/sections/0/scoring`, `/parts/20/sections/0/scoring`, `/parts/21/sections/0/scoring`, `/parts/22/sections/0/scoring`, `/parts/23/sections/0/scoring`, `/parts/24/sections/0/scoring`, `/parts/25/sections/0/scoring` | The ministry does not publish how a response is scored, nor whether a question of several answers earns part of its points; the reference simulation gives a right answer 1 point and any other answer 0, from which the subject's score is computed over the candidates. |
| TKA | `/parts/2/sections/0/questionKinds/0`, `/parts/4/sections/0/questionKinds/0` | The ministry does not publish the questions of its surveys; the reference simulation asks for one of four options. |
| TKA | `/parts/2/sections/0/questions`, `/parts/4/sections/0/questions` | The ministry does not publish the number of questions of its surveys; the reference simulation asks five. |
| TKA | `/parts/5/sections/0/maximum` | The subject's 25 questions at the placeholder scoring. |
| TKA | `/total` | The ministry reports a score for each subject and none for the whole test; the reference simulation sums the points of the five subjects a candidate takes into SCORE, which staff read. |
| TKA SD/MI and SMP/MTs | `/parts/0/sections/0/questions` | Neither K56 nor SP256 says what the ten minutes of practice hold; the reference simulation asks one question of each kind of SD/MI and SMP/MTs. |
| TKA SD/MI and SMP/MTs | `/parts/1/sections/0/conversion`, `/parts/3/sections/0/conversion` | SP428 names the scoring of SD/MI and SMP/MTs of 2026 classical, on a scale of 0 to 100, and gives no formula; the reference simulation reports the share of the 30 points earned, times 100, to two decimals. |
| TKA SD/MI and SMP/MTs | `/parts/1/sections/0/maximum`, `/parts/3/sections/0/maximum` | The subject's 30 questions at the placeholder scoring. |
| TKA SD/MI and SMP/MTs | `/parts/1/sections/0/parallelForms`, `/parts/3/sections/0/parallelForms` | K56 leaves the number of parallel forms of a subject to each district, at least one; the reference simulation gives each candidate one of two versions of each question, of its kind and with its answer. |
| TKA SD/MI and SMP/MTs | `/parts/1/sections/0/scoring`, `/parts/3/sections/0/scoring` | The ministry calls its scoring of 2026 classical and does not publish how a response is scored, nor whether a question of several answers earns part of its points; the reference simulation gives a right answer 1 point and any other answer 0. |
| TKA SD/MI and SMP/MTs | `/parts/2/sections/0/questionKinds/0`, `/parts/4/sections/0/questionKinds/0` | The surveys of SD/MI and SMP/MTs are not published; each question of the reference simulation's asks for one of four options. |
| TKA SD/MI and SMP/MTs | `/parts/2/sections/0/questions`, `/parts/4/sections/0/questions` | Neither K56 nor SP256 gives the number of questions of a survey; the reference simulation asks five. |
| TKA SD/MI and SMP/MTs | `/total` | The ministry reports a score for each subject and none for the whole test; the reference simulation sums the points of the two subjects into SCORE, which staff read. |
| TOEFL iBT | `/parts/0/routing`, `/parts/3/routing` | ETS does not publish the points of the first module that lead to the upper second module; the reference simulation routes a candidate with 12 of its 20 points, 60%, to the upper module. |
| TOEFL iBT | `/parts/3/sections/0/questionTimeLimit` | ETS says that a clock shows the time of each question of Listening, and not how long it is; the reference simulation gives each question the module's time shared among its 20 questions. |
| TOEFL iBT | `/parts/4/sections/0/questionTimeLimit`, `/parts/5/sections/0/questionTimeLimit` | ETS says that a clock shows the time of each question of Listening, and not how long it is; the reference simulation gives each question the module's time shared among its 15 questions. |
| TOEFL iBT | `/parts/6/navigation` | ETS does not say whether a candidate may go back in Writing; the reference simulation leads through its tasks in order. |
| TOEFL iBT | `/parts/6/sections/0/timeLimit` | ETS says that one clock times the ten questions, and not for how long; the reference simulation gives them the 6 minutes of Writing's 23 that the other two tasks leave. |
| TOEFL iBT | `/parts/7/navigation` | ETS does not say whether a candidate may go back in Speaking; the reference simulation leads through its questions in order. |
| TOEFL iBT | `/scores/0/conversion`, `/scores/1/conversion` | ETS converts the points of both modules, weighing the difficulty of the second, by equating based on item response theory (TF Q11), and publishes no table; the reference simulation converts the points linearly, 0 to band 1 and 35 to band 6, each rounded to the nearest half, the half up. |
| TOEFL iBT | `/scores/2/conversion` | ETS converts the raw points of Writing by weighted equipercentile linking (TF Q11) and publishes no table; the reference simulation converts the points linearly, 0 to band 1 and 20 to band 6, each rounded to the nearest half, the half up. |
| TOEFL iBT | `/scores/3/conversion` | ETS converts the raw points of Speaking by weighted equipercentile linking (TF Q11) and publishes no table; the reference simulation converts the points linearly, 0 to band 1 and 55 to band 6, each rounded to the nearest half, the half up. |
| TOEFL ITP | `/parts/0/sections/0/conversion` | ETS converts the points of each form to the scale by equating based on item response theory, and publishes no table of a form it sets; the reference simulation converts the points linearly, 0 to 31 and 50 to 68, rounded half up. |
| TOEFL ITP | `/parts/1/sections/0/conversion` | ETS converts the points of each form to the scale by equating based on item response theory, and publishes no table of a form it sets; the reference simulation converts the points linearly, 0 to 31 and 40 to 68, rounded half up. |
| TOEFL ITP | `/parts/2/sections/0/conversion` | ETS converts the points of each form to the scale by equating based on item response theory, and publishes no table of a form it sets; the reference simulation converts the points linearly, 0 to 31 and 50 to 67, rounded half up. |
| TOEIC | `/scores/0/conversion`, `/scores/1/conversion` | ETS converts the number of right answers to its scale by a table of each form, which it does not release. |
| TOEIC | `/scores/2/conversion`, `/scores/3/conversion` | ETS converts the ratings to its scale by a table it does not publish. |
| UKBI Adaptif | `/cohortScore/method` | Badan Bahasa publishes the scale of 251 to 800 and neither the parameters of its items nor how an ability is placed on the scale. The reference simulation gives each item the discrimination 1 and a difficulty from -2 to 2, and places an ability from -4 to 4 on 251 to 800: the mean 525.5 and the standard deviation 68.62. |
| UKBI Adaptif | `/parts/0/routing`, `/parts/1/routing`, `/parts/2/routing`, `/parts/4/routing`, `/parts/5/routing`, `/parts/6/routing`, `/parts/8/routing`, `/parts/9/routing`, `/parts/10/routing` | Badan Bahasa publishes neither the order of the testlets, nor the questions of each, nor the rule that leads from one to the next. The reference simulation takes them in the order MSAT names them, and goes on to the next testlet of a section once a candidate has 6 in 10 of its points so far, to the next section otherwise. |
| UKBI Adaptif | `/parts/0/sections/0/maximum`, `/parts/0/sections/0/scoring`, `/parts/1/sections/0/maximum`, `/parts/1/sections/0/scoring`, `/parts/2/sections/0/maximum`, `/parts/2/sections/0/scoring`, `/parts/3/sections/0/maximum`, `/parts/3/sections/0/scoring`, `/parts/4/sections/0/maximum`, `/parts/4/sections/0/scoring`, `/parts/5/sections/0/maximum`, `/parts/5/sections/0/scoring`, `/parts/6/sections/0/maximum`, `/parts/6/sections/0/scoring`, `/parts/7/sections/0/maximum`, `/parts/7/sections/0/scoring`, `/parts/8/sections/0/maximum`, `/parts/8/sections/0/scoring`, `/parts/9/sections/0/maximum`, `/parts/9/sections/0/scoring`, `/parts/10/sections/0/maximum`, `/parts/10/sections/0/scoring`, `/parts/11/sections/0/maximum`, `/parts/11/sections/0/scoring`, `/scores/0` | Badan Bahasa scores by item response theory and publishes neither the points of a question nor the parameters of its items. |
| UKBI Adaptif | `/parts/0/sections/0/questionKinds/0`, `/parts/1/sections/0/questionKinds/0`, `/parts/2/sections/0/questionKinds/0`, `/parts/3/sections/0/questionKinds/0`, `/parts/8/sections/0/questionKinds/0`, `/parts/9/sections/0/questionKinds/0`, `/parts/10/sections/0/questionKinds/0`, `/parts/11/sections/0/questionKinds/0` | Badan Bahasa states four options for Merespons Kaidah alone. |
| UKBI Adaptif | `/parts/0/sections/0/questions`, `/parts/1/sections/0/questions`, `/parts/2/sections/0/questions`, `/parts/3/sections/0/questions` | Badan Bahasa gives Mendengarkan 40 questions at the most and no number to a testlet; the reference simulation divides them among the four. |
| UKBI Adaptif | `/parts/0/timeLimit`, `/parts/1/timeLimit`, `/parts/2/timeLimit`, `/parts/3/timeLimit` | Badan Bahasa gives Mendengarkan 30 minutes and no time to a testlet; the reference simulation gives each a quarter of them. |
| UKBI Adaptif | `/parts/4/sections/0/questions`, `/parts/5/sections/0/questions`, `/parts/6/sections/0/questions`, `/parts/7/sections/0/questions` | Badan Bahasa gives Merespons Kaidah 25 questions at the most and no number to a testlet; the reference simulation divides them among the four. |
| UKBI Adaptif | `/parts/4/timeLimit`, `/parts/5/timeLimit`, `/parts/6/timeLimit`, `/parts/7/timeLimit` | Badan Bahasa gives Merespons Kaidah 20 minutes and no time to a testlet; the reference simulation gives each a quarter of them. |
| UKBI Adaptif | `/parts/8/sections/0/questions`, `/parts/9/sections/0/questions`, `/parts/10/sections/0/questions`, `/parts/11/sections/0/questions` | Badan Bahasa gives Membaca 40 questions at the most and no number to a testlet; the reference simulation divides them among the four. |
| UKBI Adaptif | `/parts/8/timeLimit`, `/parts/9/timeLimit`, `/parts/10/timeLimit`, `/parts/11/timeLimit` | Badan Bahasa gives Membaca 45 minutes and no time to a testlet; the reference simulation gives each a quarter of them. |
| UKBI Adaptif | `/parts/12/sections/0/scoring`, `/parts/12/sections/1/scoring`, `/parts/13/sections/0/scoring`, `/parts/13/sections/1/scoring`, `/scores/1`, `/scores/2` | Badan Bahasa publishes no scale on which writing and speaking are rated. |
| UKBI Adaptif | `/scores/0/conversion` | Badan Bahasa publishes the scale of 251 to 800 and its seven predikat, and no table from points to it. |
| UTBK SNBT | `/cohortScore/method` | Panitia SNPMB does not state how a subtest's score is formed; the reference simulation standardises the subtest's points over the examination's candidates to the scale's mean and standard deviation. |
| UTBK SNBT | `/parts/0/sections/0/questions` | WP26 gives five minutes of practice before the test, and no document says what the practice holds; the reference simulation asks one question of each kind. |
| UTBK SNBT | `/parts/1/sections/0/scoring`, `/parts/1/sections/1/scoring`, `/parts/1/sections/2/scoring`, `/parts/2/sections/0/scoring`, `/parts/3/sections/0/scoring`, `/parts/4/sections/0/scoring`, `/parts/5/sections/0/scoring`, `/parts/6/sections/0/scoring`, `/parts/7/sections/0/scoring` | Panitia SNPMB does not publish how a response is scored; the reference simulation gives a right answer 1 point and any other answer 0. |
| UTBK SNBT | `/parts/2/sections/0/maximum`, `/parts/3/sections/0/maximum`, `/parts/4/sections/0/maximum`, `/parts/6/sections/0/maximum`, `/parts/7/sections/0/maximum` | The sum of the subtest's 20 questions at the placeholder scoring. |
| UTBK SNBT | `/parts/3/sections/0/sharing/0`, `/parts/5/sections/0/sharing/0`, `/parts/6/sections/0/sharing/0` | The framework bases the subtest on reading and states neither the number of questions of a text nor its length; the reference simulation gives each text five. |
| UTBK SNBT | `/parts/5/sections/0/maximum` | The sum of the subtest's 30 questions at the placeholder scoring. |
| UTBK SNBT | `/total` | Panitia SNPMB reports a score for each subtest and none for the whole test; the reference simulation sums the subtests' points into SCORE, which staff read. |
