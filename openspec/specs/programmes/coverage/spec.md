# programmes/coverage Specification

## Purpose

States which testing programmes Provatia can simulate, as sheets drawn from what each owner publishes, reference simulations run against Provatia, a verdict for each demand, and what of a simulation staff can write themselves.

## Requirements

### Requirement: Format sheet cites its owner
A format sheet SHALL state the edition of its testing programme, the hosts on which its owner publishes, and each of its parts with its number of questions, its time limit, and how it is scored. Each value SHALL cite a document the owner publishes, at an address on one of those hosts, by its title, its address, and the day it was read. A value the owner does not publish SHALL be left out, unless it is a placeholder ("Placeholder values").

#### Scenario: Value without a citation
- **WHEN** the format sheet of TOEFL ITP states 35 minutes for Listening Comprehension and cites no document for it
- **THEN** the check fails, naming the sheet and the value

#### Scenario: Citation of another publisher
- **WHEN** the format sheet of SKD CPNS names `bkn.go.id` and `menpan.go.id` as its owner's hosts, and cites for a value only an article at `news.example`
- **THEN** the check fails, naming the sheet and the value

### Requirement: Edition a simulation follows
Above the first questions a candidate meets, a reference simulation SHALL say, in Indonesian and in English, which edition of its testing programme it follows, and the coverage matrix SHALL name it. Where a testing programme has several levels or forms and the simulation is of one, its title SHALL name that one. A test template SHALL name no edition.

#### Scenario: Edition before a later regulation
- **WHEN** the format sheet of PPPK states the selection of 2024, and a candidate opens the first question of its reference simulation
- **THEN** they read above it "This simulation follows the PPPK selection of the budget year 2024", with the decree, and the matrix names the same beside PPPK

#### Scenario: One level of several
- **WHEN** the reference simulation of JLPT is imported, whose format sheet states N5 alone
- **THEN** its test is titled "JLPT N5"

### Requirement: Values a candidate is told
Each time, each least number of words, each end of a scale, each least score of a pass, and each number and name of a table that gives levels or other scores, SHALL stand in what is quoted of the document it cites, or in the note that says how it follows: a time with its unit, in seconds, minutes, or hours, and a number of words with "words" or "kata". 0 needs neither. The check SHALL fail where one stands in none of them, naming it.

#### Scenario: Time copied wrongly
- **WHEN** the format sheet of JLPT states 2500 seconds for a part, and quotes its owner's "40 min"
- **THEN** the check fails, naming the part and the 2500 seconds

#### Scenario: Level copied wrongly
- **WHEN** the format sheet of TOEIC gives the level "C2" from 180 points of Speaking, and quotes its owner's table, which ends with C1
- **THEN** the check fails, naming the table and "C2"

### Requirement: Format sheet states the tasks
Where the owner shows the tasks of its testing programme, the format sheet SHALL state them: the kind of each question, the number of its options or gaps, what a candidate is given to answer it, and which questions share a passage, a recording, or a schedule. A sheet that lacks the number of options, the most words, or the seconds of an answer, or the length of a passage, SHALL be refused. The numbers of questions of a section's kinds, and those of its groups, SHALL each add up to the section's.

#### Scenario: Task without its number
- **WHEN** the format sheet of TKA states a question of several answers, and not the number of its options
- **THEN** the reference simulation is not written, and the check fails, naming the question

#### Scenario: Groups that leave a question out
- **WHEN** a format sheet states 50 questions for a section and groups of 10, 11, 11, 10, and 7 that each share a passage
- **THEN** the reference simulation is not written, and the check fails, naming the section

### Requirement: Maxima follow from the questions
The maximum that a format sheet states of a section SHALL be the most its questions can give, that of a score the most it can give a candidate who chose all its parts, and that of a total the most its rule can give in each form of the test. A total of every section SHALL have none where candidates choose among them. The check SHALL fail where a maximum is another, naming both numbers.

#### Scenario: Number of questions copied wrongly
- **WHEN** the format sheet of SKD CPNS states 34 questions of TIU, 5 points for a right answer, and a maximum of 175
- **THEN** the check fails, naming the maximum of TIU and the 170 that its questions give

#### Scenario: Total that its sections do not reach
- **WHEN** the format sheet of SKD CPNS states maxima of 150, 175, and 225 for its three sections, and one of 560 for their total
- **THEN** the check fails, naming the maximum of the total and the 550 that the sections give

