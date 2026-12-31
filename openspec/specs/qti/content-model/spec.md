# qti/content-model Specification

## Purpose

Represents QTI 3.0.1 items, tests, sections, and stimuli, and PNP documents, as a validated model read from and written to XML without loss.

## Requirements

### Requirement: Read QTI 3.0.1 documents
The library SHALL read every item, test, section, and stimulus document that conforms to the QTI 3.0.1 XSD and its embedded Schematron rules and meets the rules of this spec. It SHALL reject one only for a violation of the XSD or of a requirement of this spec.

#### Scenario: Item document
- **WHEN** a schema-valid `qti-assessment-item` document is read
- **THEN** the library produces a model of the item containing its declarations, item body, and processing rules

#### Scenario: Vendor-defined construct
- **WHEN** a schema-valid item containing a `qti-custom-interaction` is read
- **THEN** the library reads it and retains the vendor-defined content

#### Scenario: Section without item references
- **WHEN** a test whose only test part holds one section with no item reference, which the XSD permits, is read
- **THEN** the library produces a model of the test and reports no violation

### Requirement: Located diagnostics
The library SHALL reject a document that violates a rule of this spec or the QTI 3.0.1 XSD, but for what "What reading leaves to a validator" names, and SHALL report every violation found, each with the line and column where it occurs and the constraint it violates, up to 100 violations, the number a problem document of the kernel lists (`specs/services/api-conventions` "Capped problem lists"): beyond that it SHALL report the first 100 and the number of the others.

#### Scenario: Two violations in one document
- **WHEN** a document has an unknown attribute on line 4 and lacks a required element on line 12
- **THEN** the library rejects the document and reports both violations with their locations

#### Scenario: More than a hundred violations
- **WHEN** a document with 150 elements that each carry an unknown attribute is read
- **THEN** the library rejects the document, reports the first 100 violations with their locations, and states that 50 more were found

### Requirement: Violation reported alone
The library SHALL report nothing that is wrong only because of another violation it reports, but that an element lacks the attribute it holds misspelt. Of the elements in one parent it SHALL report as out of place the fewest without which the others stand in order, and SHALL NOT report as lacking what stands there out of order. It SHALL NOT judge what refers to an element that it could not read, to an identifier of two elements, or to a variable by a type that its declaration does not tell.

#### Scenario: Element too many
- **WHEN** a `table` holds a second `caption` before its rows
- **THEN** the library rejects the document and reports the second `caption` alone

#### Scenario: Elements in another order
- **WHEN** an item declares its outcome variable before the two response variables that its interactions are bound to
- **THEN** the library rejects the item and reports the outcome declaration alone

#### Scenario: Branch without its expression
- **WHEN** a `qti-response-if` holds a rule and no expression
- **THEN** the library rejects the item and reports that the `qti-response-if` needs an expression, and nothing of the rule

#### Scenario: Catalog where none may stand
- **WHEN** the `qti-catalog-info` of an item stands in its item body, where a paragraph refers to one of its catalogs
- **THEN** the library rejects the item and reports the `qti-catalog-info` alone

#### Scenario: Misspelt base type
- **WHEN** a response declaration with `base-type="identifer"`, to which a choice interaction is bound, holds a correct response
- **THEN** the library rejects the item and reports the `base-type` alone

#### Scenario: Rule that sets a score declared an integer
- **WHEN** an item declares `SCORE` a single integer, and response processing sets it to a float
- **THEN** the library rejects the item and reports the declaration alone

#### Scenario: Interaction bound to the variable of another
- **WHEN** a text entry interaction is bound to the response variable of base type identifier that a choice interaction before it is bound to
- **THEN** the library rejects the item and reports that the variable is bound twice, and nothing of its base type

#### Scenario: Identifier of two sections
- **WHEN** a section of the second test part has the identifier of one in the first, and a branch rule that targets a later section of its own part
- **THEN** the library rejects the test and reports the second section's identifier alone

### Requirement: Document of QTI 2
The library SHALL refuse a document whose root element is in a namespace of QTI 2, such as `http://www.imsglobal.org/xsd/imsqti_v2p1`, by naming that version.

#### Scenario: Item of QTI 2.1
- **WHEN** a document whose root is `assessmentItem` in the namespace `http://www.imsglobal.org/xsd/imsqti_v2p1` is read as an item
- **THEN** the library refuses it, and says that it is QTI 2.1 and has to be converted to QTI 3

### Requirement: What reading leaves to a validator
The library SHALL read, and write back as read, five things that the QTI 3.0.1 XSD refuses: what a vendor adds to `qti-selection`, `qti-ordering`, or `qti-companion-materials-info` in a namespace whose schema is not at hand; an `xs:anyURI` that is not a URI, which a browser may load; a prefix that no declaration binds in the `role` of an SSML element; a name of letters that XML 1.0 admits since its fifth edition, such as Javanese; and in a match table, any value of its outcome (INT-019).

#### Scenario: Vendor's attribute that no schema declares
- **WHEN** a test holds `<qti-selection select="1" xmlns:v="urn:example:vendor" v:seed="4"/>`
- **THEN** the library reads the test and writes the attribute back

#### Scenario: Vendor's element that no schema declares
- **WHEN** the `qti-companion-materials-info` of an item ends in `<v:notes xmlns:v="urn:example:vendor"/>`
- **THEN** the library reads the item and writes the element back

#### Scenario: Address that is not a URI
- **WHEN** an item holds `<a href="planets/100%.html">`
- **THEN** the library reads the item and writes the address back

#### Scenario: Prefix of a role that nothing declares
- **WHEN** an item holds SSML's `<token role="pos:noun">`, with no declaration of the prefix `pos`
- **THEN** the library reads the item and writes the role back

#### Scenario: Name of letters that XML admits since its fifth edition
- **WHEN** an item holds `<p id="ꦗꦮ">`
- **THEN** the library reads the item and writes the ID back

#### Scenario: Number in a match table
- **WHEN** an outcome of base type float has a match table with `<qti-match-table-entry source-value="1" target-value="0.5"/>`
- **THEN** the library reads the item and writes the number back

