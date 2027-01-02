# qti/content-inspection Specification

## Purpose

Derives from a QTI document, without executing it, how an item appears in each QTI view, which catalog cards a PNP document selects, and what it declares.

## Requirements

### Requirement: Views by role
The library SHALL produce an item as it is to be seen in a given QTI view (`author`, `candidate`, `proctor`, `scorer`, `testConstructor`, `tutor`). Rubric blocks SHALL be limited to those whose `view` includes the requested view.

#### Scenario: Scorer view
- **WHEN** the `scorer` view of an extended text item is produced
- **THEN** it contains the rubric block declared for scorers and not the one declared for candidates

### Requirement: Rubric blocks at an item reference
The library SHALL give the rubric blocks that apply at an item reference of a test: those of the test, of its test part, and of the sections that hold the reference, the outermost first, those of section documents included. Each SHALL come with the views it declares, so that a caller shows those of one view alone.

#### Scenario: Candidate view
- **WHEN** the rubric blocks are asked for at an item whose section has one for `candidate` and one for `scorer`
- **THEN** both are given, each with its view

#### Scenario: Rubric blocks of the test and its test part
- **WHEN** the rubric blocks are asked for at an item whose test declares a `candidate` rubric block `r-test`, whose test part declares a `candidate` rubric block `r-part`, and whose section declares a `candidate` rubric block `r-section`
- **THEN** `r-test`, `r-part`, and `r-section` are given, in that order

### Requirement: Content the candidate view omits
The `candidate` view SHALL omit correct responses, mappings, response processing, template processing, any rule of these that stands alone, outcome declarations, template and context declarations, whose values can be a correct response, and feedback content, wherever the item holds them: as all that an interaction holds, and in an element of a vendor kept as written, whose catalogs it omits as well, since nothing says for which candidates their cards are.

#### Scenario: Candidate view of a choice item
- **WHEN** the `candidate` view of a choice item is produced
- **THEN** it contains the prompt and choices and no correct response, mapping, processing rule, or feedback

#### Scenario: Withheld content in every place of every interaction
- **WHEN** the `candidate` view is produced of an item with any interaction, in which feedback, a rubric block of scorers, or a correct response stands in any place that its declaration admits
- **THEN** it holds nothing of it

#### Scenario: Template default that makes the correct response
- **WHEN** the `candidate` view is produced of an item whose template processing sets the correct response from a template variable it leaves at its default value
- **THEN** it holds neither that variable's declaration nor any context declaration

#### Scenario: Correct response in a vendor's element outside the content
- **WHEN** the `candidate` view is produced of an item in which a vendor's element of the companion materials holds a correct response, a rule that sets one, a mapping, a rubric block of scorers, or a catalog
- **THEN** it holds the vendor's element without it

#### Scenario: Feedback in a catalog card
- **WHEN** the `candidate` view is produced of an item whose catalog card holds inline feedback
- **THEN** it holds the card without the feedback

### Requirement: Titles and labels the candidate view omits
The `candidate` view SHALL give the item an empty title, since the XSD requires one, and its stimulus references none: authors give titles for themselves, and one may tell the answer. Neither SHALL it hold what authoring tools write for themselves: a `tool-name`, a `tool-version`, or a `label` other than that of a `track` or of a file of the companion materials, which names these to the candidate. A stimulus SHALL be given to a candidate in the same way.

#### Scenario: Title that tells the answer
- **WHEN** the `candidate` view is produced of an item titled "Answer: Phobos" that refers to a stimulus with the title "Text on Phobos"
- **THEN** it holds neither title

#### Scenario: Label that tells the answer
- **WHEN** the `candidate` view is produced of an item one of whose choices has the label "Phobos", as have its body and the interaction, and whose video has a track with the label "English"
- **THEN** it holds the label of the track and no other

### Requirement: Catalogs of omitted content
A view SHALL hold, of an item's catalogs, wherever they stand, only those that content it holds, or a card of another catalog it holds, refers to: the cards of another would give content it omits in another form.

#### Scenario: Catalog of what a view omits
- **WHEN** the `candidate` view is produced of an item whose feedback block refers to a catalog of the item, and whose prompt refers to another
- **THEN** it holds the catalog of the prompt and not the catalog of the feedback

#### Scenario: Catalog that only omitted content leads to
- **WHEN** the `candidate` view is produced of an item whose feedback refers to a catalog whose card refers to another
- **THEN** it holds neither catalog

#### Scenario: Catalog inside content that a view holds
- **WHEN** the `candidate` view is produced of an item in which a rubric block for candidates, a template block, and a portable custom interaction each hold a catalog that they refer to and one that only a feedback block refers to
- **THEN** it holds each with the first catalog and without the second

#### Scenario: Catalog of the companion materials
- **WHEN** the `candidate` view is produced of an item in whose companion materials a vendor's element refers to one catalog of the item, and a rubric block of scorers inside it to another
- **THEN** it holds the first catalog and not the second