#### Scenario: Score of a test that routes its candidates
- **WHEN** the format sheet of TOEFL iBT states 20 points for the first module of Reading, 15 for each of the two that follow it, and a maximum of 50 for Reading
- **THEN** the check fails, naming the maximum of Reading and the 35 that the first module and the upper second module give

#### Scenario: Total of chosen subjects
- **WHEN** the format sheet of TKA states a maximum of 145 for the total of the subjects that a candidate takes
- **THEN** the check fails, since each choice of subjects has a maximum of its own

### Requirement: Least values within reach
The least score of a pass or a level SHALL be no greater than the score can be, that of a route no greater than the points a candidate can have by then, and a least time no longer than the limit beside it. The check SHALL fail where one is, naming it with both numbers.

#### Scenario: Pass mark that nobody reaches
- **WHEN** the format sheet of SKD CPNS states a pass mark of 151 for TWK, whose greatest score is 150
- **THEN** the check fails, naming TWK, the 151, and the 150

### Requirement: Final score across stages
Where a final score combines scores of the test with those of other stages, which staff enter, the percents by which each counts SHALL add up to 100, or the check fails. Where candidates choose parts, the format sheet MAY state the percents of each choice. The reference simulation SHALL give a candidate the final score of their choice, and only while the score of each stage it counts is from 0 to the greatest that the stage gives.

#### Scenario: Stage score mistyped
- **WHEN** staff enter 4400 as the SKD score of a candidate of SKB CPNS, of which 550 is the greatest, and then 440
- **THEN** the candidate has no final score after the first, and has one after the second

#### Scenario: Final score with an added test
- **WHEN** two candidates of SKB CPNS have 440 points of SKD and 100 of the test of the field, and one of them also takes the psychological test, with 62 of 100, and is given 80 of 100 for the interview
- **THEN** their final score is 57.68, of 40, 30, 24, and 6 percent, and that of the other 44, of 40 and 60 percent

### Requirement: Scale of an ability
Where a format sheet states the least and the greatest score of the scale that an ability is placed on, a candidate of the reference simulation SHALL read the ability with the greatest. The check SHALL fail where a candidate with every answer right, or with none, would get a score outside that scale, naming the score and the scale, since the assessment platform writes the end of the scale in its place, and the reference simulation would show what no answers give.

#### Scenario: Placement that leaves its scale
- **WHEN** the format sheet of TKA states a scale of 200 to 800 and 30 questions of Bahasa Indonesia, and places an ability at a mean of 500 and a standard deviation of 110, which gives 821.99 to 30 right answers
- **THEN** the check fails, naming the score of Bahasa Indonesia and its scale

#### Scenario: Ability read on its scale
- **WHEN** a candidate of TKA, whose scale ends at 800, reads the ability 235.55 of Bahasa Indonesia
- **THEN** it stands as 235.55 of 800

### Requirement: Recordings as long as the owner's
A recording of a reference simulation SHALL last as long as the format sheet says that those of the owner's samples last, and 10 seconds where it says nothing. The check SHALL fail where the recordings and the spoken answers of a question, a section, or a test part take longer than its time limit, naming it with both times.

#### Scenario: Recording as long as the owner's samples
- **WHEN** a format sheet states that a question is read for 7 seconds before its recording, and that those of its owner's samples last 25 seconds
- **THEN** the recording that the reference simulation plays in it sounds for 25 seconds, after 7 of silence

#### Scenario: Recordings longer than their part
- **WHEN** a format sheet states a recording of 32 minutes for a Listening that it gives 30
- **THEN** the check fails, naming the part, the 1920 seconds, and the 1800

### Requirement: Questions held to their end
Where the owner lets nobody leave a question before its recording has played, or before the time of their spoken answer is over, the reference simulation SHALL hold them at it until then, by the lengths that its format sheet states.

#### Scenario: Question held to its end
- **WHEN** a candidate of TOEIC has 45 seconds to prepare the first text of Speaking and 45 to read it aloud, and moves on after 89 seconds
- **THEN** they stay at it, and come to the second text once 90 have passed

### Requirement: Placeholder values
A value that a reference simulation needs and that the owner keeps to itself, such as a table of scaled scores or a routing cut, SHALL be a placeholder of its format sheet, with the reason, the owner's documents looked through for it, and no citation, and the coverage matrix SHALL list it with its testing programme. A fact found only outside those documents SHALL make no demand, and be no value but a placeholder whose reason begins with `Unconfirmed: ` and names where it was found.

