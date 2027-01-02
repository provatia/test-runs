# kernel/review Specification

## Purpose

Defines what a candidate may see of a completed attempt: the delivery's review policy, bounded by the test's item session control.

## Requirements

### Requirement: Review policy
A delivery SHALL carry a review policy, `none` (the default), `responses`, or `responses_and_solutions`, that bounds what a candidate may see of a completed attempt. A change of policy SHALL apply, from the moment it is made, to every completed attempt without a policy of its own.

#### Scenario: Default policy
- **WHEN** a client creates a delivery without stating a review policy
- **THEN** the delivery has the review policy `none`

#### Scenario: Solutions released after the examination
- **WHEN** the review policy is changed from `none` to `responses_and_solutions`
- **THEN** candidates of attempts completed earlier can review them with solutions, for the items whose `show-solution` permits it

### Requirement: Review after completion
For a completed attempt, the kernel SHALL return to the candidate the visible test feedback with access `atEnd` and what the delivery's review policy allows, within "Review bounded by the test":

| Review policy | Returned besides the test feedback |
|---|---|
| `none` | Nothing |
| `responses` | The items and the candidate's responses |
| `responses_and_solutions` | The items, the candidate's responses, correct responses, outcomes, and item feedback |

#### Scenario: Review policy none
- **WHEN** a candidate requests a review of a completed attempt in a delivery whose review policy is `none`
- **THEN** the kernel returns the end-of-test feedback and no items

#### Scenario: Review with solutions
- **WHEN** a candidate requests a review in a delivery whose review policy is `responses_and_solutions`
- **THEN** for each item whose effective `show-solution` is true, the kernel returns the candidate's response, the correct response, and the item score

#### Scenario: Review of responses only
- **WHEN** a candidate requests a review in a delivery whose review policy is `responses`
- **THEN** the kernel returns each item with the candidate's response and no correct response or score

### Requirement: Review while a score is awaited
Whatever the review policy, a review SHALL state the status of the attempt's result (`specs/kernel/results` "Result status"). It SHALL leave out an item's outcome that rests on a score still awaited from outside the kernel (`specs/qti/item-processing` "Outcomes of an item that rest on an awaited score"), whose value until then is no score, and SHALL name it, so that it is told from an outcome that the item does not declare.

#### Scenario: Review before an essay is scored
- **WHEN** a candidate ends an attempt at an essay that a person scores, in a delivery whose review policy is `responses_and_solutions` and whose test declares `show-solution="true"`, and reviews it before and after the essay is given 4 points
- **THEN** the first review says that the result awaits a score, gives the essay none, and names its `SCORE` as awaited, and the second says that the result is final and gives the essay 4 points

#### Scenario: Review before marks are added to a score
- **WHEN** in that delivery the rules of an item set its `SCORE` to 1 point and the `MARKS` a person gives, and the candidate reviews it before and after 1 mark is given
- **THEN** the first review gives neither `MARKS` nor `SCORE` and names both as awaited, and the second gives 1 and 2

### Requirement: Right answer in review
Where a review gives the correct response of an item, the kernel SHALL say whether the answer is right, as the result's answers do (`specs/kernel/results` "Right answers").

#### Scenario: Pair made from its other end
- **WHEN** the correct pair of an associate item is Antonio and Prospero, and a candidate chooses Prospero first, completes the attempt, and reviews it with its solutions
- **THEN** the review says that the answer is right

### Requirement: Greatest score in review
Where a review gives the outcomes of an item, the kernel SHALL give beside them the greatest `SCORE` that the item declares, where it declares one, and of an annulled item the points that everyone has, so that a candidate learns what their points are out of.

#### Scenario: Wrong answer beside its greatest score
- **WHEN** a candidate answers a question worth 1 point wrong and reviews the attempt with its solutions, before and after the question is annulled
- **THEN** both reviews give 1 as the greatest score, the first with 0 points and the second with 1