### Requirement: Item explained by the version that scores it
The library SHALL give an item as one version asked it, explained by the one that scores it: of this the feedback, the rubric blocks that no candidate sees, the declarations, and the processing; of the first all else; each with the files and the catalogs of its version. Feedback with an interaction that asks SHALL count as the question. Where the two ask otherwise, each block directly in the body SHALL stand after the answer that it follows there, and one elsewhere SHALL be left out.

#### Scenario: Explanation corrected
- **WHEN** two versions of an item ask the same, and the second has other inline feedback in an option, another feedback block, another modal feedback, and another rubric block for scorers
- **THEN** the item has those of the second where it has them, and none of the first

#### Scenario: Picture corrected at the same path
- **WHEN** both versions name one picture in the question and again in the explanation, and the file differs
- **THEN** the question has the picture of the first version, and the explanation that of the second

#### Scenario: Option reworded
- **WHEN** the second version rewords an option of the first of two questions of an item, and explains each in a block behind it and in inline feedback
- **THEN** the item has the options of the first version, each block of the second behind its question, and no inline feedback

#### Scenario: Catalogs of one name
- **WHEN** a picture of the question and the explanation of the second version, which asks otherwise, each refer to the catalog `spoken` of their version
- **THEN** the cards of each are those of its own version

#### Scenario: Feedback that asks
- **WHEN** a feedback block holds the interaction that the candidate answered, and the second version rewords it
- **THEN** the item has the block of the first version

#### Scenario: Explanation taken out
- **WHEN** the second version asks the same and has no explanation
- **THEN** the item has none

### Requirement: Supports of a PNP document
The library SHALL tell which supports of a PNP document, custom ones included, are active from the start, offered, and prohibited, in the order of the document. A support the `prohibit-set` names SHALL be prohibited alone. Of the others, one the `activate-as-option-set` names SHALL be offered, and one the `activate-at-initialization-set` names, or no set names, active (interpretations INT-023 and INT-025). `environment` and `hazard-avoidance`, which no set can name, SHALL be in none.

#### Scenario: Support assigned in no support set
- **WHEN** a PNP document holds `answer-masking` and no support set
- **THEN** `answer-masking` is active from the start

#### Scenario: Support assigned and offered
- **WHEN** a PNP document holds `magnification` and `sign-language`, and its `activate-as-option-set` names `sign-language`
- **THEN** `magnification` is active from the start, and `sign-language` is offered and not active

### Requirement: Interface languages of a PNP document
The library SHALL give the languages that the `language-of-interface` elements of a PNP document name, in its order, and none where its `prohibit-set` names that support.

#### Scenario: Interface language prohibited
- **WHEN** a PNP document names Javanese and then Indonesian in `language-of-interface`, and its `prohibit-set` names that support
- **THEN** the library gives no interface language, and both in that order without the set

### Requirement: Catalog cards for a PNP document
Given a PNP document, the library SHALL limit the catalog cards of a view to those whose support is active from the start or offered as an option by "Supports of a PNP document".

#### Scenario: Sign language requested
- **WHEN** a view is produced for a PNP document that activates `sign-language` and the item carries `sign-language` and `braille` cards
- **THEN** the view contains the `sign-language` card and not the `braille` card

#### Scenario: Support offered as an option
- **WHEN** a view is produced for a PNP document that offers `glossary-on-screen` as an option and the item carries `glossary-on-screen` and `keyword-translation` cards
- **THEN** the view contains the `glossary-on-screen` card and not the `keyword-translation` card

#### Scenario: Prohibited support
- **WHEN** a view is produced for a PNP document that activates `audio-description` and `sign-language` at initialisation and prohibits `audio-description`, and the item carries `audio-description` and `sign-language` cards
- **THEN** the view contains the `sign-language` card and not the `audio-description` card

### Requirement: Document description
The library SHALL describe any valid document without executing it: its kind, QTI identifier, title, outcome variables with the type, range, `mastery-value`, `external-scored`, `view`, and `interpretation` each declares, the interactions it uses, a portable custom interaction by its type, the context variables it and the items it refers to declare, with their types, and, for a test or a section document, whether it has adaptive sections and which CAT engines they reference.

#### Scenario: Test with a declared score range
- **WHEN** a test declaring a `SCORE` outcome with `base-type="float"`, `normal-maximum="40"`, and `mastery-value="24"` is described
- **THEN** the description lists `SCORE` as a float outcome with a maximum of 40, mastered from 24 on

#### Scenario: Outcome for candidates
- **WHEN** a test declaring a `TWK` outcome with `view="candidate"` and `interpretation="Tes Wawasan Kebangsaan"` is described
- **THEN** the description lists `TWK` with the view `candidate` and that interpretation

#### Scenario: Outcome scored by a person
- **WHEN** an item declaring a `SCORE` outcome with `external-scored="human"` and `normal-maximum="5"` is described
- **THEN** the description lists `SCORE` as scored externally by a person, with a maximum of 5

