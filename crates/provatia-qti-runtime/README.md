# provatia-qti-runtime

Execution of QTI 3.0.1 item and test sessions as a pure state machine. The kernel runs every attempt through it, and the conformance suite runs its runtime fixtures against it through `tools/provatia-runtime-adapter`.

## Use

```rust
use std::collections::BTreeMap;

use provatia_qti::{Identifier, Single, VariableValue};
use provatia_qti_runtime::{ItemSession, Timestamp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let content = include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/red_planet.rs"));
    let mut session = ItemSession::new(&content, 1);
    session.begin(&content, Timestamp::from_unix_milliseconds(0))?;
    let mars = VariableValue::Single(Single::Identifier(Identifier::from_static("B")));
    let responses = BTreeMap::from([(Identifier::from_static("RESPONSE"), mars)]);
    session.respond(&content, responses)?;
    session.submit(&content, Timestamp::from_unix_milliseconds(8_000))?;
    let score = session.variable(&Identifier::from_static("SCORE"));
    assert_eq!(score, Some(VariableValue::Single(Single::Float(1.0))));
    Ok(())
}
```

A test session runs its items as the candidate moves through them, saves to a form a caller may store between inputs, and ends with the test's outcomes. The test of `doc/scored-planets-test.xml` refers to the item twice, as `I1` and `I2`, and sums their scores:

```rust
use std::collections::BTreeMap;

use provatia_qti::{AssessmentItem, AssessmentTest, Identifier, Single, VariableValue};
use provatia_qti_runtime::{
    ItemKey, Move, Restored, TestContent, TestSession, TestState, Timestamp,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let item = AssessmentItem::read(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/doc/red-planet-item.xml"
    )))?;
    let test = AssessmentTest::read(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/doc/scored-planets-test.xml"
    )))?;
    let [i1, i2] = ["I1", "I2"].map(|key| ItemKey::from(Identifier::from_static(key)));
    let items = [&i1, &i2].map(|key| (key.reference.clone(), item.clone()));
    let content = TestContent::new(test, &BTreeMap::new(), BTreeMap::from(items))?;
    let at = |seconds: i64| Timestamp::from_unix_milliseconds(seconds * 1_000);
    let mars = || {
        let choice = VariableValue::Single(Single::Identifier(Identifier::from_static("B")));
        BTreeMap::from([(Identifier::from_static("RESPONSE"), choice)])
    };

    let mut session = TestSession::new(&content, at(0), 7);
    session.begin(&content, at(1))?;
    session.respond(&content, at(10), &i1, mars())?;
    session.submit(&content, at(12), &i1)?;
    session.navigate(&content, at(13), Move::To(i2.clone()))?;

    // The caller stores the saved form and restores the session for the
    // next input, as after a restart.
    let saved = session.save();
    let mut session = TestSession::restore(&content, &saved, Restored::All)?;
    session.begin(&content, at(14))?;
    session.respond(&content, at(20), &i2, mars())?;
    session.end_test(&content, at(25))?;

    assert_eq!(session.state(), TestState::Closed);
    let score = session.outcome(&Identifier::from_static("SCORE"));
    assert_eq!(score, Some(&VariableValue::Single(Single::Float(2.0))));
    Ok(())
}
```

## Exports

Every item is documented where it is defined; `cargo doc --package provatia-qti-runtime --open` shows it.

| To | Export |
|---|---|
| Build what a session runs, once for each test or item version | `ItemContent`, `TestContent`, `image_files` with `ImageFile` and `ItemImages` |
| Run a session | `ItemSession` with `ItemSetup`; `TestSession` with `TestSetup` and `PartWindow`; `Context`, `Timestamp` |
| Show a session | `Position`, `Moves`, `TimedUnit`, `Feedback`, `ItemControl` |
| Store a session, and restore it with only the items an input needs | `SavedTestSession`, `Restored`, `ItemsNeeded`, `WholePlan`, `HeldKeys` |
| Run an adaptive section | `StageRequest` |
| Learn why something was rejected | An error for each subject, such as `TestInputError`, an enumeration of its causes |

## How it works

An input is applied to a session, or rejected and leaves it as it was. The runtime reads no clock and holds no global state: the same inputs, times, and seed give the same session.