### Requirement: Documents that include files
The library SHALL reject a document that holds an `xi:include`, wherever in it the XSD admits one, giving its line and column, and say to write what the file holds in its place: a document holds all of its content itself, so that nothing outside it changes what was reviewed.

#### Scenario: File included into an item
- **WHEN** the body of an item, a paragraph in it, or a prompt holds `<xi:include href="passage.xml"/>`
- **THEN** the library rejects the item, giving the line and column of the `xi:include`

#### Scenario: File included into what the library keeps as written
- **WHEN** a formula, or an element of a vendor in a custom interaction, holds `<xi:include href="passage.xml"/>`
- **THEN** the library rejects the item, giving the line and column of the `xi:include`

### Requirement: Values quoted in a diagnostic
The library SHALL cut a value of a document that a diagnostic quotes, such as an attribute value, a text, a pattern, an entity name, or an ID, to its first 1,024 bytes, the longest path in a package, and mark it `…`, so that a report stays small whatever the document holds.

#### Scenario: Value longer than a kilobyte
- **WHEN** an item whose `time-dependent` attribute holds 1,000,000 bytes is read
- **THEN** the library rejects the item, quoting the first 1,024 bytes of the value followed by `…`

### Requirement: Reader limits
The library SHALL reject a document that exceeds one of these limits, stopping at the first excess:

| Limit | Value |
|---|---|
| Nesting of elements, the root counted as one | 100; the pinned `qti-examples` corpus nests at most 16 |
| Attributes of one start tag, namespace declarations included | 128; the XSD declares up to 67 on one element, the corpus at most 12 |
| Namespace declarations in scope, those of enclosing elements included | 128; the corpus has at most 5 |

#### Scenario: Elements nested too deep
- **WHEN** a document nests 101 elements
- **THEN** the library rejects it with a located diagnostic

#### Scenario: Too many attributes
- **WHEN** a start tag carries 129 attributes
- **THEN** the library rejects the document with a located diagnostic

#### Scenario: Too many namespace declarations in scope
- **WHEN** a start tag declares a namespace inside an element that declares 128
- **THEN** the library rejects the document with a located diagnostic

### Requirement: Length of a name
The library SHALL reject a document with an element, an attribute, or a namespace whose name, a prefix included, has more than 256 characters, stopping at the first excess. The `qti-examples` corpus has at most 65.

#### Scenario: Name too long
- **WHEN** an element, an attribute, or a namespace has a name of 257 characters
- **THEN** the library rejects the document with a located diagnostic

### Requirement: Size of a document
The library SHALL reject a document of more than 100,000 elements and attributes, namespace declarations included, stopping at the first excess. The largest document of the conformance fixtures has 4,602, and the largest of the `qti-examples` corpus 639. The manifest of a package has a limit of its own (`specs/qti/content-packages` "Size of a manifest").

#### Scenario: Too many elements and attributes
- **WHEN** a document holds 33,333 elements of two attributes each inside its root, and one element more
- **THEN** the library rejects the document with a located diagnostic at the last element

### Requirement: Assets of a document
The library SHALL reject a document that refers to more than 1,000 assets and stimuli together, each image candidate of a `srcset` counted, and a reference each time it is written, with a located diagnostic at the first past it: whoever opens the content is sent a URL for each. The largest number is 35 in a document of the `qti-examples` corpus, and 23 in one of the conformance fixtures.

#### Scenario: Too many assets
- **WHEN** an item refers to a stimulus, 999 images in one `srcset`, and one more in the `img` after it
- **THEN** the library rejects the item with a located diagnostic at the `img`

### Requirement: Length of an identifier or a title
The library SHALL reject an identifier of more than 1,024 bytes in UTF-8, which a database can index, where the `qti-examples` corpus has at most 58 characters, and a title of a test, a section, an item, or a stimulus of more than 1,024 characters.

#### Scenario: Identifier too long
- **WHEN** an item has an `identifier` of 512 letters `é`, of two bytes each, and one letter more
- **THEN** the library rejects the item with a located diagnostic at the attribute

#### Scenario: Title too long
- **WHEN** a test, a section, an item, or a stimulus has a `title` of 1,025 characters
- **THEN** the library rejects the document with a located diagnostic

### Requirement: Values the XSD admits and no delivery can use
The library SHALL reject four values that the QTI 3.0.1 XSD admits, as the interpretation record states: an integer below -2<sup>63</sup> or above 2<sup>63</sup> - 1, or for an `xs:nonNegativeInteger` above 2<sup>64</sup> - 1 (INT-086); a length of `coords` above 2147483647 (INT-088); a `step` of a slider of 0 (INT-089); and a media type that holds a space or a control character (INT-094).

#### Scenario: Values no delivery can use
- **WHEN** an item holds a stylesheet of type `text/ css`, a hotspot choice of `coords` `1,2,2147483648`, a slider of `step` `0`, and `<qti-random-integer min="0" max="9223372036854775808"/>`
- **THEN** the library rejects the item and identifies the four attributes

### Requirement: Depth of sections across documents
The library SHALL reject a test read with its section documents whose sections, counted through the documents it includes, nest deeper than 100.

#### Scenario: Sections nested too deep through section documents
- **WHEN** a test is read with 101 section documents, of which it includes the first and each but the last includes the next
- **THEN** the library rejects the test with a located diagnostic at the test's reference

### Requirement: Entity references
The library SHALL reject a reference to an entity other than the five that XML predefines, with a located diagnostic. It reads no document type declaration, so it expands no entity a document declares, external or recursive.

#### Scenario: Entity declared in the document type
- **WHEN** an item declares the entity `planet` in its `DOCTYPE` and its item body holds `&planet;`
- **THEN** the library rejects the item with a located diagnostic at the reference

### Requirement: Schema instance attributes
The library SHALL reject an attribute of the XML Schema instance namespace on any element it reads, except `xsi:schemaLocation` on the root, as entry INT-013 of the interpretation record reads the Schematron rules that name extension attributes.

#### Scenario: Schema instance attribute below the root
- **WHEN** a `qti-response-declaration` carries `xsi:type="identifier"`
- **THEN** the library rejects the item with a located diagnostic naming the attribute

