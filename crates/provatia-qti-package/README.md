# provatia-qti-package

Reading QTI 3.0.1 content packages, building them from QTI documents, and writing them: ZIP archives with `imsmanifest.xml` at their root, in the QTI 3 profile of IMS Content Packaging 1.2 (QTI 3 Best Practices and Implementation Guide, section 6). The kernel imports packages through it.

## Use

Reading a package yields its documents with every reference between them resolved:

```rust
use bytes::Bytes;
use provatia_qti::Identifier;
use provatia_qti_package::{Limits, Package};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The package of `doc/planets/` as a ZIP archive: a test whose section
    // holds the item mars and refers to the section document of moons.
    let archive: Vec<u8> = include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/planets.rs"));
    let package = Package::read(&Bytes::from(archive), Limits::default())?;
    let [test] = package.tests() else {
        panic!("the package holds one test")
    };
    let mars = &package.items()[&test.item_paths[&Identifier::from_static("I1")]];
    let moons = &package.sections()[&test.section_paths[&Identifier::from_static("M")]];
    assert_eq!((mars.title.as_str(), moons.section.title.as_str()), ("Mars", "Moons"));
    Ok(())
}
```

Building one from documents and the files they refer to gives a package to write:

```rust
use bytes::Bytes;
use provatia_qti::{AssessmentItem, Identifier};
use provatia_qti_package::{Limits, Package, PackageBuilder, ResourceType, package_path};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let item = AssessmentItem::read(r#"
        <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
            identifier="mars" title="Mars" time-dependent="false">
          <qti-item-body><p><img src="mars.svg" alt="Mars"/></p></qti-item-body>
        </qti-assessment-item>"#)?;
    let image = Bytes::from_static(br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#);
    let path = |name| package_path(name).expect("a package path");
    let mut builder = PackageBuilder::new(Identifier::from_static("planets"));
    builder
        .typed_file(path("mars.xml"), ResourceType::Item, item.to_xml().into())
        .typed_file(path("mars.svg"), ResourceType::WebContent, image);
    let archive = builder.build(Limits::default())?.write()?;

    let written = Package::read(&archive, Limits::default())?;
    assert_eq!(written.item("mars.xml"), Some(item));
    Ok(())
}
```

## Exports

| Export | Holds |
|---|---|
| `Package`, `PackagedTest`, `PackagedSection`, `PackagedItem`, `PackagedStimulus`, `PackagedTemplate`, `PackagedOutcomeDeclaration`, `DocumentSource`, `AssetReference` | A package read whole: its manifest, its QTI documents, each with the resource and the path it is read from and the references between them resolved, an item or a stimulus read again when it is asked for, and the files its resources declare (interpretation INT-078); `Package::write` writes it |
| `PackagedMetadata`, `PackagedLtiLink` | The external metadata of a package, with the resources it describes, and its LTI resource links |
| `PackageBuilder` | A package built from files, each a document or what one refers to, and from resources as a manifest declares them, with a manifest that declares each, its metadata and the package's, the QTI metadata that the document of an item states, and the dependencies between them |
| `included_files`, `resolve_inclusions` | The files the inclusions of a document name, and the document with its inclusions replaced by what they include among files given, as reading a package replaces them |
| `PackagedFile` | A file of a package, whose bytes are expanded when they are asked for |
| `reading_bytes` | The memory that reading a document takes at most, as `Limits` counts it, for documents read outside a package |
| `Limits` | The maximum size of one file and of the whole package, uncompressed, the maximum number of entries in the archive, and the maximum memory for the documents |
| `PackageError`, `Rejection`, `PackageFailure`, `InclusionFailure`, `MAX_REJECTIONS_REPORTED` | Why a package is rejected: its first problems, each naming the file it is in, and the count of the rest |
| `WriteError` | Why a package could not be written |
| `Manifest`, `ManifestIdentifier`, `Resource`, `ResourceIdentifier`, `ResourceType`, `ResourceFile`, `Variant`, `VariantIdentifier`, `MANIFEST`, `MAX_MANIFEST_NODES` | The manifest, the files of its resources, and the variants of its resources |
| `ManifestMetadata`, `PackageSchema`, `ResourceMetadata`, `FileMetadata`, `QtiMetadata`, `InteractionType`, `FeedbackType`, `ScoringMode`, `PortableCustomInteractionContext` | The metadata of the package, of each resource, and of each file: what the package holds and the QTI metadata of a resource, read into their fields, and other metadata, such as LOM, kept as written |
| `ModuleLocations`, `ModuleLocation`, `ModuleResolution` | The files of the package a module of an item's portable custom interactions is loaded from, each with the seconds to wait for it, and the resolution of the modules of an item kept outside a package among the files beside it, as reading a package resolves them |
| `PackagePath`, `package_path`, `resolve_href` | Package paths, and the resolution of a reference against one |

## How it works

```mermaid
flowchart LR
  archive["ZIP archive"] -- "unpack within Limits" --> files["Files"]
  files --> manifest["Manifest"]
  manifest --> inclusions["Inclusions replaced<br/>by what they include"]
  inclusions --> documents["QTI documents,<br/>read with provatia-qti"]
  documents -- "resolve references" --> package["Package"]
  builder["PackageBuilder:<br/>documents and files"] -- "read as written" --> package
  package -- "write" --> written["ZIP archive"]
  archive & files & manifest & inclusions & documents -. "every problem" .-> rejections["Rejections"]
```