```mermaid
stateDiagram-v2
  [*] --> initial: new, with a seed
  [*] --> closed: new, with no item left to present
  [*] --> awaitingOpening: new, before its first test part opens
  initial --> interacting: first input accepted
  initial --> suspended: suspend
  initial --> closed: end_test, or terminate
  initial --> awaitingStage: enter an adaptive section
  interacting --> awaitingStage: last item of a stage left
  awaitingStage --> interacting: stage, or no_stage
  interacting --> suspended: suspend
  awaitingStage --> suspended: suspend
  suspended --> interacting: resume, where an input was accepted
  suspended --> initial: resume, where none was
  suspended --> awaitingStage: resume
  interacting --> awaitingOpening: a part ended before the next opens
  awaitingOpening --> initial: the first part opens
  awaitingOpening --> interacting: a later part opens
  awaitingOpening --> suspended: suspend
  suspended --> awaitingOpening: resume, before the part opens
  awaitingOpening --> closed: terminate
  interacting --> closed: last part ended, end_test, a branch rule, terminate, or the maximum time
  closed --> closed: external score or re-evaluation, then outcome processing
```

An input meets the time limits before its own checks:

```mermaid
flowchart LR
  input["An input at a time"] --> ended["End each timed unit whose<br/>maximum has elapsed, in order"]
  ended --> counted["Count the time of the test,<br/>the part, and the sections"]
  counted --> checks{"Does every check pass?"}
  checks -- no --> back["Take the counted time back;<br/>the units stay ended"]
  checks -- yes --> change["Change the item session,<br/>then process responses and outcomes"]
```

Where QTI leaves a choice open, the [interpretation record](../../conformance/interpretations.md) says what the runtime does and why. The other choices:

| Subject | Behaviour | Reason |
|---|---|---|
| Content | Built only when the runtime runs everything it uses | A session never meets a construct it cannot run |
| A rule that fails | An expression that cannot be computed is NULL, and processing goes on | So the QTI information model defines its operators |
| Adaptive items | The clock runs between two attempts | The session stays interacting until response processing completes the item |
| Items left | The item is suspended. Another window may still answer it, in a candidate session of no duration | Its duration counts the time spent on it alone |
| Re-evaluation | The new version's template processing runs from the session's seed, and again with the values the session drew where the version draws others. A version that would still have shown the candidate something else is rejected | An answer is scored by the values the candidate saw |
| Test feedback | That of an ended part stays visible until the test ends, and after | A client that asks after its next input still finds it |
| Stages of an adaptive section | The items presented are a part of the session's plan | The CAT engine decides them as the session runs |

### Restoring some of the items

The cost of an input does not grow with the length of the test: a caller stores the parts of a session apart, and restores those an input needs.

```mermaid
flowchart TD
  kind{"Which input?"}
  kind -- "to one item: respond, play, comment" --> held["restore_items, with that item<br/>and the current one"]
  kind -- "a move, a submission, resume" --> needed["restore with the plan, and the items<br/>that items_needed names"]
  kind -- "any other, or a maximum time has elapsed" --> all["restore with every item"]
```

Outcome processing reads every item. A submission runs it at once, unless `TestContent::outcomes_wait` says that nothing reads the outcomes before the test part ends; then it runs at that end.

### Limits

| Of | Limit | At the limit |
|---|---|---|
| A run of template, response, or outcome processing | 5,000,000 units of work (INT-054) | It stops and sets nothing, which `ItemSession::stopped_processing` and `TestSession::outcome_processing_stopped` say |
| `qti-repeat` | 65,536 rounds or values | NULL |
| A template constraint that does not hold | 100 runs of template processing | Processing goes on after the constraint, the variables at their defaults |
| A pattern | 1,024 characters, 1,000 positions, an automaton of 1 MiB; 4 MiB for an item, of which each pattern takes the bytes of its automaton, or 40 for each of its characters if that is more, and a template variable that holds a pattern 1 MiB | The content is not built |
| A pattern match | 2,000,000 positions times bytes, and 10,000,000 for a pattern mask (INT-053) | The run stops as at the limit above, and a pattern mask is not met |
| The variables one presentation prints | 1 MiB | A variable that would pass it prints nothing |

## Tests

| What | Where |
|---|---|
| The behaviour of QTI, as another implementation would be judged | The [runtime fixtures](../../conformance/README.md#runtime-fixtures), run by the [runtime adapter](../../tools/provatia-runtime-adapter/README.md) |
| Why an input is rejected, presentation, time, saving, and adaptive sections | `tests/qti_runtime/` |
| The same inputs, times, and seed give the same session, also when it is saved and restored between them | `tests/qti_runtime/determinism.rs` and `replay.rs` |
| Later builds restore what earlier ones saved | `tests/qti_runtime/corpus/version_1/`: sessions that together hold every field of the saved form, but for those that no fixture leaves in a session, which `saved.rs` holds. A change that adds a field or a kind of value adds one with `PROVATIA_WRITE_CORPUS=<fixture> cargo test --package provatia-qti-runtime corpus`. From the first release a file is never changed; before it, a change of the form writes every file again ([Compatibility](../../docs/releasing.md#compatibility)) |