### Requirement: Referential and type validation
The library SHALL reject a document with an inconsistent reference or variable type: an interaction bound to an undeclared response variable, a response variable whose cardinality or base type the bound interaction cannot produce, a duplicate identifier where QTI requires uniqueness, or an expression that references an undeclared variable.

#### Scenario: Interaction bound to an undeclared variable
- **WHEN** an item contains a choice interaction with `response-identifier="RESPONSE"` and declares no response variable named `RESPONSE`
- **THEN** the library rejects the item and identifies the interaction and the missing declaration

#### Scenario: Incompatible base type
- **WHEN** a choice interaction is bound to a response variable with base type `float`
- **THEN** the library rejects the item and reports the incompatible binding

#### Scenario: Duplicate identifier
- **WHEN** an item declares two response variables with the same identifier
- **THEN** the library rejects the item and identifies both declarations

#### Scenario: Two weights of one identifier
- **WHEN** an item reference of a test holds two `qti-weight` with the identifier `W`
- **THEN** the library rejects the test and identifies both weights

#### Scenario: Undeclared variable in an expression
- **WHEN** response processing reads a variable the item does not declare
- **THEN** the library rejects the item and identifies the expression

### Requirement: Variable of several choices
The library SHALL reject an interaction bound to a response variable of single cardinality that allows more than one choice or association, or any number, and a gap match interaction bound to one that holds more than one gap (QTI 3.0.1 information model, Table 5.30.2 and those of the other interactions, and Table 5.57.8: "the interaction must be bound to a response with multiple cardinality").

#### Scenario: Several choices for a variable of one
- **WHEN** a `qti-hotspot-interaction` with `max-choices="2"` is bound to a response variable of single cardinality
- **THEN** the library rejects the item with a located diagnostic at the interaction

### Requirement: Response variable of one interaction
The library SHALL reject a response variable that two interactions are bound to, as their response or their `string-identifier` (QTI 3.0.1 information model, section 2.2.2.2: "Each response variable declared may be bound to one and only one interaction").

#### Scenario: Response variable of two interactions
- **WHEN** two choice interactions of an item are bound to `RESPONSE`
- **THEN** the library rejects the item and identifies the second interaction and the first

### Requirement: Variable that shows or hides content
The library SHALL reject feedback whose `outcome-identifier`, and template content or a choice whose `template-identifier`, names a variable that is not of base type identifier and of single or multiple cardinality (QTI 3.0.1 information model, Table 5.49.1 and those of the other elements: "must have a base-type of identifier and be of either single or multiple cardinality").

#### Scenario: Feedback shown by a number
- **WHEN** the `outcome-identifier` of a `qti-feedback-block` names an outcome variable of base type float
- **THEN** the library rejects the item with a located diagnostic at the `qti-feedback-block`

### Requirement: Type of the value a rule sets
The library SHALL reject a rule of processing whose expression gives only values of another cardinality or base type than the variable it sets (QTI 3.0.1 information model, section 5.130.2: "must have an effective base-type and cardinality that matches"), and SHALL name the variable, both types, and what to write. It SHALL admit a rule whose type the document does not tell, as of a custom operator, a field of a record, or a variable of an item the test is read without.

#### Scenario: Integer set to a float
- **WHEN** response processing sets `SCORE`, a single float, to a `qti-base-value` of base type integer
- **THEN** the library rejects the item with a located diagnostic at the rule, which names `SCORE`, `single float`, `single integer`, and `qti-integer-to-float`

#### Scenario: Number of a custom operator
- **WHEN** response processing sets `SCORE` to the `qti-sum` of an integer and a `qti-custom-operator`
- **THEN** the library reads the item

#### Scenario: Item's variable of another type
- **WHEN** a test is read with the variables of its item `I`, and outcome processing sets an integer to `I.SCORE`, a float
- **THEN** the library rejects the test with a located diagnostic at the rule

### Requirement: Type of the values a test collects of its items
The library SHALL take the values of a `qti-test-variables` without a `base-type` for integers where every item of the test, or of the section it names, that declares the variable a single number declares it an integer, and for floats where every such item declares it a float. It SHALL reject one whose `base-type` is integer or float where every such item declares the other, since it never has a value. It SHALL tell neither of a test read without one of its items.

#### Scenario: Sum of integers set to a float
- **WHEN** a test is read with the variables of its items, which all declare `POINTS` an integer, and sets `TOTAL`, a float, to the `qti-sum` of their `POINTS`
- **THEN** the library rejects the test with a located diagnostic at the rule, which names `qti-integer-to-float`, and one that collects their `POINTS` with the `base-type` float with a diagnostic at its `qti-test-variables`

#### Scenario: Items that declare a variable of two types
- **WHEN** of the items of the test some declare `POINTS` an integer and others a float
- **THEN** the library reads the test

### Requirement: Types of the values an expression compares
The library SHALL reject a `qti-match`, `qti-contains`, `qti-member`, or `qti-delete` that never compares a value of its first operand with one of its second, since the two are not of the base types and cardinalities it takes (QTI 3.0.1 information model, section 2.11.3), and SHALL name both types and the types it takes. It SHALL admit one whose types the document does not tell, as it does a rule.

#### Scenario: Several answers matched with one
- **WHEN** response processing compares `RESPONSE`, a multiple identifier, with a `qti-base-value` of base type identifier by `qti-match`
- **THEN** the library rejects the item with a located diagnostic at the `qti-match`, which names `multiple identifier` and `single identifier`

#### Scenario: Comparison with a field of a record
- **WHEN** response processing compares a field of a record with a string by `qti-match`
- **THEN** the library reads the item

### Requirement: Types of the values an operator takes
The library SHALL reject an operator with an operand that gives only values of a cardinality or base type that the operator does not take (QTI 3.0.1 information model, section 2.11.3), a container of values of two base types, and a condition that is never a single boolean, and SHALL name what is taken and what is given. It SHALL admit an operand whose types the document does not tell, as it does in a rule, and one for which the operator has a result, as `qti-max` has NULL for a string.

