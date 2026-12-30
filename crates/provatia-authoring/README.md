# provatia-authoring

Turns what an author states into QTI 3 documents: a question or a passage in texts and answers, without the words of QTI, and a test from a template and the questions put in it. A document is read back as what an author would state, so that an item written elsewhere is changed as one of their own. The assessment platform keeps the documents in the kernel, and `provatia-programmes` writes the templates and holds the testing programmes' questions against what an author can state.

## Use

```rust
use provatia_authoring::questions::look::Look;
use provatia_authoring::questions::points::Points;
use provatia_authoring::questions::typed::{Accepted, Typed};
use provatia_authoring::questions::{Answers, Asked, Common, Question};
use provatia_qti::Identifier;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let question = Question {
        common: Common {
            title: "The red planet".to_owned(),
            language: Some("en".parse()?),
            passage: None,
            sounds: Vec::new(),
            videos: Vec::new(),
            help: Vec::new(),
            instructions: None,
            explanation: None,
            questions: None,
        },
        asked: Asked {
            text: "<p>Which planet is red?</p>".parse()?,
            points: Some(Points::ONE),
            look: Look::default(),
        },
        answers: Answers::Typed(Typed {
            accepted: Accepted::Text(vec!["Mars".to_owned()]),
            wrong_costs: Points::ZERO,
        }),
    };

    let document = question.document(&Identifier::from_static("red-planet"));

    assert!(document.contains("<qti-text-entry-interaction"));
    assert_eq!(Question::read(&document), Ok(question));
    Ok(())
}
```

## Exports

| Export | Holds |
|---|---|
| `questions` | A question of each kind and a passage, written as QTI documents and read back from them, with each `Obstacle` where a document says what no author can state |
| `members` | The members of a JSON object that state a question or a passage, each fault recorded at the member that holds it |
| `templates` | The test templates of the release, and `fill`, which puts an author's questions in one |
| `references` | The references of a test or a section to what it presents, and identifiers that nothing else there has |
| `QuestionKind`, `Interactions` | The kinds by which questions are found, each of some kinds of QTI interaction |
| `CohortScore`, `Method` | The cohort scores that an examination states, and a template for the examinations of its test |

## How it works

```mermaid
flowchart LR
  members["Members of a JSON object"] -- "members" --> question["Question or passage"]
  question -- "document" --> item["QTI document of an item<br/>or a stimulus"]
  item -- "read" --> question
  item -- "read" --> obstacles["Obstacles"]
  sheets["Format sheets of programmes/"] -- "provatia-programmes write" --> template["Test template"]
  template -- "fill, with references<br/>to an author's questions" --> test["QTI document of a test"]
```

A kind of question stands in five places: `AnswerKind` and `Answers` of `questions`, a file of `questions/` with what its answers state and how a document says it, the interaction by which `questions/reading.rs` knows it, the most that `questions/limits.rs` lets it list, and its reader in `members/`.

`src/templates/written/` is written by `provatia-programmes` ([Test templates](../../programmes/README.md#test-templates)).

## Tests

`cargo test --package provatia-authoring` runs the unit tests, the example above, and `tests/authoring/`:

| Module | Checks |
|---|---|
| `documents` | Questions and passages of every kind, drawn at random by `any`: each read from its document as it was written, and the document valid against the XSD, with `xmllint` and the schemas that `conformance/fetch-sources.sh` fetches |
| `stated`, `bounds`, `refused`, `refused_answers` | Each read from the JSON that states it as it was, and what no author may state refused at its member |
| `scoring`, `points_shown` | The answers to each given the points it states, by the library `provatia-qti-runtime` |
| `imported` | Items written elsewhere, the reference simulations of `programmes/` among them, read as questions, or named what a question would lose |