### Requirement: Annulled item in review
Where a review gives the outcomes of an item, the kernel SHALL say whether the item is annulled (`specs/kernel/results` "Annulling an item"). Of an annulled one it SHALL give no correct response, and only the feedback that the item shows before any answer: what it was annulled for may be the answer that the rest names.

#### Scenario: Annulled question
- **WHEN** a candidate answers a question worth 1 point wrong, the question is annulled, and the candidate reviews the attempt with its solutions
- **THEN** the review says that the question is annulled, and gives the answer and 1 point, and neither a correct response, nor the feedback for a wrong answer, nor the modal feedback that only a right answer hides

### Requirement: Items left out of a review
In a review the kernel SHALL give each item its number, and that of its last question where it stands for several (`specs/kernel/candidate-session` "Number of a question"), and SHALL name by their numbers the questions of each item it leaves out: those whose session control does not allow their review, and of the others those the candidate could have opened and did not. It SHALL say nothing of an item that a pre-condition or a branch rule passed over, nor of one that stands for no question.

#### Scenario: Item passed over
- **WHEN** a candidate answers the first of four questions, opens the fourth, and ends the attempt, whose third question does not allow review
- **THEN** the review holds the items 1 and 4, and says that the item 2 was not presented, and that the item 3 may not be reviewed

#### Scenario: Item of several questions
- **WHEN** a candidate reviews an attempt whose second item states 10 questions, and whose third, of one question, was not presented
- **THEN** the review gives the second item the numbers 2 to 11, and says that the question 12 was not presented

#### Scenario: Page that asks nothing left out
- **WHEN** a candidate reviews an attempt whose first item states 0 questions, and whose second states no number
- **THEN** the review holds the second item alone, with the number 1

#### Scenario: Test part passed over
- **WHEN** a candidate reviews an attempt whose test passed over its second part, of two questions, by a pre-condition, and who opened the first of the two questions of its third part and the only one of its first
- **THEN** the review holds the items 1 and 2, says that the question 3 was not presented, and names no other

#### Scenario: Linear part left early
- **WHEN** a candidate ends an attempt at the first of the four items of a linear test part, whose third has a pre-condition that is false
- **THEN** the review holds the item 1, and says that the questions 2 and 3 were not presented

### Requirement: Portable custom interactions in review
Each item a review returns SHALL carry, for each portable custom interaction it holds, what "Portable custom interactions" in `specs/kernel/candidate-session` has the item view carry.

#### Scenario: Item with a portable custom interaction reviewed
- **WHEN** a candidate requests a review in a delivery whose review policy is `responses`, of an attempt whose item holds a portable custom interaction that reported state
- **THEN** the review of the item carries the interaction's properties, the asset URLs of its modules, and the state it last reported

### Requirement: Review bounded by the test
A review SHALL show, for each item, no more than its effective item session control permits, with QTI's defaults where nothing is declared:

| Shown | Only when | Default |
|---|---|---|
| The item and the candidate's responses | `allow-review` is true | true |
| Correct responses and outcomes | `show-solution` is true | false |
| Item feedback, except that of an adaptive item ("Feedback of adaptive items in review") | `show-feedback` is true | false |

#### Scenario: Solutions not declared
- **WHEN** the review policy is `responses_and_solutions` and the test declares no `show-solution`
- **THEN** the review of each item contains the candidate's response and no correct response

#### Scenario: Solutions declared
- **WHEN** the review policy is `responses_and_solutions` and a test part declares `show-solution="true"`
- **THEN** the review of each item in that part contains its correct response

#### Scenario: Review not allowed for an item
- **WHEN** an item's effective `allow-review` is false
- **THEN** the review omits that item

#### Scenario: Feedback in review
- **WHEN** the review policy is `responses_and_solutions` and an item's effective `show-feedback` is false
- **THEN** the review of that item contains no item feedback

#### Scenario: Feedback permitted in review
- **WHEN** the review policy is `responses_and_solutions` and an item's effective `show-feedback` is true
- **THEN** the review of that item contains the feedback its final outcomes make visible

