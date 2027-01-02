# provatia-qti

The QTI 3.0.1 document model: reading, which is validation, writing, views by role, and inspection; the same of PNP documents; and the values of variables, with their JSON binding. The kernel stores content through it, and `provatia-qti-runtime` and `provatia-qti-package` are built on it. It models every element and attribute of the XML binding, and rejects any element its schema does not admit where it is.

## Use

Reading rejects a document with each violation found, at its line and column, and writing gives a document that reads back to an equal model:

```rust
use provatia_qti::{AssessmentItem, DocumentError};

fn main() -> Result<(), DocumentError> {
    let text = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    identifier="planets" title="Planets" xml:lang="en" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE">
      <qti-simple-choice identifier="A">Mars</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
</qti-assessment-item>"#;
    let item = AssessmentItem::read(text)?;
    assert_eq!(AssessmentItem::read(&item.to_xml())?, item);

    let undeclared = text.replace(
        r#"declaration identifier="RESPONSE""#,
        r#"declaration identifier="ANSWER""#,
    );
    let error = AssessmentItem::read(&undeclared).expect_err("RESPONSE is not declared");
    assert_eq!(
        error.to_string(),
        "5:5: qti-choice-interaction is bound to RESPONSE, which no qti-response-declaration declares"
    );
    Ok(())
}
```

## Exports

| Document | Type | Read from | Beside `to_xml`, it gives |
|---|---|---|---|
| Item | `AssessmentItem` | Text, tree | `view`, `describe`, `vendor_extensions`, `answer_scores`, `penalty`, `unmatched_keys`, `options_missing_in`, `hidden_entries`, `changes_to`, `scores_nobody`, `rewrite_asset_references`, `explained_by`, `catalog_cards`, `portable_custom_interactions` |
| Shared stimulus | `AssessmentStimulus` | Text, tree | `describe`, `rewrite_asset_references`, `catalog_cards` |
| Test | `AssessmentTest` | Text; a tree with its section documents, and with the `DeclaredVariables` of its items | `describe`, `vendor_extensions`, `item_refs`, `section_refs`, `rubric_blocks_at` |
| Section document | `AssessmentSection` | Text, tree | `describe`, `vendor_extensions`, `item_refs`, `section_refs` |
| Response processing template | `ResponseProcessing` | Text, tree | `standard_template` |
| Outcome declaration | `OutcomeDeclaration` | Tree | |
| PNP document | `pnp::PnpDocument` | Text | `named_supports`, `interface_languages` |

The content of a body is in `content`, the expressions of processing in `expression`, and the XML reader and writer, which serve a document of any schema, in `xml`. The values of variables are `VariableValue`, `Single`, and `File`, which `binding` reads and writes in their JSON form of the QTI 3 Best Practices and Implementation Guide, Appendix C. The rest of the model is at the root of the crate, each type named for its element.

## How it works

```mermaid
flowchart LR
  text["XML text"] -- "xml::parse: well-formed,<br/>within the reader's limits" --> tree["Tree of elements"]
  tree -- "each element against<br/>its declaration" --> model["Model"]
  model -- "references, identifiers,<br/>Schematron assertions" --> checked["Checked model"]
  text & tree & model -- "violations" --> error["DocumentError"]
  checked -- "to_xml" --> written["XML text"]
  checked -- "view" --> view["Model for one role"]
  view -- "catalog_cards, given<br/>a PNP document" --> cards["CatalogCard"]
  checked -- "describe" --> description["Description"]
```

| Step | Checks | Stops |
|---|---|---|
| Parse | Well-formedness, and the limits of `specs/qti/content-model` "Reader limits", "Length of a name", and "Size of a document" | At the first violation |
| Read | Each element, attribute, and value against the XSD, the rules about one element alone, such as the names of extension attributes and the length of an identifier, and the number of assets the document refers to | Never: an element that cannot be read is reported, and reading goes on |
| Check | What one element cannot show: that references name what the document declares, identifiers are unique, an interaction is bound to a variable it can set, branch rules lead forward, and the Schematron assertions hold | Never, and is left out when the model could not be built |