#### Scenario: Placeholder of a scaled score table
- **WHEN** the format sheet of TOEFL ITP marks its table of scaled scores as a placeholder, with the reason that ETS does not publish it and the handbook and the research report that were looked through for it, and cites nothing for it
- **THEN** the check passes for it, and the matrix lists the conversion of points into a score as a placeholder of TOEFL ITP

#### Scenario: Placeholder without a reason
- **WHEN** a format sheet marks a value as a placeholder and gives no reason
- **THEN** the check fails, naming the sheet and the value

#### Scenario: Placeholder that was looked for nowhere
- **WHEN** a format sheet marks a value as a placeholder, gives the reason, and names no document that was looked through for it
- **THEN** the check fails, naming the sheet and the value

### Requirement: Shared values stand once
A value that a sheet has in several places, or that the owner says several testing programmes share, SHALL stand in one place, to which the others refer. The check SHALL fail where a sheet gives the reason of a placeholder in two places.

#### Scenario: Reason that holds for two values
- **WHEN** a format sheet writes the reason of its time limit's placeholder again at the number of its questions
- **THEN** the check fails, naming both places

### Requirement: Placeholder for a table of scaled scores
A placeholder for a table of scaled scores of which the owner says nothing further SHALL be the straight line over the scale, in the steps the owner reports, and SHALL go through the scores the owner publishes for some numbers of points. It SHALL go from the minimum of the scale, at 0 points, to the maximum, at the most, never down, in steps that divide the scale, or the check fails. Points that the owner rounds before its table SHALL be rounded first, the half up.

#### Scenario: Neighbouring numbers of right answers
- **WHEN** an owner reports 100 questions on a scale of 5 to 495 in steps of 5, and publishes the score of no number of right answers, and one candidate has nine right and another ten
- **THEN** the reference simulation gives the first 50 and the second 55, each the step nearest to the share of the scale that its right answers are of the 100

#### Scenario: Scores published for some numbers of points
- **WHEN** ETS publishes for two practice forms of TOEFL ITP that up to 8 right answers in Listening are 31, 9 to 11 are 32 to 33, and 12 to 14 are 36 to 39, and candidates have 8, 10, and 13 right
- **THEN** the reference simulation gives them 31, 33, and 38

#### Scenario: Points rounded before the table
- **WHEN** ETS rounds the marks of TOEIC Speaking to a whole number before its table, by which 14 give 110 and 15 give 120, and one candidate has 14.4 and another 14.5
- **THEN** the reference simulation gives the first 110 and the second 120

#### Scenario: Steps that miss the top of the scale
- **WHEN** the format sheet of TOEIC states a scale of 5 to 495 for its 100 points, and steps of 20
- **THEN** the check fails, naming the score, its scale, its points, and the steps

### Requirement: Scores estimated from placeholders
A score a candidate reads that is computed from a placeholder SHALL be labelled as the simulation's estimate, in Indonesian and in English, whatever the format sheet calls it.

#### Scenario: Score read from a placeholder
- **WHEN** the format sheet of TOEIC labels a score "Listening", which a table converts that is a placeholder
- **THEN** a candidate reads it as "Listening, perkiraan simulasi (simulation estimate)", and as "Listening" were the table cited

### Requirement: Estimates told to a candidate
Above the questions of each section, a candidate SHALL read, in Indonesian and in English, which values they meet there are placeholders: the number, form, order, and points of the questions, what these share, the times, whether one can go back, and which part follows. Beneath SHALL stand what the format sheet, citing the owner, tells them of a rule that the simulation cannot hold or only a score shows. A test template SHALL hold the first for what its author does not set, and not the second.

#### Scenario: Time that is an estimate
- **WHEN** the format sheet of SKB CPNS marks the number of questions and the time of an agency's psychological test as placeholders
- **THEN** a candidate reads above each question of that test "Penyelenggara tes aslinya tidak mengumumkan dengan pasti jumlah soal dan waktu bagian ini. Di sini dipakai perkiraan.", and "The owner of the real test does not state precisely the number of questions and the time of this part. This test uses estimates."

#### Scenario: Estimate in a template
- **WHEN** a format sheet marks the number of questions, their points, and the time of a part as placeholders, and an author makes a test from its template with questions of their own
- **THEN** a candidate of that test reads of the time that the owner does not state it, and of nothing else