#### Scenario: Sum of a string
- **WHEN** response processing holds a `qti-sum` of a string
- **THEN** the library rejects the item with a located diagnostic, which names `qti-sum`, the cardinalities and base types it takes, and `single string`

#### Scenario: Maximum of a string
- **WHEN** response processing asks with `qti-is-null` for the `qti-max` of a float and a string
- **THEN** the library reads the item, since the information model says that the maximum is NULL

#### Scenario: Container of two base types
- **WHEN** response processing puts an identifier and a string into one `qti-multiple`
- **THEN** the library rejects the item with a located diagnostic, which names both base types

#### Scenario: Number as a condition
- **WHEN** the expression of a `qti-response-if`, of a `qti-template-constraint`, or of a test's `qti-pre-condition` is a float
- **THEN** the library rejects the document with a located diagnostic at the expression

### Requirement: Type of the value a lookup takes
The library SHALL reject a `qti-lookup-outcome-value` whose expression gives only values that the lookup table of its outcome does not take: a match table takes a single integer, and an interpolation table a single integer, float, or duration (QTI 3.0.1 information model, Table 5.87.2).

#### Scenario: Float looked up in a match table
- **WHEN** response processing looks a float up in the `qti-match-table` of `GRADE`
- **THEN** the library rejects the item with a located diagnostic at the rule, which names `GRADE`, `integer`, and `single float`

### Requirement: Variables named by a shared stimulus
The library SHALL reject a shared stimulus whose content names a variable (interpretation INT-131): a stimulus declares none, and its content is "supplied in the same context for each of the Assessment Items that make use of it" (QTI 3.0.1 information model, section 4.3).

#### Scenario: Feedback in a shared stimulus
- **WHEN** a shared stimulus holds a `qti-feedback-inline`, a `qti-template-inline`, or a `qti-printed-variable`
- **THEN** the library rejects the stimulus with a located diagnostic at that element

### Requirement: Values a declaration holds
The library SHALL reject a default value or a correct response of several values for a variable of single cardinality, and a value of either whose `base-type` differs from its variable's or that names no field of a record or one another value names: the QTI 3.0.1 information model, Tables 7.46.1 and 7.46.2, gives a value's `base-type` and `field-identifier` to "a value that forms part of a record".

#### Scenario: Several values for a variable of one
- **WHEN** the `qti-default-value` of a context, response, outcome, or template variable of single cardinality, or its `qti-correct-response`, holds two values
- **THEN** the library rejects the document, identifying that element

#### Scenario: Value its variable cannot hold
- **WHEN** a `qti-correct-response` of a response variable of base type identifier holds `<qti-value base-type="integer">5</qti-value>`, a `qti-default-value` of a record holds a `qti-value` without `field-identifier`, and another names one field twice
- **THEN** the library rejects the item, identifying the first two `qti-value` elements and the third `qti-default-value`

### Requirement: Base type of a declaration
The library SHALL reject a variable of record cardinality that declares a `base-type`, any other that declares none and holds a value without its own, a `qti-area-mapping` of a response variable whose base type is not point, and a `qti-mapping` of one whose base type is file or duration (QTI 3.0.1 information model, Table 5.34.3: "Variables with record cardinality have no base-type"; sections 7.46, 5.5: "from a source set of point values", and 5.88: "any base-type (except file and duration)").

#### Scenario: Declaration without its base type
- **WHEN** a response declaration of multiple cardinality without `base-type` holds a correct response of three values
- **THEN** the library rejects the item and reports once, at the declaration, that it needs a `base-type`

#### Scenario: Area mapping of identifiers
- **WHEN** a response variable of base type identifier has a `qti-area-mapping`
- **THEN** the library rejects the item with a located diagnostic at the declaration

### Requirement: Section document that includes itself
The library SHALL reject a section document that includes itself, directly or through other section documents.

#### Scenario: Section document that includes itself
- **WHEN** a test is read with a section document whose `qti-assessment-section-ref` includes that same document
- **THEN** the library rejects the test with a located diagnostic at that reference

### Requirement: Declarations the information model fixes
The library SHALL reject a `qti-map-response` or the `map_response` template on a response variable without a `qti-mapping`, or a `qti-map-response-point` or the `map_response_point` template on one without a `qti-area-mapping` (QTI 3.0.1 information model, section 2.11.1.5: "the associated mapping, which must have been declared").

#### Scenario: Mapping that a response variable lacks
- **WHEN** response processing holds `<qti-map-response identifier="RESPONSE"/>` and the declaration of `RESPONSE` has no `qti-mapping`
- **THEN** the library rejects the item with a located diagnostic at the `qti-map-response`

### Requirement: Correct response of the match_correct template
The library SHALL reject the `match_correct` template when neither the declaration of `RESPONSE` nor template processing gives that variable a correct response (QTI 3.0.1 information model, section 2.5.1: "A response variable with called RESPONSE must have been declared and have an associated correct value").

#### Scenario: Correct response that the match_correct template lacks
- **WHEN** an item's response processing is the `match_correct` template and neither the declaration of `RESPONSE` nor template processing gives it a correct response
- **THEN** the library rejects the item with a located diagnostic at the `qti-response-processing`

### Requirement: Outcomes the information model types
The library SHALL reject an item's outcome `SCORE` or `MAXSCORE` that is not a single float, an item's or a test's `PASSED` that is not a single boolean (QTI 3.0.1 information model, section 2.2.2.3: "SCORE MUST be a float", "MAXSCORE MUST be a float", "PASSED MUST be a boolean"), and a declaration of a built-in variable, which "must not be declared" (section 2.2.2): `numAttempts`, `duration`, and `completionStatus` in an item, and `duration` in a test (section 2.8.5).

#### Scenario: Outcome whose name fixes its type
- **WHEN** an item declares the outcome `SCORE` of base type `integer`
- **THEN** the library rejects the item with a located diagnostic at the declaration

#### Scenario: Item outcome named completionStatus
- **WHEN** an item declares an outcome variable `completionStatus`
- **THEN** the library rejects the item with a located diagnostic at the declaration