#### Scenario: Test with an adaptive section
- **WHEN** a test holding a section with adaptive selection whose `qti-adaptive-engine-ref` has the `href` `https://cat.example.org/engine`, and a fixed section of one item with a choice interaction and one with a text entry interaction, is described
- **THEN** the description states that the test has adaptive sections, names `https://cat.example.org/engine` as the CAT engine referenced, and lists the choice and text entry interaction types

#### Scenario: Portable custom interactions of two types
- **WHEN** an item holding two portable custom interactions of the type identifier `urn:fdc:example.org:fuel` and one of `urn:fdc:example.org:heat` is described
- **THEN** the description lists one of each type

#### Scenario: Section document and shared stimulus
- **WHEN** a section document holding a reference to an item with a choice interaction is described, and so is a shared stimulus
- **THEN** the section's description gives the kind section, its identifier and title, and the choice interaction type, and the stimulus's gives the kind stimulus, its identifier and title, and no outcome and no interaction type

#### Scenario: Context variables of a test and its items
- **WHEN** a test that declares the context variable `COHORT` as a single string, and refers to an item that declares `SUBJECTS` as multiple identifiers and to one, in a section document, that declares `COHORT` as a single integer, is described
- **THEN** the description lists `COHORT` as a single string, `SUBJECTS` as multiple identifiers, and `COHORT` as a single integer, in that order

### Requirement: Entries that no number reaches
With an outcome variable that declares a lookup table, whose first entry that matches a number gives its value, the library SHALL describe the source value of each entry that no number reaches: one of which an entry before it matches every number. It SHALL leave out an entry whose own value that one gives.

#### Scenario: Grades from the lowest bound up
- **WHEN** a test is described whose interpolation table gives `E` from 0, `C` from 50, and `A` from 80, in this order
- **THEN** the description gives 50 and 80 for its outcome, and neither where the table begins with 80 and ends with 0

#### Scenario: Two entries for one integer
- **WHEN** an item is described whose match table has two entries for 1, with different values
- **THEN** the description gives 1 for its outcome

### Requirement: Entries of a mapping that no answer reaches
With a response variable that declares a mapping, whose first entry that matches an answer gives its value, the library SHALL describe the key of each entry that no answer reaches: one of which an entry before it matches every answer. It SHALL leave out an entry whose own value that one gives.

#### Scenario: Exact spelling after any
- **WHEN** an item is described whose mapping gives 0.5 for `York` in any case, and after it 1 for `York` in its exact case
- **THEN** the library gives the second `York` for its variable, and nothing where the exact one stands first

### Requirement: Sounds of a document
The description of a document SHALL say whether its content plays a sound: an `audio`, a `video`, or an `object` whose media type is of either. That of a test or a section document SHALL count the items and section documents it refers to, and that of an item SHALL leave its shared stimuli to theirs. What a portable custom interaction plays SHALL NOT count, since its document does not say.

#### Scenario: Recording in one item of a test
- **WHEN** a test is described, one of whose two items holds an `audio`, a `video`, or an `object` of the type `audio/mpeg`
- **THEN** the descriptions of that item and of the test say that they play a sound

#### Scenario: Spoken directions of a section document
- **WHEN** a test is described whose items play none, and a section document it refers to holds an `audio` in a rubric block
- **THEN** the description of the test says that it plays a sound

#### Scenario: Pictures alone
- **WHEN** a test is described whose items hold an `img` and an `object` of the type `image/svg+xml`
- **THEN** its description says that it plays none

### Requirement: Vendor-defined extensions are identified
For any valid document, the library SHALL report, with its location, each element whose behaviour a vendor defines: each `qti-custom-interaction`, each `qti-custom-operator`, and each `qti-selection` and `qti-ordering` that carries an attribute or an element of a vendor's namespace (interpretation INT-132).

#### Scenario: Custom operator in response processing
- **WHEN** an item's response processing contains a `qti-custom-operator`
- **THEN** the library reports the operator and its location

#### Scenario: Selection by a vendor's algorithm
- **WHEN** a section of a test declares a `qti-selection` with an attribute of a vendor's namespace, and a `qti-ordering` with none
- **THEN** the library reports the selection and its location, and does not report the ordering

### Requirement: Parts a candidate chooses
The description of a test part SHALL name the context variable that chooses the part for a candidate, where the part has one pre-condition and that asks whether a variable of several identifiers, which the test declares, holds the identifier of the part, by itself or once it is not NULL. It SHALL name none for a part of any other condition.

#### Scenario: Parts a candidate chooses
- **WHEN** a test is described whose part `PSI` has the pre-condition that `CHOSEN_PARTS` is not NULL and holds `PSI`, and whose part `P1` has none
- **THEN** the description names `CHOSEN_PARTS` for `PSI`, and no variable for `P1`