#### Scenario: Rule of the real test that the simulation cannot hold
- **WHEN** the format sheet of PTE Academic tells a candidate that the real test ends a recording after three seconds of silence, and cites Pearson for it
- **THEN** they read it above each question answered by speaking, the template of PTE Academic does not hold it, and the matrix says so, with the reason

#### Scenario: Points taken back within a question
- **WHEN** the format sheet of PTE Academic tells a candidate that a wrong option takes a point back from its question, which never gives less than 0, and cites Pearson for it
- **THEN** they read so above each question of several right options, and above each text whose wrong words they mark

### Requirement: Page of instructions
A page of instructions between two parts SHALL say, in Indonesian and in English, what the next part is: its title, its number of questions, its time, what an answer gives, and whether one can go back in it, each placeholder marked as an estimate, and that its time runs only once the candidate goes on. In a test template it SHALL leave out the questions and their points, which its author sets.

#### Scenario: Page before the next part
- **WHEN** a candidate of TBS LPDP ends Penalaran Verbal
- **THEN** they read "Next: Penalaran Kuantitatif, 25 questions, 40 minutes.", what an answer gives as an estimate, and that they can go back to an earlier question

### Requirement: Test without an answer in one part
Where the owner gives no scores to a candidate who answers nothing in some part of the test, the reference simulation SHALL leave each score that a candidate reads without a value for one who does so, and SHALL tell them of it above the questions. Where the owner has a score of its own for a part left without an answer, the reference simulation SHALL give it. An answer to a question that does not count SHALL be an answer; a recording that only played SHALL be none.

#### Scenario: Listening heard and not answered
- **WHEN** a candidate of TOEFL iBT has right answers in Reading, Writing, and Speaking, and in Listening hears a recording and answers nothing
- **THEN** none of the scores they read has a value, once a marker has scored what they wrote and said too

#### Scenario: Answer to a question that does not count
- **WHEN** another answers one question in each of the four, that of Listening one that does not count
- **THEN** each score has a value, and Listening the least band

#### Scenario: Band of a part left without an answer
- **WHEN** a candidate of IELTS Academic answers one question of Listening, wrongly, and none of Reading
- **THEN** Listening has band 1, and Reading band 0

### Requirement: Scores the owner reports
A format sheet SHALL state, in the order a candidate reads them, the scores its owner reports to candidates, each read as outcomes of the test or left out with the reason, and SHALL name with a reason each other outcome of the test that no candidate reads. The points of a score that is read on its scale need none. The check SHALL fail for an outcome the sheet does not account for, and the coverage matrix SHALL list each score left out with its reason.

#### Scenario: Score computed and shown to nobody
- **WHEN** the test of TOEFL iBT computes a band of Writing, and its format sheet neither has a candidate read it nor says why
- **THEN** the check fails, naming the outcome

#### Scenario: Skills profile left out
- **WHEN** the format sheet of PTE Academic leaves out the skills profile, since Pearson publishes neither how it is computed nor its scale
- **THEN** the check passes for it, and the matrix lists it under PTE Academic with that reason

### Requirement: Values that need a pass
Where the owner gives a level or another score only to a candidate who passes, the reference simulation SHALL leave it without a value for whoever fails, whatever their total.

#### Scenario: Percentile rank after a failed section
- **WHEN** a candidate of JLPT N5 has 99 points in all, above the pass mark of 80, and 18 in Listening, below its pass mark of 19
- **THEN** they read that they did not pass, and no percentile rank

### Requirement: Journey sheet cites its owner
A journey sheet SHALL state, in the order a candidate meets them, the screens of its testing programme and what the candidate can do on each: how an answer is given, where the candidate may move, what the time does, and which tools there are. Each statement SHALL cite the practice material, tutorial, or handbook of the owner that shows it, as "Format sheet cites its owner" states.

#### Scenario: Behaviour without a citation
- **WHEN** a journey sheet states that a recording starts by itself and cites nothing for it
- **THEN** the check fails, naming the sheet and the statement

### Requirement: Questions on the day of the test
A journey sheet SHALL answer until when a candidate is let in, how they show who they are, whether they may use a calculator, write on paper, make notes in the test, and mark its text, how the devices are checked before the start, when there is a break, and whether they may leave the room. Each answer SHALL be a statement that cites the owner, or name the documents that were looked through and do not say it. The check SHALL fail where one is missing.

#### Scenario: Calculator of which the owner says nothing
- **WHEN** the journey sheet of TOEFL ITP names the handbook as what was looked through for whether a candidate may use a calculator
- **THEN** the check passes for it