#### Scenario: Test outcome named duration
- **WHEN** a test declares an outcome variable `duration`
- **THEN** the library rejects the test with a located diagnostic at the declaration

### Requirement: Selection counts
The library SHALL reject a `qti-selection` whose `select` is negative, exceeds the number of its section's members without replacement, or is less than the number of its required members (QTI 3.0.1 information model, Tables 5.129.1 and 4.2.2).

#### Scenario: Selection of more members than a section holds
- **WHEN** a section of three members declares `<qti-selection select="4"/>` without replacement
- **THEN** the library rejects the test with a located diagnostic at the section

### Requirement: Comparison tolerance
The library SHALL reject a `qti-equal` in the absolute or relative mode whose `tolerance` is not one or two values, each a positive number or the identifier of a template or outcome variable, as Table 5.46.2 of the QTI 3.0.1 information model requires ("The tolerance consists of two positive numbers, t0 and t1 ... If only one value is given it is used for both").

#### Scenario: Tolerance of an absolute comparison
- **WHEN** response processing holds `<qti-equal tolerance-mode="absolute">` with no `tolerance`, or one with `tolerance="0.1 0.2 0.3"`
- **THEN** the library rejects the item with a located diagnostic at each `qti-equal`

### Requirement: Figures a number is rounded to
The library SHALL reject a `qti-round-to` or `qti-equal-rounded` whose `figures`, written as a number, is less than 1 in the mode of significant figures or less than 0 in that of decimal places (QTI 3.0.1 information model, Tables 5.47.2 and 5.119.2: "the value of figures must be a non-zero positive integer" and "must be an integer greater than or equal to zero").

#### Scenario: Rounding to no significant figure
- **WHEN** response processing holds `<qti-round-to rounding-mode="significantFigures" figures="0">`
- **THEN** the library rejects the item with a located diagnostic at the `qti-round-to`

### Requirement: Regular expressions
The library SHALL reject a document whose `pattern-mask`, or whose `pattern` of `qti-pattern-match` other than `{` and `}` around an identifier, is not a regular expression of XML Schema Part 2, Appendix F, the syntax the QTI 3.0.1 information model gives both, and a `qti-pattern-match` whose braces name no template variable: "A references must match the identifier in a corresponding 'template declaration'" (section 2.7.2).

#### Scenario: Pattern mask outside Appendix F
- **WHEN** an item's text entry interaction carries `pattern-mask="[a-"`
- **THEN** the library rejects the item with a located diagnostic at the interaction

#### Scenario: Pattern that names an outcome variable
- **WHEN** an item's response processing holds `<qti-pattern-match pattern="{SCORE}">` and `SCORE` is an outcome variable
- **THEN** the library rejects the item with a located diagnostic at the expression

### Requirement: Bounds of a regular expression
The library SHALL reject a document whose `pattern-mask`, or whose `pattern` of `qti-pattern-match`, is beyond these bounds: 10,000 characters, groups and character class subtractions nested 32 deep, and a quantifier's count of 4,294,967,295.

#### Scenario: Pattern mask beyond a bound
- **WHEN** an item's text entry interaction carries a `pattern-mask` of 10,001 characters
- **THEN** the library rejects the item with a located diagnostic at the interaction

### Requirement: Element IDs
The library SHALL reject a document in which two attributes of the type `xs:ID` carry one value, or a value of an `xs:IDREF` or `xs:IDREFS` attribute is carried by no `xs:ID` attribute. One check covers the whole document, its QTI, MathML, and SSML content alike, each attribute of the type its schema gives it, as "QTI ID attributes" and "QTI ID reference attributes" state for QTI elements.

#### Scenario: Repeated element ID
- **WHEN** an item body holds two elements with `id="intro"`
- **THEN** the library rejects the item and identifies both elements

#### Scenario: ID reference to no element
- **WHEN** a `p` of an item body carries `aria-describedby="note"` and no element of the item has the `id` `note`
- **THEN** the library rejects the item and identifies the attribute

### Requirement: QTI ID attributes
The library SHALL read these attributes of QTI elements, and no other, as IDs, as the QTI 3.0.1 XSD types them, directly or through `UniqueIdentifierDType`: `id`, except that of `qti-interaction-module`, an `xs:NCName`; and `identifier` of `qti-response-declaration`.

#### Scenario: Element ID equal to a response identifier
- **WHEN** an item declares the response variable `RESPONSE` and a `p` of its body carries `id="RESPONSE"`
- **THEN** the library rejects the item and identifies the `id`

### Requirement: QTI ID reference attributes
The library SHALL read these attributes of QTI elements, and no other, as ID references, as the QTI 3.0.1 XSD types them:

| Type | Attributes |
|---|---|
| `xs:IDREF` | `aria-activedescendant`, `aria-details`, `aria-errormessage`, `data-catalog-idref`; `response-identifier` and `string-identifier` of `qti-text-entry-interaction`; `variable-identifier-ref` of `qti-outcome-declaration` |
| `xs:IDREFS` | `aria-controls`, `aria-describedby`, `aria-flowto`, `aria-labelledby`, `aria-owns` |

#### Scenario: Outcome reference to no element
- **WHEN** an item's `qti-outcome-declaration` carries `variable-identifier-ref="answer"` and no element of the item has the `id` `answer`
- **THEN** the library rejects the item and identifies the attribute

### Requirement: Embedded Schematron rules
The library SHALL reject a document that breaks an assertion of the Schematron rules embedded in the QTI 3.0.1 XSD, which the XSD describes as rules "to further enforce the QTI v3.0 Information Model", and SHALL report each broken assertion as a located diagnostic naming it. Where an assertion's test differs from its stated text, the library SHALL apply the stated text, as the entries of the interpretation record that name a Schematron assertion, such as INT-014, read them.

#### Scenario: Expression not allowed in response processing
- **WHEN** an item's response processing holds a `qti-outcome-minimum` expression
- **THEN** the library rejects the item with a located diagnostic naming `RULE GENERAL 1a: Assertion 1`