### Requirement: Feedback of adaptive items in review
Wherever the review policy returns item feedback, the review of an adaptive item whose `allow-review` is true SHALL show the modal and the integrated feedback its final outcome values make visible, whatever its `show-feedback`, which governs both, and no feedback of its earlier attempts at the item, as QTI 3.0.1 information model section 7.19.3 states for adaptive items whose `allow-review` is true.

#### Scenario: Adaptive item without show-feedback
- **WHEN** the review policy is `responses_and_solutions`, an adaptive item has `allow-review` true and no `show-feedback` declared, and the candidate's second attempt at the item ended it with `completionStatus` `completed`
- **THEN** the review of that item contains the integrated feedback the outcomes of the second attempt at the item make visible, and none shown after the first

#### Scenario: Adaptive item with show-feedback
- **WHEN** the review policy is `responses_and_solutions`, an adaptive item has `allow-review` and `show-feedback` true, and the candidate's second attempt at the item ended it with `completionStatus` `completed`
- **THEN** the review of that item contains the integrated feedback the outcomes of the second attempt at the item make visible, and none shown after the first

### Requirement: Explanation of each question
The explanation of a question SHALL be its item feedback, which the kernel shows as QTI 3.0.1 states: after the end of the item's last attempt only where its effective `show-feedback` is true, in the review as well ("Review bounded by the test"). A review under `responses_and_solutions` SHALL give it for each item the attempt presented, answered or not. That of a rescored item is the one of the version that scored it (`specs/kernel/results` "Explanations of a rescored item").

#### Scenario: Explanation after the test
- **WHEN** a test part with simultaneous submission and `show-feedback="true"` holds two items whose response processing sets `FEEDBACK` to `EXPLANATION`, which shows the feedback block "Mars has two moons", and a candidate answers the first, opens the second, and ends the attempt, in a delivery whose review policy is `responses_and_solutions`
- **THEN** the review of both items carries the feedback block, and no response to the candidate during the attempt carried it

#### Scenario: Explanation of an item submitted on its own
- **WHEN** a test part with individual submission, `max-attempts="1"`, and `show-feedback="true"` holds an item whose response processing sets `FEEDBACK` to `EXPLANATION`, and a candidate submits it
- **THEN** the response to the submission carries the feedback block, as QTI allows, which is why a test that keeps its explanations for the review submits simultaneously

#### Scenario: Explanation withheld by the review policy
- **WHEN** the attempt of the first scenario is reviewed in a delivery whose review policy is `responses`
- **THEN** the review of each item carries no feedback block

#### Scenario: Explanation withheld by the test
- **WHEN** the same attempt, its test part declaring `show-feedback="false"`, is reviewed in a delivery whose review policy is `responses_and_solutions`
- **THEN** the review of each item carries no feedback block

### Requirement: No feedback of a part that submits simultaneously
In a test part with simultaneous submission, whose responses are processed only when the part ends, the kernel SHALL give no item feedback during the attempt, and no item of the part once it has ended, until the attempt is completed, as QTI 3.0.1 states of that mode: "feedback cannot be seen during the test" (information model, section 2.8.2, "Navigation and Submission").

#### Scenario: Part ended before another
- **WHEN** a candidate ends the first of two test parts with simultaneous submission and `show-feedback="true"`, and works in the second
- **THEN** no response during the second part carries feedback of the first, and the kernel refuses a move to an item of the first

### Requirement: Review policy of an attempt
A client SHALL be able to give one completed attempt a review policy of its own, which then holds for that attempt in place of its delivery's.

#### Scenario: Solutions for one attempt
- **WHEN** a delivery's review policy is `responses`, and a client gives one of its completed attempts the policy `responses_and_solutions`
- **THEN** that attempt's candidate reads the solutions in their review, and a candidate of another completed attempt reads only their responses

#### Scenario: Attempt in progress
- **WHEN** a client gives an attempt in progress a review policy
- **THEN** the kernel refuses it with 409 and the code `attempt_not_completed`