### Requirement: Chosen part of an attempt without a choice
Of a test part that a context variable chooses, the description SHALL say whether an attempt that is given no value of the variable is presented it: where the variable's default holds the part's identifier, since a pre-condition that is NULL skips its part (`specs/qti/test-processing` "Pre-conditions of a test part").

#### Scenario: Part that nobody chose
- **WHEN** two parts, `PSI` and `CAT`, are described whose pre-conditions ask whether `CHOSEN_PARTS`, whose default is `PSI`, holds their identifier
- **THEN** an attempt without a value of `CHOSEN_PARTS` is presented `PSI`, and not `CAT`, and neither where the variable has no default

### Requirement: Companion materials of an item
The library SHALL list the companion materials an item declares: its calculators, rules, protractors, digital materials, and physical materials, in this order, each with what its author calls it, which is the label of a digital material, where it has one, and the description of any other.

#### Scenario: Calculator and two documents
- **WHEN** an item declares a calculator described as "A scientific calculator", and two digital materials, one with the label "A map of Mars" and one without a label
- **THEN** the library lists the calculator with its description, a digital material as "A map of Mars", and a digital material without a name

### Requirement: Keys that no candidate can give
For any valid item, the library SHALL report each response variable whose key holds a value that no candidate can give to an interaction that lists its options: one that is none of them, or a pair that the interaction lets nobody make. The key is the correct response, unless template processing sets it, and each value that the mapping maps to more than 0. It SHALL give the variable, each such value once, the options, and the location of the declaration.

#### Scenario: Correct response beside the options
- **WHEN** a choice interaction offers `A` and `B`, and the correct response of its variable is `C`
- **THEN** the library reports the variable with `C`, the options `A` and `B`, and the location of its declaration

#### Scenario: Pair with an end that is gone
- **WHEN** the correct response of a gap match interaction of the gaps `G1` and `G2` pairs the gap text `T1` with `G3`
- **THEN** the library reports `T1 G3`

#### Scenario: Pair the wrong way round
- **WHEN** the correct response of a gap match interaction of the gap text `T1` and the gap `G1` is the pair `G1 T1`
- **THEN** the library reports `G1 T1`

#### Scenario: Pair outside a match group
- **WHEN** the correct response of a match interaction pairs `A` with `X`, and the `match-group` of `A` names `Y` alone
- **THEN** the library reports `A X`

#### Scenario: Choice paired with itself
- **WHEN** the correct response of an associate interaction is the pair `A A`
- **THEN** the library reports `A A`

#### Scenario: Key that template processing sets
- **WHEN** an item's template processing sets the correct response of a variable whose declaration names `C`, which is no option
- **THEN** the library reports nothing

#### Scenario: Entry that takes points away
- **WHEN** a mapping maps the options `A` and `B` to 1 and `E`, which is no option, to −1
- **THEN** the library reports nothing

### Requirement: Options that another version of an item lacks
The library SHALL tell which options and pairs the scoring of an item names that whoever was given another version of it cannot choose: in a correct response, unless template processing sets it, and in an entry of a mapping that maps to more than 0. What the scoring of that other version names too, and what only a rule of response processing names, SHALL NOT be told.

#### Scenario: Right answer added
- **WHEN** a version adds the option `D` and names it in the correct response, or in a mapping that gives it 1
- **THEN** the library gives `D` for the version without it

#### Scenario: Entry for no option
- **WHEN** both versions map `D`, which neither offers, to 1, and the later one has another correct response
- **THEN** the library gives nothing

#### Scenario: Wrong answer added
- **WHEN** a version adds the option `D`, which only a mapping names, to −1
- **THEN** the library gives nothing

### Requirement: What a version of an item changes
For two versions of an item, the library SHALL tell which of these differ: the correct responses; all else that decides the score; what a candidate reads and chooses from; the files that this names, by what they hold; the feedback; and the rubric blocks that no candidate sees, both with their files. Feedback that asks SHALL count as the question, another template as the scoring and the text, and a card that the question does not refer to as the feedback. A title or a label SHALL count as none.

#### Scenario: One part changed
- **WHEN** a version has another correct response, mapping, option, picture in the question, feedback block, modal feedback, picture in the feedback, or rubric block for scorers, and nothing else
- **THEN** the library tells that part alone

#### Scenario: Part added or taken out
- **WHEN** one of two versions, the earlier or the later, lacks the correct response, an entry of the mapping, an outcome, the response processing, the prompt, an option, the stimulus, a picture or a sound of the question, a feedback block, the modal feedback, the rubric block for scorers, or a picture in either, and nothing else differs
- **THEN** the library tells that part alone, and of a picture or a sound of the question what a candidate reads and its file

#### Scenario: Another title
- **WHEN** a version has another title, label, and tool name, and nothing else
- **THEN** the library tells nothing

#### Scenario: Picture of another name
- **WHEN** a version names the same picture otherwise
- **THEN** the library tells nothing

#### Scenario: Feedback that asks changed
- **WHEN** a version rewords a feedback block that holds the interaction which the candidate answers
- **THEN** the library tells what a candidate reads