#### Scenario: Question on the day left open
- **WHEN** a journey sheet has no answer on whether a candidate may use a calculator
- **THEN** the check fails, naming the sheet and the question

### Requirement: Demands are stated once
The list of demands SHALL state each demand once, with an identifier, one sentence that a run can show to hold or not, and its source: the testing programmes whose sheets name it, or `practice` for a demand of practice tests that no owner publishes. Every value of a format sheet and every statement of a journey sheet SHALL name the demands it makes, or none. No sheet SHALL name a demand whose source is `practice`.

#### Scenario: Sheet names an unknown demand
- **WHEN** a format sheet names the demand `time-limit-of-a-part` and the list of demands holds no such identifier
- **THEN** the check fails, naming the sheet and the identifier

#### Scenario: Demand no sheet names
- **WHEN** the list of demands holds a demand whose source is not `practice` and that no sheet names
- **THEN** the check fails, naming the demand

#### Scenario: Practice demand
- **WHEN** the list of demands holds `start-without-invigilator` with the source `practice`, and no sheet names it
- **THEN** the check passes for it, and the matrix shows it in the column of practice demands

### Requirement: Demands met with an exception
A demand that Provatia meets only in part, by a decision of `design.md`, SHALL be recorded in the list of demands with its `exception` and the reason, and the matrix SHALL show the exception in each cell of the demand, beside its verdict.

#### Scenario: Board without the values of attempts in progress
- **WHEN** the list of demands records `live-score-board` with the exception that the board shows no value of an attempt in progress, and the reason that a candidate could learn from it whether an answer is right
- **THEN** the check passes for it, and the cell of SKD CPNS shows `met` with the exception

#### Scenario: Exception without a reason
- **WHEN** a demand is recorded with an exception and no reason
- **THEN** the check fails, naming the demand

### Requirement: Demands left outside
A demand that Provatia leaves out by a decision of `design.md`, whether a simulation or the delivery of a real examination makes it, SHALL be recorded in the list of demands as `outside`, naming the decision that says why. It SHALL need no run and no verdict, the matrix SHALL show it apart, and it SHALL not keep a testing programme from being named as one Provatia can simulate.

#### Scenario: Delivery without a server
- **WHEN** the format sheet of TKA names `offline-delivery`, which the list of demands records as `outside` because time and scoring on a device without a server sit where the candidate can change them
- **THEN** the check passes without a run for it, and the matrix lists it under TKA apart from the verdicts

#### Scenario: Outside without a reason
- **WHEN** a demand is recorded as `outside` with no reason
- **THEN** the check fails, naming the demand

### Requirement: Reference simulation follows its format sheet
A command SHALL write each reference simulation from its format sheet: a QTI 3.0.1 content package whose test has the sheet's parts, each with its number of questions, an item that holds several counting for each of them, and its time limit. The check SHALL fail where a sheet asks for what the command cannot write. A part that a candidate did not choose is not presented, and SHALL give no score: each score of its sections alone SHALL be NULL, and so SHALL whether they pass where it rests on one.

#### Scenario: Items of several questions
- **WHEN** a format sheet states 50 questions for a section of paragraphs with ten gaps each
- **THEN** the test presents five such paragraphs in it, each as ten questions

#### Scenario: Part not chosen
- **WHEN** a candidate of TOEIC chose Listening and Reading, and not Speaking and Writing
- **THEN** the scores of Speaking and Writing are NULL, those of Listening and Reading and their total are set

#### Scenario: Threshold of a part not chosen
- **WHEN** a candidate of SKB CPNS did not choose the psychological test, the one score with a threshold
- **THEN** the test says neither that they pass nor that they fail

### Requirement: Simulations in one item bank
Each item and stimulus of a reference simulation SHALL have a QTI identifier that none of another has, so that one item bank holds the questions of every simulation side by side.

#### Scenario: Simulations of two programmes
- **WHEN** the simulations of two testing programmes are written whose sections have the same identifiers
- **THEN** no item and no stimulus of one has the QTI identifier of one of the other

### Requirement: Total of the form a candidate chose
A total that names scores of parts a candidate chooses SHALL be given only to one who chose all of these parts. Where a candidate takes one of several forms of the test, the format sheet SHALL name the scores of each, and the total SHALL be that of the form whose parts they chose, or, for whoever chose nothing, of one without such parts. It SHALL be NULL for a candidate who chose no form whole, or a part of another besides.

