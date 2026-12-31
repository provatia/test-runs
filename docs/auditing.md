# Auditing

How the whole of Provatia is audited. An audit holds every tracked file and the work of every role against [Contributing](../CONTRIBUTING.md), the specs, and what the outside world does, and leaves the repository better and smaller.

## Steps

Finding, mending, and refuting are the work of different readers, since whoever made a thing sees few of its holes.

| Step | Who | Does |
|---|---|---|
| 1. Machines | The lead | Runs every check and suite, and tools beyond them for dead code, doubles, and breaks that no test notices. What a machine finds is no reader's work |
| 2. Reading | One for each row of [Finding your way](../AGENTS.md#finding-your-way), one for what no row holds, and one for each craft, with its official guide open: product, assessment, Rust, TypeScript, CSS and HTML, SQL, interfaces, security and privacy, performance, tests, operation, writing | Reads whole files and uses the product, changes nothing, and writes down each finding |
| 3. Mending | One owner for each file | Groups the findings by cause and mends each where it is born, harms first |
| 4. Reading again | Somebody who built nothing of the branch | Reads it whole before it joins, and has seen its checks pass on that state |
| 5. Refuting | Somebody who did none of it | Uses the product as whoever would gain or lose most by a fault, takes statements called true and changed lines by chance, and tries to break each |

An audit that mended a harmful finding is followed by another, of what it changed and what depends on that. The last is the one that finds none, with every file read and every check passing.

## What to ask

| Ask of every part | Proof of a finding |
|---|---|
| What does a role still lack to finish its work, from the first day of an organisation to its last? | The step at which the work stops |
| Does each feature, setting, and decision still serve a demand of a testing programme, a standard, or the task of a role, and could the content, a default, or an existing feature serve it instead? | The trace that is missing, or the removal with every demand still met |
| Does each statement of a spec, a guide, and a comment hold, and each value of a testing programme in its owner's document as it stands today? | The statement beside the code or the source |
| What happens at the smallest, the largest, and the oddest value; twice, at once, taken back, half-way, and in each state of what it acts on? What is accepted, and cannot be finished later? | A failing test |
| Is a released score computed again, from what is stored, to the same number, and can it be explained to whoever contests it? | An answer whose score comes out otherwise |
| What was computed, shown, copied, signed, or sent from a fact that then changed, and who still believes the old one? | The place or the person that keeps it |
| What is called final, saved, right, or unknown, and what can still make that untrue? | The step after which it is |
| Which rule harms somebody when it is kept? What does an act on everyone do to who is away, late, or done? | The day of that person, step by step |
| Which states and kinds are nearly the same, such as a pause and a break, and does each rule hold in all of them? | The one that the rule leaves out |
| What can somebody say of a change a year later: what stood there before, who changed it, when, and why? | The change beside what its records say of it |
| What does it drop, or take another way, of what a person typed, pasted, or gave in a file, as their keyboard and programs make it, and where does it say so? | What was given beside what is held |
| Who can reach, read, or change it that should not? What does a log, an address, or a message tell of a person? | A request that shows it, or the line that was written |
| What goes wrong without each clause of a statement, each index, and each entry of a list, and with the bound of each range moved by one? | The wrong result, or the removal with every check passing |
| What does a person read when it loads late, fails, or a service is gone, with a keyboard, a screen reader, and a small screen, in either language? | The steps that show it |
| When a part fails, do the health, the log, the metrics, and the guide say what is wrong and what to do? Does a backup bring everything back? | The fault, brought about, with what each of them said |
| What grows, and with what? What does each action cost that it need not? | A count at two sizes |
| What can be deleted, merged, or left to the language, the database, or a dependency? Would you build it so today? | The removal, with every check passing |
| Is it where a reader would look first, does its name say what it is, and is what recurs done in one way? | Where you looked before you opened it |
| Which break does no test notice, and what does CI run for nothing? | The break that passed |
| How long does the smallest change take a newcomer, from a clean clone to seeing it work and to a green CI? | The steps with their times |

## What reading alone does not find

| Do | It shows |
|---|---|
| The work of a role to its end, with the amounts of a large customer: menus of one, 40, and 400 entries, the 200th essay, a class that is missing on the day | What a screen hides that is looked at by itself |
| The same with the real thing: a phone, Word and Excel, Safe Exam Browser, a screen reader that is heard, a learning platform, an institution's own certificate, a machine installed today | What a stand-in cannot, since whoever wrote the code wrote it |
| Everything a person hears and reads, and everything the page does by itself, on one line of time | Two things that are each right and come at the same moment |
| Random orders of what several people do, with faults of the network and of each service between them, and at the end a comparison of every place that shows the fact | What two changes do to one another |
| Each score computed again by a second program, from what is stored | A wrong score that looks right |
| Each service, its database, and its disk stopped, frozen, and cut at each step | What was called saved and is not |
| What a guide says, word by word, on a machine that has nothing | The sentence that is false |
| The comments by themselves, each statement beside the line that does it | The step that is gone, which whoever reads the code takes for one never meant |
| Code broken by machine, and defects planted in a state kept apart, whose readers are told of neither | The question that is missing above |

## Findings

- A finding names the file and line, the rule it breaks or what it costs a user or a reader, and the mend. Without either it is a preference, and is left out. It is known by its title, since numbers move.
- It is harmful when it gives a wrong result, leaks, loses work, keeps a person from finishing, or states what a reader would act on and is false.
- A part is clean when its reader names what they tried against it, and the line of it that answers each. That they saw nothing is no answer, and neither is a case without its line, which is often one that was only thought of.
- A cause is mended everywhere it occurs, in one commit, with the check that would have caught it when one is cheap. Then every place is listed that states or reads what the mend changed: mends make new harms.
- A module is written again when that leaves less to read than mending it. Its specs and their tests pass before and after, unchanged. What scores, times, or admits is compared with the old code over random input before that goes.
- A ledger stands outside the repository: the files read and by whom, what was tried, each finding with its commit or the reason why it does not hold, and what was not covered.