#### Scenario: Assertion whose test differs from its text
- **WHEN** an item declares the template variable `A` and its portable custom interaction holds `<qti-template-variable template-identifier="A"/>`, which the test of `RULE INTERACTION 20Bb: Assertion 1` reads through an attribute `templateIdentifier` the XSD does not declare
- **THEN** the library reads the item and reports no violation

### Requirement: Hotspot of the whole image
The library SHALL reject a hotspot or graphic order interaction in which a `qti-hotspot-choice` whose `shape` is `default` is not the last, and a graphic gap match interaction with a hotspot of that shape (QTI 3.0.1 information model, section 5.67: "The default hotspot, if defined, must appear last"; Table 5.60.9: "The default hotspot must not be defined").

#### Scenario: Default hotspot before another
- **WHEN** a `qti-hotspot-interaction` lists a hotspot of the shape `default` before a circle
- **THEN** the library rejects the item with a located diagnostic at the hotspot of the shape `default`

### Requirement: Number of choices to order or place
The library SHALL reject an order, graphic order, or position object interaction whose `min-choices` is 0, and an order or graphic order interaction whose `min-choices`, or the `max-choices` beside it, is more than its choices (QTI 3.0.1 information model, Tables 5.61.1, 5.61.2, 5.97.2, and 5.107.2: "min-choices must be 1 or greater but must not exceed the number of choices available").

#### Scenario: More choices to order than an interaction holds
- **WHEN** a `qti-order-interaction` of two choices declares `min-choices="3"`
- **THEN** the library rejects the item with a located diagnostic at the interaction

### Requirement: Choices and pairs that a minimum asks for
The library SHALL reject an interaction whose `max-choices` or `max-associations`, which is 1 where the QTI 3.0.1 XSD gives an absent one that default, is not 0 and less than its `min-choices` or `min-associations` (QTI 3.0.1 information model, Table 5.30.3: "min-choices must be less than or equal to the limit imposed by max-choices"), and an inline choice interaction whose `min-choices` is more than 1.

#### Scenario: Several choices required without a maximum
- **WHEN** a `qti-choice-interaction` declares `min-choices="2"` and no `max-choices`
- **THEN** the library rejects the item with a located diagnostic at the interaction

#### Scenario: Two inline choices required
- **WHEN** a `qti-inline-choice-interaction` declares `min-choices="2"`
- **THEN** the library rejects the item with a located diagnostic at the interaction

### Requirement: Pairs that an answer can make
The library SHALL reject an interaction that asks for more pairs than an answer to it can hold, as entry INT-085 of the interpretation record counts the two: by its `min-associations`, by the `match-min` of its choices, or by its `required` gaps, against its `max-associations` and the pairs that the `match-max` and the `match-group` of its choices allow.

#### Scenario: More pairs required than the choices make
- **WHEN** a `qti-associate-interaction` of four choices, each with a `match-max` of 1, declares `min-associations="2"`, and the `match-group` of one of them names no other choice
- **THEN** the library rejects the item with a located diagnostic at the interaction

#### Scenario: Required gaps beyond the maximum
- **WHEN** a `qti-gap-match-interaction` of two gaps that are `required` declares `max-associations="1"`
- **THEN** the library rejects the item with a located diagnostic at the interaction

### Requirement: Number of texts to enter
The library SHALL reject an extended text interaction bound to a response variable of multiple or ordered cardinality that has no `max-strings`, one whose `min-strings` is more than its `max-strings`, and one bound to a variable of single or record cardinality, which holds one string, whose `min-strings` is more than 1 (QTI 3.0.1 information model, Tables 5.48.6 and 5.48.7: "The max-strings characteristic is required when the interaction is bound to a response variable that is a container").

#### Scenario: Several texts without a maximum
- **WHEN** a `qti-extended-text-interaction` without `max-strings` is bound to a response variable of multiple cardinality
- **THEN** the library rejects the item with a located diagnostic at the interaction

### Requirement: No interaction where a candidate cannot answer it
The library SHALL reject a document in which an interaction stands, at any depth, in a `qti-rubric-block`, a `qti-modal-feedback`, or a `qti-test-feedback`, each of which "must not contain" one (QTI 3.0.1 information model, sections 5.120, 5.93, and 5.157), in a `qti-feedback-block` or a `qti-feedback-inline` of an item that is not adaptive (sections 5.49 and 5.52), or in a `qti-card`, a shared stimulus, or a rubric block of a test, as entry INT-138 of the interpretation record reads them.

#### Scenario: Interaction in the feedback of an item that is not adaptive
- **WHEN** a `qti-feedback-block` of an item without `adaptive="true"` holds a paragraph that holds a `qti-text-entry-interaction`
- **THEN** the library rejects the item and identifies the interaction

#### Scenario: Interaction in a rubric block
- **WHEN** a `qti-rubric-block` of an item body, for the scorer, holds a paragraph that holds a `qti-text-entry-interaction`
- **THEN** the library rejects the item and identifies the interaction

#### Scenario: Interaction in modal feedback
- **WHEN** a `qti-modal-feedback` holds a paragraph that holds a `qti-text-entry-interaction`
- **THEN** the library rejects the item and identifies the interaction

#### Scenario: Interaction in a shared stimulus
- **WHEN** a paragraph of a shared stimulus holds a `qti-inline-choice-interaction`
- **THEN** the library rejects the stimulus and identifies the interaction

#### Scenario: Interaction in a rubric block of a test
- **WHEN** a `qti-rubric-block` of a section holds a paragraph that holds a `qti-inline-choice-interaction`
- **THEN** the library rejects the test and identifies the interaction

### Requirement: Place of a gap and a hottext
The library SHALL reject a `qti-gap` outside a `qti-gap-match-interaction` and a `qti-hottext` outside a `qti-hottext-interaction` (QTI 3.0.1 information model, section 5.55: a gap "must only appear within a 'gapMatchInteraction'"; section 5.65: a hottext "is used within the content of an hotTextInteraction").

#### Scenario: Gap outside a gap match interaction
- **WHEN** a paragraph of an item body holds a `qti-gap`
- **THEN** the library rejects the item with a located diagnostic at the `qti-gap`