The declaration of an element is one statement after its struct, `element!`, which says what each field holds: an attribute, a group of them, or children. Reading, writing, and the walk over content follow from it. `src/element/statement.rs` explains the statement, and its test shows one with what follows from it. A new element takes its struct, its statement, and its name in each enum of what may stand where it does. An element that no statement fits implements `ElementType` by hand.

A rejected document comes back with its first `MAX_DIAGNOSTICS_REPORTED` violations in document order, and the count of the rest. What cannot be judged because of one of them, such as a reference to an element that could not be read, is not reported with it. A value a violation quotes is cut by `excerpt` to its first `MAX_QUOTED_BYTES`, 1,024 bytes.

### What a model keeps

| Of a document | In the model |
|---|---|
| Elements, attributes, values, and text, in order | Kept; a number or a boolean with the text it was written as (`Lexical`) |
| Whitespace | Kept in mixed content, dropped between the elements of element-only content |
| Comments, processing instructions, and namespace prefixes | Dropped |
| `xsi:schemaLocation` of the root | Dropped; the writer names the XSD of the version it writes. Any other `xsi:` attribute is rejected (INT-013) |
| The document type declaration | Not read, so a reference to an entity it declares is rejected |
| MathML and SSML | Trees of `ExtensionElement`, once checked against the schemas the XSD imports |
| The content of a custom interaction, and a `template` of a portable custom one | Trees of `ExtensionElement`, unchecked but for unsafe markup |
| `xi:include` | Rejected: a document holds all of its content itself |

Markup that would run script in the candidate's browser is rejected: an event-handler attribute and a URL with a scripting scheme anywhere (INT-003), and in content kept as written also an element that runs script or opens a browsing context, and a `data:` URL (INT-012). The interpretations named here are those of the [conformance suite](../../conformance/interpretations.md).

MathML and SSML, the vocabularies QTI embeds, are kept as written, as trees of `ExtensionElement`, once reading has checked each tree against the MathML 3 or SSML 1.1 schema the QTI 3.0.1 XSD imports, as a validator of XML Schema does. `src/content/vocabulary/` holds the declarations of both schemas, with the W3C notices their licences require, and one of its tests asks `xmllint` with the fetched schemas about every element with every child, attribute, and kind of value.

### What reading leaves open

- Five things that the XSD refuses are read all the same: `specs/qti/content-model` "What reading leaves to a validator" names them.
- An element of another vocabulary in MathML or SSML, such as one of SVG in an `annotation-xml`, is not checked against the schema of its own.
- A section document may branch to a node of the test that includes it. Reading the test with its section documents and items checks what each names of the others.
- A model built or changed in code is written as it is. One that `read` returned is written as a document that validates and reads back to an equal model, unless the document read was at one of the reader's limits of attributes, namespace declarations, or elements and attributes: the writer declares `xsi:schemaLocation` on the root, and a namespace where an element first needs it, which may pass the limit.

Where the XSD of the PNP profile, its information model, and the Best Practices guide disagree, interpretations INT-007 to INT-010 state the reading taken.

### Inspecting

Inspection reads a checked model and runs none of it. `view` gives an item as one QTI role is to see it: the rubric blocks whose `view` names the role, and for the candidate no correct response, mapping, processing, outcome, template, or context declaration, or feedback. Of a view, `catalog_cards` gives the cards whose support a PNP document activates or offers and does not prohibit (INT-023, INT-025).

What a wrong answer costs is said too often rather than too seldom. `penalty`, and the description of a test, say that one may take points where a lookup table gives the score, whatever the table holds, and where a question takes some that its test does not count. Two rules of a test it does not tell: one that sets the whole score to 0 for a wrong answer, and one that multiplies the score by an outcome that a wrong answer lowers to a share. Nor does it tell of an item that gives no answer points and whose rules for the others it cannot read.