#### Scenario: Card of a guide
- **WHEN** a version has another catalog card, to which only a rubric block for scorers refers
- **THEN** the library tells the feedback

### Requirement: Keys of more answers than a candidate can give
Where a correct response that an item declares holds more values than an answer can, by the `max-choices` or `max-associations` of its interaction, by the `match-max` of an option or the one choice that a gap takes, or by a value that an answer holds once, the library SHALL report the response variable with how many of its values an answer holds at most, the options, and the location of the declaration.

#### Scenario: Three correct options of which two may be chosen
- **WHEN** a choice interaction with a `max-choices` of 2 offers `A`, `B`, and `C`, the correct response is all three, and `match_correct` scores the item
- **THEN** the library reports the variable with the number 2, and says that no response to the item scores

#### Scenario: Option used more often than its match-max
- **WHEN** the correct response of a gap match interaction puts the gap text `A`, whose `match-max` is 1, into the gaps `X` and `Y`, and `match_correct` scores the item
- **THEN** the library reports the variable with the number 1, and says that no response to the item scores

#### Scenario: Three correct options, each worth a point
- **WHEN** a choice interaction with a `max-choices` of 2 offers `A`, `B`, and `C`, the correct response is all three, and `map_response` scores the item, with a mapping of each option to 1
- **THEN** the library reports the variable with the number 2, and does not say that no response scores

#### Scenario: Gap match that states no maximum
- **WHEN** the correct response of a gap match interaction without a `max-associations` fills two gaps, and rules of the item score it
- **THEN** the library reports the variable with the number 1

### Requirement: Items that score nobody
Where a standard response processing template scores an item, the library SHALL say that no response to it scores if none can have more than 0: a wrong one leaves `SCORE` at no more than 0, and the right one is a correct response that the library reports, for a value or for their number, or a text that shows nothing, or is worth a `MAXSCORE` not above 0; or the mapping, within its bounds, gives no more than 0 for all that a candidate can give. Of any other item it SHALL NOT say so.

#### Scenario: Only key beside the options
- **WHEN** an item of the options `A` and `B` scores its response by `match_correct` with the correct response `C`
- **THEN** the library says that no response to it scores

#### Scenario: One entry of several beside the options
- **WHEN** an item of the options `A` and `B` scores its response by `map_response`, with a mapping of `A` to 1 and of `E`, which is no option, to 1
- **THEN** the library reports `E`, and does not say that no response scores

#### Scenario: Right answer worth nothing
- **WHEN** an item names `CC2_match_basic`, and gives its `MAXSCORE` no value
- **THEN** the library says that no response to it scores

#### Scenario: Wrong answer that keeps a point
- **WHEN** an item names `CC2_match_basic`, gives its `MAXSCORE` no value, and its `SCORE` the default value 1
- **THEN** the library does not say that no response to it scores

#### Scenario: Upper bound of 0
- **WHEN** a mapping with an upper bound of 0 gives the option `A` 1 point, and `map_response` scores an item of which several options may be chosen by it
- **THEN** the library says that no response to it scores

#### Scenario: Right answer that shows nothing
- **WHEN** the correct response of a text entry interaction, which `match_correct` scores, is a line break and a zero-width space
- **THEN** the library says that no response to the item scores

### Requirement: Scores of one answer
For any item, the library SHALL report what one answer gives its `SCORE`, such as an option chosen or a gap filled, as the range from the worst answer to the best. Where the responses of the item are scored otherwise, it SHALL report each range once, leaving out one that gives nothing. It SHALL read them of the standard templates, the mappings, the rules, and, for a score from outside, its range where that has both ends (`specs/qti/item-processing`, "Range of an externally scored outcome").

#### Scenario: Answer that a person scores
- **WHEN** a person gives `SCORE`, which declares a normal maximum of 9 and no minimum
- **THEN** the library reports the range from 0 to 9

#### Scenario: Answer that a program scores
- **WHEN** a program outside gives `SCORE`, such as an ability, which declares a normal maximum of 9 and no minimum
- **THEN** the library reports no range

#### Scenario: Right answer worth the greatest score
- **WHEN** an item names `CC2_match_basic`, and its `MAXSCORE` has the default value 5
- **THEN** the library reports the range from 0 to 5

### Requirement: Scores of an answer by a mapping
A mapping SHALL give an answer what it gives the values that a candidate can choose or enter, and its default, unless one option is chosen of those that are all mapped. Its bounds are those of what it gives a whole container, and SHALL count where a container holds one answer alone.

#### Scenario: Points of each option
- **WHEN** a mapping gives the options `A`, `B`, and `C` of a choice interaction, of which one is chosen, 1, 5, and 3 points
- **THEN** the library reports the range from 1 to 5

#### Scenario: Several options, each of them right
- **WHEN** a mapping gives each option of a choice interaction, of which any number is chosen, 1 point, and any other value -1
- **THEN** the library reports the range from -1 to 1