### Requirement: No interaction inside an interaction
The library SHALL reject an item in which an interaction holds another interaction at any depth, in its prompt, in a choice, or in the content a custom interaction keeps as written, as entry INT-014 of the interpretation record reads the rule sets `RULE_SET_INTERACTION_01A` to `RULE_SET_INTERACTION_20A` embedded in the QTI 3.0.1 XSD, with assertions such as "A ChoiceInteraction MUST NOT contain a HotspotInteraction".

#### Scenario: Interaction nested in a choice
- **WHEN** a `qti-simple-choice` holds a `div` that holds a `qti-choice-interaction`
- **THEN** the library rejects the item and identifies the nested interaction

#### Scenario: Interaction nested in the prompt
- **WHEN** the `qti-prompt` of a `qti-choice-interaction` holds a `div` that holds a `qti-text-entry-interaction`
- **THEN** the library rejects the item and identifies the nested interaction

#### Scenario: Interaction in the content of a custom interaction
- **WHEN** a `qti-custom-interaction` holds a vendor element that holds a `qti-slider-interaction`
- **THEN** the library rejects the item and identifies the nested interaction

### Requirement: Branch rule targets
The library SHALL reject a test with a branch rule whose target the QTI 3.0.1 information model does not allow: an item reference or section that does not follow the rule's own in the same test part, or a test part that does not follow the rule's own (section 5.23); or an item reference or section inside a section included by `qti-assessment-section-ref`, which section 7.5 makes a leaf for branching.

#### Scenario: Backward branch target
- **WHEN** a test declares a branch rule whose target precedes the item that carries the rule
- **THEN** the library rejects the test

#### Scenario: Branch into a referenced section
- **WHEN** a test whose `qti-assessment-section-ref` `s2` includes a section document whose root section `moons` holds the item reference `q7` is read with that document, and branch rules earlier in the test part target `q7`, `s2`, and `moons`
- **THEN** the library rejects the test and identifies the branch rule targeting `q7`, and only that rule

#### Scenario: Branch to a later section of the same test part
- **WHEN** a branch rule on the first item reference of a test part targets the last section of that test part, which is not the section holding the rule
- **THEN** the library reads the test and reports no violation

### Requirement: Branch to an item selected with replacement
The library SHALL reject a test with a branch rule that targets an item reference whose section, or a section around that, selects with replacement (QTI 3.0.1 information model, section 5.98: "The use of selection with replacement enables two or more instances of an item referred to by the same assessment-item-ref to appear in the sequence of items for a test. It is therefore an error to make such an item the target of a branch-rule").

#### Scenario: Branch to an item selected with replacement
- **WHEN** a linear test part holds a section that selects 2 of its item references with replacement, and a branch rule in an earlier section targets one of those item references
- **THEN** the library rejects the test and identifies the branch rule

#### Scenario: Branch into a section selected with replacement
- **WHEN** the section that selects with replacement holds a section, and the branch rule targets an item reference inside that one
- **THEN** the library rejects the test and identifies the branch rule

### Requirement: Adaptive section beside sections
The library SHALL reject an adaptive section that stands in a section or holds one (CAT 1.0 implementation guide, section 2.3).

#### Scenario: Adaptive section nested in a section
- **WHEN** a test part holds a section that holds an adaptive section, and an adaptive section that holds a section
- **THEN** the library rejects the test and identifies both adaptive sections

### Requirement: Results a test reads
The library SHALL reject, in a test but outside its outcome processing, an expression over a subset of the items, such as `qti-number-correct`, and the duration of the test, a part, or a section (INT-090).

#### Scenario: Item subset outside outcome processing
- **WHEN** a test's pre-condition holds `qti-number-correct`, a branch rule `qti-test-variables`, and a template default `qti-number-selected`
- **THEN** the library rejects the test and identifies the three expressions

#### Scenario: Duration outside outcome processing
- **WHEN** a test's pre-condition reads `duration` and a branch rule `S.duration`, and its outcome processing reads both durations
- **THEN** the library rejects the test and identifies the pre-condition's and the branch rule's reads, and only those

### Requirement: Area in percentages
The library SHALL reject an area in percentages, of a `qti-inside` or of an area mapping, where no image of a graphic interaction gives the length they are percentages of.

#### Scenario: Area in percentages of no graphic interaction
- **WHEN** an item's response processing tests with `qti-inside` in percentages, and maps an area mapping in percentages, of a response variable bound to no graphic interaction
- **THEN** the library rejects the item and identifies the `qti-inside` and the `qti-map-response-point`

#### Scenario: Percentages in a test
- **WHEN** a test's outcome processing holds a `qti-inside` in percentages and maps an item's area mapping in percentages
- **THEN** the library rejects the test and identifies the `qti-inside` and the `qti-map-response-point`

### Requirement: Item variable that a test names
The library SHALL reject, in a test read with its items, an item variable that its item does not declare as the expression needs, and a template default that names no template variable of its item, or gives it only values of another cardinality or base type (QTI 3.0.1 information model, Table 5.152.2: "a value with base-type and cardinality matching the declaration of the associated variable's qti-template-declaration").

#### Scenario: Item variable a test reads
- **WHEN** a test read with its item reads `I.NOPE`, which the item does not declare, the `duration` of the item, which is not time-dependent, and maps a response that declares no mapping, and a template default sets `SCORE`, an outcome variable
- **THEN** the library rejects the test and identifies each

#### Scenario: Template default of another type
- **WHEN** a test read with its items gives `T`, an integer template variable of its item `J`, the value of `I.SCORE`, a float
- **THEN** the library rejects the test with a located diagnostic at the reference to `J`, which names `T`, `single integer`, and `single float`

### Requirement: Section document read alone
The library SHALL check the pre-conditions, branch rules, and template defaults of a section document, which read what the test that includes it declares, as it reads that test, and SHALL accept the section document read alone whatever they read.

#### Scenario: Condition of a section document
- **WHEN** a section document whose pre-condition reads the outcome `LEVEL` is read alone, and then with a test that declares no `LEVEL`
- **THEN** the library accepts the section document, and rejects the test, giving the line and column of the expression in the section document