```rust
use provatia_qti::pnp::PnpDocument;
use provatia_qti::{AssessmentItem, DocumentError, View};

fn main() -> Result<(), DocumentError> {
    let text = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    identifier="mars" title="Mars" xml:lang="en" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response><qti-value>MARS</qti-value></qti-correct-response>
  </qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-item-body>
    <p data-catalog-idref="red">Which planet is red?</p>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-simple-choice identifier="MARS">Mars</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-catalog-info>
    <qti-catalog id="red">
      <qti-card support="sign-language">
        <qti-file-href mime-type="video/mp4">signs/red.mp4</qti-file-href>
      </qti-card>
    </qti-catalog>
  </qti-catalog-info>
  <qti-response-processing
      template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>"#;
    let item = AssessmentItem::read(text)?;
    let candidate = item.view(View::Candidate);
    assert!(candidate.response_declarations[0].correct_response.is_none());

    let pnp = PnpDocument::read(
        r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">
  <activate-at-initialization-set><sign-language/></activate-at-initialization-set>
</access-for-all-pnp>"#,
    )?;
    assert_eq!(candidate.catalog_cards(&pnp)[0].catalog.as_str(), "red");
    Ok(())
}
```

The library resolves no file. `describe`, and reading a test with its documents, take functions that give, from an `href` and the name of the document that holds it, the section document it names, and of the item it names only what they use: its description, or its `DeclaredVariables`.

## Tests

`cargo test --package provatia-qti` runs the unit tests, the doc tests, this README's examples among them, and `tests/qti/`. Those of `tests/qti/` read the sources `conformance/fetch-sources.sh` downloads, and check each document written against its XSD with `xmllint`:

| Module | Checks |
|---|---|
| `corpus` | The round trip of every QTI 3 document of `qti-examples` but those `conformance/corpus-exclusions.tsv` lists, each of which is rejected |
| `write` | The round trip of the items of the choice and response processing fixtures, of an item and the test of the total-score fixture, of the planets package's items and test, and of the `qti-examples` item whose custom operator carries vendor attributes; and writing content nested to `xml::MAX_DEPTH` |
| `item` | The model read from the choice fixtures of the conformance suite and the first item of the planets package, the rejection of an interaction nested in a choice interaction's prompt or choice, a document with more violations than `MAX_DIAGNOSTICS_REPORTED`, and the cut of each value a violation quotes |
| `test`, `stimulus`, `content`, `interaction`, `catalog`, `companion`, `include` | Reading and the round trip of each construct, in documents written for one check |
| `catalog_cards` | The catalog cards a PNP document selects, and the catalogs of an item, a rubric block, and the feedback of a test they are found in |
| `vendor_extensions` | The custom interactions and custom operators of items, tests, and section documents, and the selections and orderings a vendor extends, each with its position |
| `answer_scores` | What one answer gives the score of an item, from the worst to the best, whether an item scores in part, and whether a wrong answer or none costs points |
| `value_types` | The rejection of a rule whose expression gives no value its variable holds and of a comparison of values of two types, each with what to write, and the type of each expression |
| `unmatched_keys` | The keys that no candidate can give and those of more answers than a candidate can give, the items that score nobody, and which items of `qti-examples`, the conformance fixtures, and `content/` are reported: nine examples, each a gap match whose key has more pairs than its interaction takes |
| `hidden_entries` | The entries of a mapping that no answer reaches, and which items of `qti-examples`, the conformance fixtures, and `content/` have any: two examples, and the fixture of INT-159 |
| `out_of_place` | That an element out of place is reported once, and nothing on its account |
| `unsafe_markup` | The rejection of markup that would run script |
| `element_ids` | The IDs of a document, and the references to them |
| `asset_references` | The files a document names, and their references rewritten |
| `view`, `describe`, `modeled` | Views by role, and that the candidate view of no item of the corpus but those excluded holds what a candidate may not see; descriptions; and which elements and attributes `modeled` reports |
| `pnp` | PNP documents: the examples of the Best Practices guide and documents written for one check, the output checked against the profile's XSD |
| `results` | Result documents with a value of every base type and cardinality, in each place a document holds one |