Reading resolves these references, and rejects a package in which one resolves to nothing:

| Reference | Written in | Resolves to | Relative to |
|---|---|---|---|
| `href` of a resource or a file | The manifest | A file of the package; a resource without an `href` names its one file as its document, as interpretation INT-037 reads the content package schema | The root of the package, through the `xml:base` of the manifest, of `resources`, and of the resource |
| `href` of an item reference | A test or a section document | An item of the package, or an LTI resource link, as interpretation INT-038 reads its resource type | The document, or the fragment that holds it |
| `identifierref` of a variant | The manifest | A resource of the manifest | The identifiers of the manifest |
| `href` of a section reference | A test or a section document | A section document of the package | The document, or the fragment that holds it |
| `href` of a stimulus reference | An item | A stimulus of the package | The item |
| An asset reference, such as an image, a stylesheet, or each image candidate of a `srcset` | An item, a stimulus, a test, or a section document | A file of the package, never an absolute URL, so that the content holds every asset it loads | The document, or the fragment that holds it, as XInclude 1.0 resolves included content (section 4.5.5), through the `xml:base` of the elements that hold it |
| `template-location`, when `template` names none of the standard templates of interpretation INT-001 | An item | A response processing template of the package, read as interpretation INT-027 states | The item |
| A URL of another host that a stylesheet names, by `@import`, `url()`, or a string | A file whose name ends in `.css` | Nothing: it rejects the package. What the stylesheet names in the package is not looked for | None |
| A module of a portable custom interaction, through the interaction's own declarations or the module resolution files | An item | A file of the package, never an absolute URL, which counts as no location, since a module is code run in the candidate's browser | The root of the package, as interpretation INT-026 reads the Best Practices guide; a module several interactions of an item name takes the locations of the first of them whose locations name a file of the package |
| The engine settings, usage data, and metadata of an adaptive section | A test or a section document | A file of the package | The document, or the fragment that holds it |
| `href` of an `xi:include` | Any QTI document or fragment | A fragment of the package, or a file of the resource of the document | The file that holds it, through the `xml:base` of the `xi:include` and of the elements that hold it |

### Inclusions

An `xi:include` is replaced by what it includes before its document is read, since QTI reads included content as part of the document. What is included changes so that it stands where it is included:

| Of the included content | Becomes | So that |
|---|---|---|
| The position of each node | That of the `xi:include` in the document | A violation is located in the document that includes it |
| A reference to a file beside the fragment | One from the document to the same file | It resolves as every other reference of the document does |
| The `xsi:schemaLocation` of its root | Nothing, as interpretation INT-055 states | The document holds it on its own root alone |

### Limits

`Limits` bounds what a package expands to, whoever sends it:

| Bound | On |
|---|---|
| `Limits::entries` | The entries of the archive, counted before a record of any is kept |
| `Limits::file_bytes` | One file, and what one document includes |
| `Limits::package_bytes` | All files, with what reading expands again: what documents include, and the section documents each test includes |
| `Limits::document_memory_bytes` | The memory of what the package holds of its documents, with what reading the largest takes, counted from the text of each before it is parsed |
| 1,024 bytes | A path in the package, and a value a rejection quotes |
| `provatia_qti::xml::MAX_DEPTH` | The elements a document nests, its inclusions replaced, and the inclusions that lead to one another, through a file or an `xi:fallback` |
| `provatia_qti::xml::MAX_NODES`, 100,000 | The elements and attributes of a document, its inclusions replaced |
| `MAX_MANIFEST_NODES`, 1,000,000 | The elements and attributes of the manifest, which grow with the files it lists |
| `MAX_REJECTIONS_REPORTED` | The problems a rejection lists, which counts the others |

### Building and writing

| Written | As |
|---|---|
| The manifest | Its model, which keeps the metadata of the package, of each resource, and of each file as read |
| Any other file | Its bytes, so that a document keeps its `xi:include`s |
| A file several documents refer to | One resource, on which the resource of each document depends |
| A resource added whole | Its type, its files, and its metadata, with its identifier unless a resource before it has that identifier |

A built package is read from its files as an archive is, so that building rejects what reading would, such as a test without an item it refers to.

## Tests

`cargo test --package provatia-qti-package` runs the unit tests, the doc tests, this README's examples among them, and `tests/qti_package/`:

| Module | Checks |
|---|---|
| `package` | Reading the planets package and variations of it |
| `resources` | Response processing templates, outcome declarations, adaptive sections, external metadata, and LTI resource links |
| `inclusion` | Each inclusion resolved, in a package and among files given, and each that cannot be, located in its file |
| `modules` | The modules of portable custom interactions, and their resolution files |
| `manifest` | The metadata of the package and of a resource, item banks, and variants, written back as read, and every manifest written, validated against the content package manifest XSD with `xmllint`, which reads the schemas `conformance/fetch-sources.sh` fetches |
| `builder` | Building a package, written and read back equal, from documents written for one test, from resources added whole, and from the content of every package fixture |
| `fixtures` | Every package fixture of the conformance suite, read as it expects and written back equal |
| `archive` | The limits of an archive, and each archive that is unsafe: entries that leave the package, are links, share a name or data, are encrypted, or misstate their size |

`tests/memory.rs` counts the memory that reading and writing take with the allocator of its process: an archive of 178 kB whose documents would take gigabytes is rejected within the limit, no construct takes more than is counted for it, and writing a file of 50 MB holds no tenth of it.