### Requirement: One card of a support
The library SHALL reject a catalog with two cards of one support, and a card with two entries whose `default` is true (QTI 3.0.1 information model, Table 5.26.1: "Use only one card for any particular named support in a catalog"; Table 5.27.2: "Only one of the CardEntry instances can have a default designation").

#### Scenario: Two cards of one support
- **WHEN** a `qti-catalog` holds two `qti-card` elements with `support="high-contrast"`
- **THEN** the library rejects the document with a located diagnostic at the `qti-catalog`

### Requirement: Markup restricted to the QTI HTML subset
The library SHALL accept in content bodies only the elements and attributes the QTI 3.0.1 XSD declares, so it SHALL reject a `script` element, which the XSD does not declare. It SHALL also reject an event-handler attribute or a URL with a scripting scheme, which the XSD admits on HTML elements and entry INT-003 of the interpretation record rules out.

#### Scenario: Script element
- **WHEN** an item body contains a `script` element
- **THEN** the library rejects the document

#### Scenario: Event-handler attribute
- **WHEN** an item body contains a `div` carrying `onclick="steal()"`
- **THEN** the library rejects the document

#### Scenario: Scripting URL
- **WHEN** an item body contains an anchor whose `href` uses the `javascript:` scheme
- **THEN** the library rejects the document

### Requirement: Attributes an HTML element needs in its place
The library SHALL reject a `source` of an `audio` or a `video` without `src`, a `source` of a `picture` without `srcset`, a `track` of the kind `subtitles` without `srclang`, and a `bdo` whose `dir` is absent or `auto` (QTI 3.0.1 information model, Tables 5.135.1, 5.135.3, and 5.163.3, and section 5.11: "Authors must specify the dir attribute on this tag").

#### Scenario: Subtitles without a language
- **WHEN** a `video` holds `<track kind="subtitles" src="mars.vtt"/>`
- **THEN** the library rejects the item with a located diagnostic at the `track`

### Requirement: Header cells and columns of a table
The library SHALL reject a cell whose `headers` names anything but the `id` of a `th` of the same table, as assistive technology would announce no header or another one, and a `table` that holds a `col` beside a `colgroup` (QTI 3.0.1 information model, Table 5.140.1: "each of which must have the value of an ID of a 'th' tag taking part in the same table"; Table 5.142.4: "If a table contains a colgroup it must not directly contain any col elements").

#### Scenario: Header cell of another table
- **WHEN** a cell's `headers` is `planet`, the `id` of a `th` of the table that holds the cell's own table
- **THEN** the library rejects the item with a located diagnostic at the `headers`

### Requirement: QTI content inside MathML and SSML
Inside MathML or SSML, the library SHALL read an element of the QTI namespace against its declaration only when it is inline HTML that holds no element named `qti-` and no element that may name a file, and SHALL reject any other, as entry INT-079 of the interpretation record reads the wildcards of both schemas. It SHALL reject an element that either schema declares abstract, for others to stand in its place, also where a wildcard would admit it.

#### Scenario: Abstract element of MathML
- **WHEN** an item body holds a `math` whose `annotation-xml` holds an `m:PresentationExpression`
- **THEN** the library rejects the item, identifying that element

#### Scenario: QTI content inside SSML or MathML
- **WHEN** an item body holds `<ssml:emphasis>The moon <b>Phobos</b></ssml:emphasis>`, an `ssml:sub` holding an `img`, and an `ssml:sub` holding a `span` that holds a `qti-choice-interaction`
- **THEN** the library reads the `b` and rejects the item, identifying the `img` and the `span`

### Requirement: Markup kept as written
In content the model keeps as written, such as the content of a `qti-custom-interaction`, the `template` of a portable custom interaction, and MathML and SSML, the library SHALL reject every element that runs script or opens a browsing context, and every URL with a scripting or `data:` scheme in an attribute that loads or navigates, as entry INT-012 of the interpretation record lists them. It SHALL read the QTI content of an `xi:fallback` as the content it stands in for.

#### Scenario: Browsing context in content kept as written
- **WHEN** the content of a `qti-custom-interaction` holds an `iframe`
- **THEN** the library rejects the document

#### Scenario: Data URL in content kept as written
- **WHEN** the `template` of a `qti-portable-custom-interaction` holds an `a` whose `href` uses the `data:` scheme
- **THEN** the library rejects the document

### Requirement: Lossless round trip
Writing a model read from schema-valid XML SHALL produce schema-valid XML equivalent to the input. The output MAY pass a limit of "Reader limits" or "Size of a document" that the document read was at, by the declarations the writer adds.

#### Scenario: Read, write, read
- **WHEN** a schema-valid document is read, written, and the output is read again
- **THEN** the two models are equal

#### Scenario: Output is schema-valid
- **WHEN** any model read from schema-valid XML is written
- **THEN** the output validates against the QTI 3.0.1 XSD

### Requirement: Equivalence of written XML
XML written from a model read from schema-valid XML SHALL hold the same elements, attributes, attribute values, and text as the input, the elements and text in the same order, including `data-*` attributes. Comments, processing instructions, attribute order, which XML gives no meaning, namespace prefixes, whitespace QTI does not treat as significant, and the root's `xsi:schemaLocation`, which the writer sets to the XSD of the version it writes, are outside the equivalence.

#### Scenario: Equivalent output
- **WHEN** a schema-valid item whose body holds `data-*` attributes and text mixed with inline elements is read and written
- **THEN** the output holds the same elements, attributes, attribute values, and text as the input, the elements and text in the same order

### Requirement: PNP documents
The library SHALL read and write PNP documents that conform to the QTI 3 profile of AccessForAll PNP 3.0, with the located diagnostics and lossless round trip of QTI content.

#### Scenario: Additional testing time
- **WHEN** a PNP document declaring `additional-testing-time` with a `time-multiplier` of 2 is read
- **THEN** the model holds that support with its multiplier

#### Scenario: Element outside the profile
- **WHEN** a PNP document contains an element the profile does not define
- **THEN** the library rejects it with a located diagnostic