#### Scenario: One form chosen
- **WHEN** a candidate of IELTS for UKVI took the Reading and Writing papers of General Training
- **THEN** their overall band is the mean of the bands of Listening and of these two papers

#### Scenario: Form without a chosen part
- **WHEN** one candidate of UKBI Adaptif takes Paket 1, which has no part to choose, and another Paket 3, which adds Menulis and Berbicara
- **THEN** the score of the first is the mean of their three sections, and that of the other the mean of all five

#### Scenario: No form chosen whole
- **WHEN** no paper of Reading and Writing was entered for a candidate of IELTS for UKVI, or the name of one of the two is misspelt
- **THEN** each paper they took has its band, and there is no overall band

#### Scenario: Both forms chosen
- **WHEN** the papers of both forms were entered for a candidate of IELTS for UKVI
- **THEN** each paper has its band, and there is no overall band

### Requirement: Items that the owner does not count as questions
What the owner of a testing programme counts among no questions, a page of instructions or an introduction of oneself, SHALL stand for none in the reference simulation (`specs/kernel/candidate-session` "Items that stand for no question"), so that the numbers of a test count its questions alone.

#### Scenario: Introduction before the questions
- **WHEN** a candidate of PTE Academic records the introduction that comes before Part 1 and goes on
- **THEN** the introduction has a title and no number, and the first text to read aloud is question 1 of the 35 of Part 1

### Requirement: One number for each question
A question of a reference simulation SHALL name no number of its own in what it asks and in its explanation, since the player numbers it among those its candidate is given. Blanks, rows, and questions that stand together SHALL be named by their place there.

#### Scenario: Question met by a choice of subjects
- **WHEN** a candidate of TKA meets the first question of Fisika, the 189th of the reference simulation and the 99th of theirs
- **THEN** the player numbers it 99, and the question itself names no number

### Requirement: Questions have the shape of the real tasks
Each question of a reference simulation SHALL have the shape of the task its format sheet states: its interaction, its options or gaps, what the candidate sees and hears before answering, what it shares with the questions beside it, its points, and the marks that these count for. What is right in one part of a question of several answers or of statements SHALL tell nothing of what is right in another.

#### Scenario: Words to complete
- **WHEN** a candidate of TOEFL iBT opens the first item of Reading, Complete the Words
- **THEN** they see one paragraph whose first sentence is whole, and in it ten words with their first letters before a gap that shows a dash for each missing letter, and each word completed gives one point

#### Scenario: Number typed as a word
- **WHEN** a passage of IELTS says that a library opens at eight, and one candidate fills the gap for the hour with "eight" and another with "8"
- **THEN** each has the point

#### Scenario: Length of a written answer
- **WHEN** a candidate opens the first task of IELTS Academic Writing, for which the format sheet cites that they "write at least 150 words"
- **THEN** they read that they describe what the figure shows, and in at least 150 words

#### Scenario: Questions on one passage
- **WHEN** the format sheet of TOEFL ITP states five passages of 10, 11, 11, 10, and 8 questions, and a candidate goes from question 1 to question 10 of Reading Comprehension
- **THEN** the same passage stays beside each of them, and question 11 shows the next

#### Scenario: Questions of several right answers
- **WHEN** a candidate of TKA is sure of one of the two right options of five, or of one of the three statements of a table
- **THEN** any of the other four options may be the second, and each other statement may be right or wrong, as the questions of the simulation have all ten pairs and all eight ways to answer a table

#### Scenario: Answer that counts for more than its rating
- **WHEN** ETS rates the last answer of TOEIC Speaking from 0 to 5 and gives it 15 of the 24 marks, and a rater gives a candidate's 4
- **THEN** it adds 12 to the marks of Speaking

### Requirement: Reference simulation holds nothing of the owner
A reference simulation SHALL hold no question, passage, recording, image, or mark of the owner of its testing programme. Whatever takes one SHALL have the command write it first: the repository SHALL hold its format sheet alone.

#### Scenario: Written over an earlier one
- **WHEN** the command writes a reference simulation to a directory that holds an earlier one, with a recording that its format sheet no longer asks for
- **THEN** the directory holds the files that the format sheet asks for, and no other

### Requirement: Verdicts are measured
Each demand a sheet names SHALL have, for the reference simulation of that sheet, the verdict `met` or `unmet`, and a run that shows it; each practice demand SHALL have one verdict and run, on the reference simulation of SKD CPNS. A run is a script of a candidate's inputs with their times and the state expected after each, or a candidate's actions in the player. The check SHALL fail when a run disagrees with its verdict, either way.