#### Scenario: Wrong options that cost points
- **WHEN** a mapping gives the option `B` of `A`, `B`, and `C` 4 points, and any other value -1
- **THEN** the library reports the range from -1 to 4

#### Scenario: Lower bound beside one value
- **WHEN** a mapping with a lower bound of 0 gives the options `A` and `B` 1 and -1 points, and the response variable is of single cardinality
- **THEN** the library reports the range from -1 to 1

#### Scenario: Lower bound of a container that holds one value
- **WHEN** a mapping with a lower bound of 0 gives the options `A` and `B` 1 and -1 points, and the response variable is of multiple cardinality, with one option to be chosen
- **THEN** the library reports the range from 0 to 1

### Requirement: Scores of an answer by rules
Rules show what an answer gives where each sets the score, or adds to it, a number or what a mapping gives, for responses of its own, under one test of them at most, beside a branch for a response that is NULL. For an item with any other rules that score, the library SHALL report no range, since they do not show what every answer gives.

#### Scenario: Cost that rules set
- **WHEN** the rules add 4 points for each of two responses that is right, and take 1 point away where the first is wrong
- **THEN** the library reports the ranges from -1 to 4 and from 0 to 4

#### Scenario: Rules that multiply
- **WHEN** the rules set `SCORE` to a product
- **THEN** the library reports no range

#### Scenario: Branch for each option
- **WHEN** a condition has a branch for each option of a choice, which gives it 1 or 5 points, and one for the rest, which gives 0
- **THEN** the library reports no range

#### Scenario: Branch for every answer
- **WHEN** the only branch of a condition asks whether a response is not NULL
- **THEN** the library reports no range

### Requirement: Scores in part
The library SHALL say of an item whose `SCORE` declares a normal maximum whether one answer can give it a number between 0 and that maximum: one that a standard template, a mapping, a lookup table, or a rule gives the score or adds to it, or any that a person or another machine gives. It SHALL not say so where a rule sets the score anew after another scored, since the document does not show what remains.

#### Scenario: Options worth a part of the points
- **WHEN** a mapping gives the options `A`, `B`, and `C` 2, 4, and 0 points, and `SCORE` declares the normal maximum 4
- **THEN** the library says that the item scores in part, and says so no more where `A` gives 0

#### Scenario: Right answer worth less than the greatest score
- **WHEN** an item names `match_correct`, which gives 1 point, and its `SCORE` declares the normal maximum 4
- **THEN** the library says that the item scores in part, and does not where the maximum is 1

#### Scenario: Right option beside a wrong one
- **WHEN** candidates may choose several options, a mapping gives `B` 4 points and takes 1 for `A`, and `SCORE` declares the normal maximum 4
- **THEN** the library says that the item scores in part, and does not where one option at most may be chosen, or where `A` takes 4

#### Scenario: Point outside the areas
- **WHEN** an area mapping gives a point in its one area 4 and any other 0.5, and `SCORE` declares the normal maximum 4
- **THEN** the library says that the item scores in part, and does not where any other gives 0

#### Scenario: Points for each gap
- **WHEN** rules add 1 point for each of two gaps filled right, and `SCORE` declares the normal maximum 2
- **THEN** the library says that the item scores in part

#### Scenario: Points for all or nothing
- **WHEN** a last rule sets the score of that item to 0 unless it is 2
- **THEN** the library does not say that it scores in part

#### Scenario: Points that a person gives
- **WHEN** a person gives the `SCORE` of an item, whose normal maximum is 1, and in another item an outcome `MARK`, of which a rule makes a `SCORE` of 1 from 3 points on
- **THEN** the library says of the first alone that it scores in part

### Requirement: Wrong answers that cost points
For an item whose `SCORE` response processing gives, the library SHALL report that a wrong answer takes points away where one of its ranges ("Scores of one answer") begins below 0, unless no whole response gives less than 0, and where a whole answer may give less than no answer does; and that one may, where it has no range and its rules, mappings, or outcomes hold what can leave `SCORE` below 0.

#### Scenario: Wrong answer that costs, and none that does not
- **WHEN** an item names `map_response`, and its mapping gives the right option 4 points and any other value -1
- **THEN** the library reports that a wrong answer takes points away, and none takes none

#### Scenario: Points for leaving a question open
- **WHEN** the rules of an item give the right answer 6 points, no answer 1.5, and any other 0
- **THEN** the library reports that a wrong answer takes points away, and none takes none

#### Scenario: Wrong options that take only what right ones gave
- **WHEN** several options of an item may be chosen, of which its mapping gives the right ones 1 point and any other -1, with a `lower-bound` of 0
- **THEN** the library reports nothing that a wrong answer takes away

#### Scenario: Points taken for a value that no option has
- **WHEN** a mapping gives each option that may be chosen, several at once, 0 or more points, and has a `default-value` of -1
- **THEN** the library reports nothing that a wrong answer takes away