#### Scenario: Demand recorded met that the run does not show
- **WHEN** the demand that a part ends at its time limit is recorded `met` for a reference simulation, and its script finds the part open 1 second after the limit
- **THEN** the check fails, naming the reference simulation, the demand, and the step

#### Scenario: Demand recorded unmet that the run now shows
- **WHEN** a demand is recorded `unmet` and its run passes
- **THEN** the check fails, naming the demand as met

#### Scenario: Demand without a run
- **WHEN** a sheet names a demand on which its reference simulation has no verdict, and so no run
- **THEN** the check fails, naming the reference simulation and the demand

### Requirement: Admission is run once
A demand on who is admitted, by whom, and with which code asks the same of every testing programme, so one run on the reference simulation of SKD CPNS SHALL show it for all of them. The verdict of another testing programme on it SHALL name that run as one of SKD CPNS, and hold as the run says. The check SHALL fail when such a verdict names a run of its own, and when a verdict on any other demand names one of another testing programme.

#### Scenario: Run of SKD CPNS on admission
- **WHEN** the verdict `met` of EPS-TOPIK on the demand that a candidate refused at the check cannot start names the run of SKD CPNS that shows it, and that run fails
- **THEN** the check fails, naming EPS-TOPIK, the demand, and the run

#### Scenario: Run of SKD CPNS on another demand
- **WHEN** the verdict of TOEFL ITP on the demand that a part ends at its time limit names a run of SKD CPNS
- **THEN** the check fails, naming TOEFL ITP, the demand, and the run

### Requirement: Scores are shown above their least
Each score that the test of a reference simulation sets itself SHALL be expected above its least by a script of that reference simulation. The least is the normal minimum the test declares, or 0 where it declares none.

#### Scenario: Score that is 0 in every script
- **WHEN** the scripts of a reference simulation expect 0 of one section's score, or never state it
- **THEN** the check fails, naming the reference simulation and the score

### Requirement: Time limits are read by a script
What is left of the time of each test part with a time limit SHALL be expected at a step of a script of its reference simulation. Where an owner's sentence gives the times of several parts, the check of what is quoted takes any of them for each, and the script tells them apart.

#### Scenario: Time limit that no script reads
- **WHEN** no script of TKA expects what is left of the time of Kimia
- **THEN** the check fails, naming TKA's scripts and the part

### Requirement: Unmet demands say what was seen
A verdict `unmet` SHALL state what the run observed in place of what the demand asks.

#### Scenario: Unmet without an observation
- **WHEN** a demand is recorded `unmet` with no observation
- **THEN** the check fails, naming the reference simulation and the demand

### Requirement: Coverage matrix
The repository SHALL hold a coverage matrix, generated from the sheets and the verdicts, with a row for each demand, a column for each testing programme and one for practice demands, and in each cell the verdict or nothing where the programme does not make the demand. It SHALL name a testing programme as one Provatia can simulate only when every demand of it is `met`, and state whether every practice demand is. The check SHALL fail when the committed matrix differs from the one generated.

#### Scenario: Programme with one unmet demand
- **WHEN** 11 of the 12 demands of a testing programme are `met` and one is `unmet`
- **THEN** the matrix does not name the programme as one Provatia can simulate, and lists the unmet demand under it

#### Scenario: Matrix not generated again
- **WHEN** a verdict changes from `unmet` to `met` and the committed matrix still shows `unmet`
- **THEN** the check fails, naming the matrix

### Requirement: Ranks in the owner's order
Where an owner ranks candidates, the format sheet SHALL state the scores by which it does, each breaking the ties of those before, and the coverage matrix SHALL name them in that order for the staff who set up an examination. A run SHALL show candidates with equal scores in the order that the owner's rule gives them, which the run states itself.

#### Scenario: Three equal totals
- **WHEN** three candidates of SKD CPNS have 5 points each, one for an answer of TWK, one for one of TIU, and one for one of TKP
- **THEN** the one with the answer of TKP ranks first, that of TIU second, and that of TWK third

#### Scenario: Scores that break a tie
- **WHEN** the format sheet of SKB CPNS ranks by the final score and then by that of SKD
- **THEN** the matrix names the two in that order beside SKB CPNS