#### Scenario: Rules that do not show what they take away
- **WHEN** the rules of an item subtract 1 from 0 for any response
- **THEN** the library reports that a wrong answer may take points away, without a range that shows it

#### Scenario: Rules that take nothing away
- **WHEN** the rules of an item give 4 points for one option, 2 for another, and 0 for the others, of which no range is reported
- **THEN** the library reports nothing that a wrong answer takes away

#### Scenario: Points that a person takes away
- **WHEN** a person gives `SCORE`, which declares a normal minimum of -2
- **THEN** the library reports nothing that a wrong answer takes away

### Requirement: Questions left unanswered that cost points
Of such an item, the library SHALL report that no answer takes points away where the `SCORE` it gives an attempt that answers nothing is below 0, also where a wrong answer takes none; and, where a wrong answer takes some, or the item holds what can leave `SCORE` below 0, that none takes none, or that the item does not show it.

#### Scenario: No answer that costs as a wrong one does
- **WHEN** the rules of an item give 4 points where the response matches the correct one, and -1 otherwise, without a branch for a response that is NULL
- **THEN** the library reports that a wrong answer takes points away, and that no answer does too

#### Scenario: No answer asked for after the right one
- **WHEN** the rules of an item give 4 points where the response matches the correct one, and else -1 where it is not NULL
- **THEN** the library reports that a wrong answer takes points away, and none takes none

#### Scenario: No answer that alone costs
- **WHEN** the rules of an item give -1 where the response is NULL, 4 where it matches the correct one, and 0 otherwise
- **THEN** the library reports that no answer takes points away, and that a wrong one takes none

#### Scenario: No answer whose number is computed
- **WHEN** the rules of an item subtract 1 from `SCORE` where the response is NULL, and give any other answer 0 or more
- **THEN** the library reports that no answer takes points away, and that a wrong one takes none

#### Scenario: No answer whose rules do not show their number
- **WHEN** the rules of an item multiply 1 by -1 where the response is NULL, and give any other answer 0 or more
- **THEN** the library reports that the item does not show what no answer takes, and that a wrong one takes none

#### Scenario: Mapping of no answer
- **WHEN** a mapping has an `upper-bound` of -1
- **THEN** the library reports that no answer takes nothing where the item names `map_response`, whose rules give 0 for it, and that it takes points where the item's own rules set `SCORE` to `qti-map-response` for any response

#### Scenario: Answer that is there from the start
- **WHEN** a wrong answer to an item takes points away, and its response has a default value, or its template processing gives the response one
- **THEN** the library reports that the item does not show what no answer takes

### Requirement: Sections in which wrong answers cost points
The description of a test SHALL say of each section that holds such an item itself, or one whose document is not given, that a wrong answer takes points away where each of these shows it, and otherwise that one may; and that no answer takes some where one shows it, and none where each shows that.

#### Scenario: Section in which a wrong answer costs points
- **WHEN** a test has a section that holds an item without such a cost, and within it a section that holds an item with one
- **THEN** its description says so of the inner section alone

#### Scenario: Section that also holds rules that do not show their cost
- **WHEN** a section holds an item that shows that a wrong answer takes points away, and one whose rules do not show whether one does
- **THEN** its description says that a wrong answer may take points away

### Requirement: Tests that take points for wrong answers themselves
Of a test whose outcome processing counts wrong answers by `qti-number-incorrect`, subtracts what the answers change, holds a number below 0, or reads by any name an outcome beside `SCORE` that an item may leave below 0, or whose item references have a weight below 0, the description SHALL say that a wrong answer may take points away.

#### Scenario: Quarter of a point for each wrong answer
- **WHEN** the outcome processing of a test gives the sum of the scores less a quarter of `qti-number-incorrect`
- **THEN** its description says that a wrong answer may take points away, and that no answer takes some

#### Scenario: Points of a test taken by its own rules
- **WHEN** outcome processing subtracts the sum of the item outcome `WRONG` from that of `SCORE`, or adds -0.25 where an item has no point
- **THEN** its description says that a wrong answer may take points away, and not what no answer takes

#### Scenario: Points taken in another outcome
- **WHEN** the rules of an item give a wrong answer 0 in `SCORE` and -1 in `PENALTY`, and outcome processing adds up both of every item
- **THEN** the description of the test says that a wrong answer may take points away

#### Scenario: Points taken in an outcome of several names
- **WHEN** variable mappings give the outcome `PENALTY` of such an item the names `COST` and `LOSS`, and outcome processing adds up `PENALTY`, `COST`, or `LOSS`
- **THEN** the description of the test says each time that a wrong answer may take points away

#### Scenario: Points taken in an outcome of another item
- **WHEN** two items declare `PENALTY`, the first alone may leave it below 0, and outcome processing adds `PENALTY` of the second to the sum of the scores
- **THEN** the description of the test says nothing of points taken by the test itself

#### Scenario: Number taken whatever the answers
- **WHEN** outcome processing gives the sum of the scores less 10
- **THEN** its description says nothing of points taken by the test itself

### Requirement: Tests that take points by a count, a table, or a mapping
The description of a test SHALL say that a wrong answer may take points away also where outcome processing divides by how many items were attempted or answered, or by an outcome set from that; looks such a number up in a table that gives less for a greater one; or maps a response of an item by a mapping that may give less than 0. Of a condition on what the answers change, of an item's outcome never below 0 that it looks up, and of any function that neither requirement names, it says nothing.

#### Scenario: Share of the questions answered
- **WHEN** outcome processing divides `qti-number-correct` by `qti-number-responded`, or by an outcome set to it or looked up from it
- **THEN** the description of the test says that a wrong answer may take points away

#### Scenario: Share of the questions attempted
- **WHEN** outcome processing divides `qti-number-correct` by `qti-number-presented`
- **THEN** the description of the test says that a wrong answer may take points away, and that no answer takes some

#### Scenario: Share of all questions
- **WHEN** outcome processing divides `qti-number-correct` by `qti-number-selected`
- **THEN** the description of the test says nothing of points taken by the test itself

#### Scenario: Table that gives less for more
- **WHEN** the lookup table of an outcome gives 1 the value 2, and 2 the value 1, and outcome processing looks `qti-number-responded` up in it
- **THEN** the description of the test says that a wrong answer may take points away

#### Scenario: Table from right answers to an ability or a grade
- **WHEN** outcome processing looks `qti-number-correct` or the sum of the scores up in the lookup table of an outcome, which gives 0, 10, and 20 the abilities -3, 0, and 3, or the grades 5, 3, and 1
- **THEN** the description of the test says nothing of points taken by the test itself

#### Scenario: Response that a test maps
- **WHEN** outcome processing adds up `qti-map-response` of two items, and the mapping of one gives a wrong option -1
- **THEN** the description of the test says that a wrong answer may take points away

### Requirement: Tests that take points for no answer themselves
An item opened and left unanswered is among the attempted and the wrong ones. Of a test that may take points away for a wrong answer, the description SHALL say that no answer takes some where a rule that takes them counts either, or stands within a condition on the wrong ones, and sets `SCORE` or an outcome read on the way to it. Of a rule that counts the answered ones too, and of one for any other outcome, such as that of a section, it SHALL say that what no answer takes is not shown.

#### Scenario: Points taken where an answer is wrong
- **WHEN** outcome processing sets the score to -1 where `qti-number-incorrect` is more than 0
- **THEN** its description says that a wrong answer may take points away, and that no answer takes some

#### Scenario: Numbers told beside the score
- **WHEN** outcome processing adds up the scores, and sets another outcome to `qti-number-presented` less `qti-number-responded`, or to `qti-number-correct` divided by `qti-number-presented`
- **THEN** its description says that a wrong answer may take points away, and not what no answer takes

#### Scenario: Omitted questions left out of the wrong ones
- **WHEN** outcome processing sets an outcome to `qti-number-incorrect` less the difference of `qti-number-presented` and `qti-number-responded`, and the score to the sum of the scores less a quarter of that outcome
- **THEN** its description says that a wrong answer may take points away, and not what no answer takes

#### Scenario: Share given once a question is attempted
- **WHEN** outcome processing divides `qti-number-correct` by `qti-number-responded` where `qti-number-presented` is more than 0
- **THEN** its description says that a wrong answer may take points away, and not what no answer takes

### Requirement: Structure of a test
The description of a test SHALL give its own time limits, and its test parts in order, each with its identifier, its title where it has one, its navigation and submission modes, and its time limits, and the sections of each part in order, nested as they are, each with its identifier, title, whether it is visible, time limits, the identifiers of the item references it holds, and the number its selection presents.

#### Scenario: One part of three sections
- **WHEN** a test of one nonlinear test part with a `max-time` of 6000 seconds, holding three sections of 30, 35, and 45 item references, is described
- **THEN** the description gives the test no time limit of its own, the part with its nonlinear navigation and its maximum of 6,000 seconds, and its three sections in order with 30, 35, and 45 item references and no time limit of their own

#### Scenario: Section that selects
- **WHEN** a section holding 40 item references selects 20 of them, with a `max-time` of 2550 seconds, is described
- **THEN** the description gives the section with 40 item references, 20 presented, and a maximum of 2,550 seconds

### Requirement: Solutions that a test shows
The description of a test SHALL say whether a review can show the solution of any of its questions: whether the item session control in force for an item reference of it, or of a section document it refers to, has both `allow-review` and `show-solution` true, as `specs/qti/test-processing` "Item session control" inherits them.

#### Scenario: Solutions of one section
- **WHEN** a test is described that declares `show-solution="true"` at one section alone, and one that declares it at its part and `show-solution="false"` at the one section of that part
- **THEN** the first shows solutions, and the second none

#### Scenario: Solutions that no review shows
- **WHEN** a test is described whose part declares `show-solution="true"` and `allow-review="false"`
- **THEN** it shows no solutions