### Requirement: What differs from the real test
A format sheet SHALL say, in words for whoever chooses a testing programme, what a candidate still meets in its reference simulation otherwise than in the real test. Beside each programme the coverage matrix SHALL give this and the exception of each demand that the programme makes, and once what holds for every simulation. The check SHALL fail for a sheet that does not say it.

#### Scenario: Real test on paper
- **WHEN** the format sheet of JLPT says that the real test is on paper
- **THEN** the coverage matrix says it in the row of JLPT

#### Scenario: Nothing said of what differs
- **WHEN** the format sheet of JLPT does not say what differs from the real test
- **THEN** the check fails, naming the sheet

### Requirement: Written or imported
The coverage matrix SHALL state, for the questions of each reference simulation, each kind of them, and what they share, whether staff write them themselves (`written`) or only an `import` brings them, as the assessment platform shows by reading a question and writing it again. The matrix SHALL name what stands in the way of each question that the editor does not write.

#### Scenario: Questions written in the editor
- **WHEN** each of the 100 questions of a reference simulation is a choice of one right answer
- **THEN** the matrix shows its questions as `written`, and 100 of the kind `one_answer`

#### Scenario: Question the editor does not write
- **WHEN** one of 100 questions of a reference simulation asks a candidate to put paragraphs in order
- **THEN** the matrix shows `99 of 100` questions, and names what stands in the way of one

### Requirement: Templates of the programmes
Each testing programme SHALL have one or more templates, which the repository holds as a command writes them from its format sheet, or `programmes/templates.json` SHALL say which templates serve it or why none does. A template SHALL be whole for a candidate, so that a programme whose candidates choose parts has one for each choice, and SHALL hold no question of the reference simulation. What it leaves out of its programme SHALL stand in the matrix with the reason, or the check SHALL fail.

#### Scenario: Programme without a template
- **WHEN** a testing programme has no template and `programmes/templates.json` names neither one that serves it nor a reason
- **THEN** the check fails, naming the programme

#### Scenario: Chosen parts
- **WHEN** the format sheet of a testing programme lets a candidate choose Listening and Reading or Speaking and Writing
- **THEN** the command writes two templates, neither of which asks a candidate to choose

#### Scenario: Total of the parts kept
- **WHEN** a format sheet lets a candidate choose Reading besides Listening, and makes the total the points of Listening, or for one who takes both those of the two
- **THEN** the template without Reading gives as its total the points of Listening, and the other those of the two

#### Scenario: Part that a template leaves out
- **WHEN** a reference simulation has a survey without right answers, which its template leaves out
- **THEN** the matrix names the sections that count for nothing among what the templates leave out, with the reason

#### Scenario: Times that a recording sets
- **WHEN** a reference simulation closes each question of Listening 22 seconds after the end of its recording
- **THEN** its template gives the questions no time and keeps that of the test part, and the matrix says so, with the reason

#### Scenario: Time of questions that do not count
- **WHEN** a module of a reference simulation gives 21 minutes to 35 questions, of which 15 do not count
- **THEN** its template gives the 20 questions that it keeps 12 minutes

#### Scenario: Something left out without a reason
- **WHEN** the questions of a section come in another order for each candidate, its template keeps them in theirs, and the matrix does not say so
- **THEN** the check fails, naming the format sheet and the element of the test that the template lacks

#### Scenario: Template that differs from its sheet
- **WHEN** a template gives a part 35 minutes and the format sheet 40
- **THEN** the check fails, naming the template

### Requirement: Templates score as their programme
A test made from a template with the questions of the reference simulation SHALL give, for each script of the programme, the scores the script states, those apart that the template leaves out or computes over the cohort in place of an ability. A response that the reference simulation scores by traits SHALL have one score in the template, of the points that its traits give together.

#### Scenario: Script run on a filled template
- **WHEN** each template is filled with the questions its sections have in the reference simulation, and every script that concerns it is run
- **THEN** each score the script states is given, or stands in the matrix as left out with its reason

### Requirement: Programme taken from its writing on
The end-to-end tests SHALL take one testing programme through the screens alone: its questions written in the editor, put into its template, published, answered, and its results released. The candidate SHALL read the scores that the imported package gives for the same answers.

#### Scenario: Same answers as the imported package
- **WHEN** staff write the questions of UTBK SNBT that a script of its package answers, fill its template with them, and a candidate gives the answers of the script
- **THEN** staff read, for each subtest and in all, the points the script states, and the candidate the score of each subtest that the examination computes of these points over its candidates
