# qti/content-packages Specification

## Purpose

Reads and writes QTI 3 content packages: the manifest, the resources it declares, and their files.

## Requirements

### Requirement: Read content packages
The library SHALL read a QTI 3 content package: a ZIP archive whose `imsmanifest.xml` declares item, test, section, and stimulus resources, the further QTI resources of "Included fragments", "Response processing templates in the package", and "Outcome declaration resources", their files, and the dependencies between them. It SHALL refuse a package of QTI 1 or 2 by naming the version that the package declares.

#### Scenario: Test package
- **WHEN** a package containing one test, the items it references, a shared stimulus, and images is read
- **THEN** the library yields the test, each item, the stimulus, and each asset, with every reference between them resolved

#### Scenario: Item-only package
- **WHEN** a package containing items and no test is read
- **THEN** the library yields each item and its assets

#### Scenario: Package of QTI 2.1
- **WHEN** a package is read whose manifest is of the namespace `http://www.imsglobal.org/xsd/imscp_v1p1` and declares a resource of the type `imsqti_item_xmlv2p1`
- **THEN** the library refuses it, and says that it is QTI 2.1 and has to be converted to QTI 3

### Requirement: Files of the package
A package SHALL hold the files its resources declare and its manifest; an archive entry no resource declares lies outside the package and counts only against "Archive limits" and "Limit on all files". The library SHALL reject a resource whose `href` names a file no resource declares, naming the resource and the file.

#### Scenario: File no resource declares
- **WHEN** a valid package also holds `__MACOSX/._item.xml`, which no resource declares
- **THEN** the library yields the package without that file, which it neither resolves a reference to nor writes back (interpretation INT-078)

#### Scenario: Resource href naming an undeclared file
- **WHEN** a package's item resource has the `href` `items/mars.xml` and declares only `items/phobos.xml`, and the archive holds both files
- **THEN** the library rejects the package, stating that the resource's `href` names `items/mars.xml`, which no resource declares as a file

### Requirement: Manifest at the root
The library SHALL reject an archive that holds no `imsmanifest.xml` at its root, and SHALL name the one nearest the root when a directory holds one: whoever made the archive took the directory in place of what it holds.

#### Scenario: Directory archived in place of its content
- **WHEN** an archive holds `planets/imsmanifest.xml` and `planets/2025/imsmanifest.xml`, and no `imsmanifest.xml` at its root
- **THEN** the library rejects the archive, naming `planets/imsmanifest.xml`

### Requirement: One resource for each document
The library SHALL reject a package in which two resources name one file as their document, whether a QTI document or external metadata, naming the file and both resources: which of the two a reference to the file means, and whose metadata and variants are the document's, is not known. A file of another kind, such as an image, MAY be named by several.

#### Scenario: Document that two resources name
- **WHEN** two item resources of a package name the document `mars.xml`, and so for two section, test, or stimulus resources
- **THEN** the library rejects the package, naming `mars.xml` and both resources

### Requirement: Complete diagnostics
The library SHALL reject a package that has a manifest error, a missing declared file, an unresolved reference, or an invalid QTI document, and SHALL report every problem found, each once and with the path of its file, a violation in a document counting as one problem. It SHALL report at most as many problems as `specs/qti/content-model` "Located diagnostics" reports violations for one document, and the number of the others.

#### Scenario: Missing file and invalid item
- **WHEN** a package declares an image that is absent from the archive and contains one invalid item
- **THEN** the library rejects the package and reports both problems with their file paths

#### Scenario: Encrypted entry
- **WHEN** the image `images/mars.png` of a package is encrypted
- **THEN** the library rejects the package, naming `images/mars.png`

#### Scenario: Broken file that many items include
- **WHEN** 120 items of a package include one fragment that is not well-formed, and another item shows an absent image twice
- **THEN** the library rejects the package and reports two problems, that of the fragment and that of the image

#### Scenario: More than a hundred problems
- **WHEN** a package with 150 items that each hold one violation is read
- **THEN** the library rejects the package, reports the first 100 problems with their file paths, and states that 50 more were found

### Requirement: References that find nothing
Where the archive holds what a reference or a resource names in vain, the library SHALL say so: the file that no resource declares, with the type of the resource that a document lacks, or the file whose path differs in case alone. It SHALL reject in the manifest a resource whose document is a QTI 3 document of another type, naming both types.

#### Scenario: Item that the manifest does not declare
- **WHEN** a test names the item `one.xml`, which the archive holds, and which the manifest declares by no resource, or as `webcontent`
- **THEN** the library rejects the package, saying that the archive holds `one.xml`, and that the manifest declares no resource of the type `imsqti_item_xmlv3p0` for it

#### Scenario: Picture named in another case
- **WHEN** an item shows `Images/Map.PNG`, and the archive holds `images/map.png`
- **THEN** the library rejects the package, naming `images/map.png`

#### Scenario: Item declared as a test
- **WHEN** the document of a resource of the type `imsqti_test_xmlv3p0` is an item
- **THEN** the library rejects the package, naming in `imsmanifest.xml` the resource, its type, and the type `imsqti_item_xmlv3p0`

### Requirement: Values quoted in a rejection
The library SHALL cut a value of the package that a problem quotes, such as an `href`, a URL, a token, or an entry's name, to its first 1,024 bytes, the longest path in a package, and mark it `…`, so that a report stays small whatever the package holds.

#### Scenario: Value longer than a path
- **WHEN** an item's body holds an `img` whose `src` is a `data:` URL of 100,000 bytes
- **THEN** the library rejects the package, quoting the first 1,024 bytes of the URL followed by `…`

### Requirement: Assets are files of the package
The library SHALL reject a package in which a document refers to an asset by what a browser reads as an absolute URL, naming the document and the URL: every asset is a file of the package, so that content stays whole when another site changes or disappears and no third party learns which candidates load it. "Module locations are files of the package" applies this to modules.

#### Scenario: Image at an absolute URL
- **WHEN** an item's body holds `<img src="http://farm3.static.flickr.com/mars.jpg" alt="Mars"/>`
- **THEN** the library rejects the package, naming the item and `http://farm3.static.flickr.com/mars.jpg`

#### Scenario: Asset at another host, wherever content names it
- **WHEN** a document names a file at `https://other.example/mars`, `//other.example/mars`, `\\other.example\mars`, or, with a tab in it, `/&#9;/other.example/mars` in an attribute or an element by which content loads one: in HTML, in the SSML `audio` and `lexicon`, in the MathML `math` and `mglyph`, in a catalog card, or, in content kept as written, in HTML or SVG of any namespace
- **THEN** the library rejects the package, naming the document and the reference

#### Scenario: Style that content kept as written holds
- **WHEN** a custom interaction holds `<div style="background: url(https://other.example/mars)"/>`
- **THEN** the library rejects the package, naming the document and `https://other.example/mars`, by the rules of "Stylesheets load files of the package"

### Requirement: Stylesheets load files of the package
The library SHALL reject a package in which a file whose name ends in `.css` names a URL of another host, by `url()`, `@import`, or a string a function of CSS may load from, naming the file and the URL, for the reasons of "Assets are files of the package". A `data:` URL counts as one, since a browser may take it for a stylesheet that imports from there, unless its media type is an image's or a font's, or it has none and is plain text. The URL of an `@namespace`, which names no file, does not.

#### Scenario: Stylesheet that loads from another host
- **WHEN** a package's stylesheet `item.css` holds `@import "https://fonts.other.example/css";` and a rule whose background is `url(//other.example/mars.png)`
- **THEN** the library rejects the package, naming `item.css` and each of the two URLs

#### Scenario: Stylesheet that marks links to other sites
- **WHEN** a package's stylesheet `item.css` holds a rule for `a[href^="https://"]`, and one whose `content` is `" //other.example"`
- **THEN** the library yields the package, since neither loads anything

#### Scenario: Stylesheet written in the URL of an import
- **WHEN** a package's stylesheet `item.css` holds `@import "data:text/css,@import%20'https://other.example/mars.css';";`
- **THEN** the library rejects the package, naming `item.css` and the `data:` URL

### Requirement: Parts of images in stylesheets
The library SHALL reject a package in which a stylesheet names a part of a file, as `halo.svg#soft` does, for a filter, a mask, a shape, or a property of the author's own, naming the stylesheet and the URL. Firefox opens the file there as a document, whose stylesheets may import one from another host. A background or a list shows it as an image, which loads nothing.

#### Scenario: Stylesheet that names a part of an image
- **WHEN** a package's stylesheet `item.css` holds a rule whose filter is `url(halo.svg#soft)` and whose background is `url(planets.svg#mars)`
- **THEN** the library rejects the package, naming `item.css` and `halo.svg#soft` alone

### Requirement: Stylesheets are UTF-8
The library SHALL reject a stylesheet whose `@charset` names an encoding other than UTF-8, in which a browser may read a URL where the library sees none.

#### Scenario: Stylesheet in another encoding
- **WHEN** a package's stylesheet `item.css` begins with `@charset "iso-2022-jp";`
- **THEN** the library rejects the package, naming `item.css` and `iso-2022-jp`

### Requirement: Size of a stylesheet
The library SHALL reject a stylesheet of more than 2 MiB, naming it, before it expands it, since reading one takes up to ten times its size of memory. One that large holds fonts or pictures in its URLs, which belong in files of their own.

#### Scenario: Stylesheet one byte too long
- **WHEN** a package's stylesheet has 2,097,152 bytes, and that of another 2,097,153
- **THEN** the library yields the first package, and rejects the second, naming the stylesheet

### Requirement: Documents are UTF-8
The library SHALL reject a package whose manifest, a QTI document, a file that a document includes, or a module resolution file is not UTF-8, or whose XML declaration names another encoding, in which another system reads other characters, naming the file. It SHALL leave out the byte order mark with which some editors begin such a file.

#### Scenario: Document in another encoding
- **WHEN** an item of a package is written in UTF-16
- **THEN** the library rejects the package, naming the item

#### Scenario: Document that declares another encoding
- **WHEN** an item of a package is written in UTF-8 and begins with `<?xml version="1.0" encoding="ISO-8859-1"?>`
- **THEN** the library rejects the package, naming the item and `ISO-8859-1`

#### Scenario: Files that begin with a byte order mark
- **WHEN** the manifest, an item, a text it includes, and the module resolution file of its modules each begin with a byte order mark
- **THEN** the library yields the item with the text, which holds no mark, and with the location of each module

### Requirement: Playlists are rejected
The library SHALL reject a package that holds a playlist, a file whose name ends in `.m3u8` or `.m3u`, or one of any name that begins with `#EXTM3U`, as HTTP Live Streaming writes one: Firefox plays none, so that some candidates would miss the sound or the film, and a playlist may name media at another host.

#### Scenario: Playlist named as a film
- **WHEN** a package's file `mars.mp4` begins with `#EXTM3U`, or a file is named `mars.m3u8`
- **THEN** the library rejects the package, naming the file

### Requirement: Base of the references in content
The library SHALL resolve each reference that content holds to a file through the `xml:base` of the elements that hold it, as XML Base does, and SHALL reject the package, naming the document and the reference, when an `xml:base` names no directory of the package.

#### Scenario: Image under another base
- **WHEN** the item `items/mars.xml` holds `<img src="mars.svg" alt="Mars"/>` inside `<div xml:base="../images/">`
- **THEN** the library resolves the image to `images/mars.svg`

#### Scenario: Reference to no directory of the package
- **WHEN** an item holds `<img src="mars.png" alt="Mars"/>` inside `<div xml:base="https://example.org/">`
- **THEN** the library rejects the package, naming the item and `mars.png`

### Requirement: Unsafe archives are rejected
The library SHALL reject an archive containing an entry whose path escapes the archive root, a symbolic link, two entries of one name, of which a ZIP reader may take either, or two entries that share data, each of which would expand it again. Reading a package SHALL write no file.

#### Scenario: Path traversal entry
- **WHEN** an archive contains an entry named `../../etc/passwd`
- **THEN** the library rejects the archive and no file is written

#### Scenario: Symbolic link
- **WHEN** an archive contains an entry that is a symbolic link
- **THEN** the library rejects the archive

#### Scenario: Two entries of one name
- **WHEN** an archive contains two entries named `styles/planets.css`
- **THEN** the library rejects the archive

#### Scenario: Two entries that share data
- **WHEN** the headers of an archive give the entries `images/mars.png` and `images/phobos.png` the same data
- **THEN** the library rejects the archive

#### Scenario: Package read without writing
- **WHEN** a valid package of one test, three items, and two images is read
- **THEN** the library yields its content and no file is created or changed

### Requirement: Entry names a file system may refuse
The library SHALL reject an archive containing an entry whose name a file system may refuse, with a failure that says so: one that holds a `:`, a `\`, an ASCII control character, a C0 control or DEL, or U+FFFE or U+FFFF, which XML has none of, so no manifest could name the file; or one longer than 1,024 bytes, as written or in Unicode Normalization Form C, the longest path macOS takes. An `href` SHALL resolve to no such path. A rejection writes each such character but `:` and `\` as `\u{..}`.

#### Scenario: Entry name with a colon or a backslash
- **WHEN** an archive contains an entry named `images/ratio 1:2.png`, or `images\mars.png`, where ZIP separates directories by `/`
- **THEN** the library rejects the archive, stating that the entry's name holds a colon, a backslash, a control character, U+FFFE, or U+FFFF

#### Scenario: Entry name with a control character
- **WHEN** an archive contains an entry whose name holds a line feed
- **THEN** the library rejects the archive, naming the entry with the line feed escaped as `\u{a}`

#### Scenario: Entry name with a character that XML has none of
- **WHEN** an archive contains an entry whose name holds U+FFFF
- **THEN** the library rejects the archive, naming the entry with the character escaped as `\u{ffff}`

#### Scenario: Entry name of more than 1,024 bytes
- **WHEN** an archive contains an entry whose name is 1,025 bytes long
- **THEN** the library rejects the archive, naming the entry

### Requirement: Entry names compared in Normalization Form C
The library SHALL compare an archive entry's name and the package path an `href` resolves to after Unicode Normalization Form C (Unicode Standard Annex #15), so that a name spelled with combining characters names the same file as its composed spelling. Two entries whose names are equal in that form have the same path. Two whose names differ in case alone SHALL be two files, though a file system may take them for one where the archive is unpacked.

#### Scenario: Entry named in another normalization form
- **WHEN** an archive holds the entry `images/pe\u{301}tanque.png`, its `e` followed by a combining acute accent, and an item refers to it as `../images/p\u{e9}tanque.png`, with the precomposed `é`
- **THEN** the library reads the package and resolves the reference to that entry

#### Scenario: Entries whose names differ in case
- **WHEN** an archive holds `images/Mars.png` and `images/mars.png`, and an item shows both
- **THEN** the library yields both files, and resolves each reference to its own

### Requirement: Archive limits
The library SHALL reject an archive that exceeds a limit its caller sets, stopping at the first entry or byte past a limit. These limits and their defaults are:

| Limit | Default |
|---|---|
| Entries, those of an archive stored in it uncompressed counted | 65,535, the most a ZIP archive holds without the ZIP64 extension |
| One file, uncompressed | 100 MB, more than 8 minutes of video encoded at the 1.6 Mbit/s the reference device of `specs/player/performance` downloads |

#### Scenario: Too many entries
- **WHEN** an archive of 65,536 entries is read with the default limits
- **THEN** the library rejects the archive

#### Scenario: Decompression bomb
- **WHEN** an archive is read with a limit of 5,000 bytes for one file and holds a file that expands to 10,000 bytes
- **THEN** the library stops reading and rejects the archive

### Requirement: Limit on all files
The library SHALL reject an archive whose files, uncompressed, exceed a limit its caller sets on all files, 500 MB by default, five files at the one-file limit, stopping at the first byte past it. An entry that expands and then proves unreadable counts as far as it expanded.

#### Scenario: Package expanding beyond its limit
- **WHEN** an archive is read with a limit of 10,000 bytes for a package and holds three files that expand to 4,000 bytes each
- **THEN** the library stops reading and rejects the archive

#### Scenario: Entries of a wrong checksum expanding beyond the limit
- **WHEN** an archive is read with a limit of 10,000 bytes for a package and holds four files that expand to 4,000 bytes each and do not match their checksums
- **THEN** the library names the first two as unreadable, and stops reading at the third

### Requirement: Files expanded again
What reading a package expands again SHALL count again, with the files its resources declare, against the limit on all files: each file an inclusion names, and a section document, with what it includes, for each test that includes it.

#### Scenario: Section document that several tests include
- **WHEN** two tests of a package include the section document `moons.xml`, which includes a fragment, and the package is read with a limit on all files of one byte less than its files, the fragment, and twice both
- **THEN** the library rejects the package, naming the second test

### Requirement: Size of a manifest
The library SHALL reject a manifest of more than 1,000,000 elements and attributes, ten times what `specs/qti/content-model` "Size of a document" allows a document, since a manifest grows with the files of the package: the largest of the `qti-examples` corpus has 624, for 89 resources.

#### Scenario: Manifest larger than a document may be
- **WHEN** a manifest holds 110,000 elements, and another 1,000,001
- **THEN** the library reads the first, and rejects the second with a located diagnostic

### Requirement: Memory for the documents
The library SHALL reject an archive whose documents exceed a limit its caller sets on the memory for them, 1 GB by default, twice what a manifest at its limit takes, stopping at the first byte past it. That memory is what the package holds of every document read, with what reading the largest takes, counted at no less than they take: from the length of a document before it is expanded, its text before it is parsed, and the path of each file its references name before the next is resolved.

#### Scenario: Documents beyond the memory
- **WHEN** an archive of 178 kB that holds ten items of 900,000 empty paragraphs each is read with a limit of 256 MiB of memory for its documents
- **THEN** the library rejects the archive, naming the limit and the first item, and takes less memory than the limit

#### Scenario: Document longer than the memory
- **WHEN** an item, a text that an item includes, a module resolution file, or the manifest holds 25 MB of spaces, and the archive is read with a limit of 20 MB of memory for its documents
- **THEN** the library rejects the archive, naming the item or the file, and takes less memory than the limit

#### Scenario: Items with long names
- **WHEN** an archive of eight items, each of which declares 250 variables whose names have 1,000 characters, is read with a limit on the memory for its documents of what reading them takes
- **THEN** the library rejects the archive, since each name counts at no less than it takes

#### Scenario: Elements with attributes, and a long value
- **WHEN** an archive whose documents hold elements each with a `role`, with one attribute, or with 65, or a value of 200,000 characters, is read with a limit on the memory for its documents of what reading it takes
- **THEN** the library rejects the archive, since elements, attributes, and characters count at no less than they take

#### Scenario: References at a long path
- **WHEN** an archive whose documents stand at paths of 1,006 bytes, and name one of them as an image 5,000 times in five items, or 1,000 times as a stimulus, an item, or a section, is read with a limit on the memory for its documents of what reading them takes
- **THEN** the library rejects the archive, since the path of the file that each reference names counts

#### Scenario: Patterns of many parts
- **WHEN** an item whose text entry interactions have four patterns of 10,000 characters, one of 5,000 classes, one of a class of 4,999 others, one of a class of 9,998 letters, and one of 10,001 branches, is read with a limit on the memory for its documents of what reading it takes
- **THEN** the library rejects the archive, since the item counts at no less than it takes

#### Scenario: Manifest and documents that do not fit together
- **WHEN** a package is built whose manifest fits within the limit on the memory for its documents, and whose documents do, but not both
- **THEN** the library refuses it, having taken no more memory than the limit

### Requirement: Items yielded when asked for
The library SHALL hold no item and no stimulus whole: it yields each when it is asked for, so that the items of a package need not fit in memory together. It SHALL hold each file as the archive does, compressed or not, and a copy only of one less than half as long as its compressed form.

#### Scenario: Image that compressing made no smaller
- **WHEN** an archive that holds an image of 1 MB, compressed to no fewer bytes, is read
- **THEN** reading takes less than 100 kB of memory beside the archive

#### Scenario: Bank of 5,000 items
- **WHEN** a package of 5,000 items of 110 elements and attributes each, the mean of the `qti-examples` corpus, and of a test that refers to each is read with a limit of 256 MiB of memory for its documents
- **THEN** the library yields the package

### Requirement: Portable custom interaction modules
The library SHALL read and write the module files of portable custom interactions and the module resolution files an item's `primary-configuration` and `secondary-configuration` name, by default `modules/module_resolution.js` and `modules/fallback_module_resolution.js` (`InteractionModulesDType`). It SHALL reject an item that names a module which neither a resolution file nor its `qti-interaction-module` declarations resolve to a file of the package, naming the first two of its locations.

#### Scenario: Package with a portable custom interaction
- **WHEN** a package contains an item with a portable custom interaction, its module file, and a module resolution file
- **THEN** the library yields the item, the module file, and the resolved primary and fallback location of each module the item names

#### Scenario: Resolution file at another path
- **WHEN** an item's `qti-interaction-modules` declares `primary-configuration="config/primary.js"`, and the package holds that file, which resolves the module `graph`, and no file at `modules/module_resolution.js`
- **THEN** the library yields the location `config/primary.js` gives for `graph`

#### Scenario: Module declared by the item
- **WHEN** an item declares `<qti-interaction-module id="graph" primary-path="modules/graph.js"/>`, the package holds `modules/graph.js`, and no resolution file names `graph`
- **THEN** the library yields `modules/graph.js` as the primary location of `graph`

#### Scenario: Unresolved module
- **WHEN** an item names the module `graph`, which the package's resolution file locates at `modules/graph`, and the package lacks `modules/graph.js`
- **THEN** the library rejects the package, naming the item, `graph`, and `modules/graph.js`

#### Scenario: Module that two interactions declare
- **WHEN** two interactions of an item declare the module `graph`, the first at `modules/absent.js`, which the package lacks, the second at `modules/graph.js`, which it holds
- **THEN** the library yields `modules/graph.js` as the location of `graph`

### Requirement: Module locations are files of the package
The library SHALL count as absent a module location that an item's `primary-path` or `fallback-path`, or a module resolution file, writes as an absolute URL, `//host` references included, so that the module loads from its other location: a module is code run in the candidate's browser, and is a file of the package for the reasons of "Assets are files of the package".

#### Scenario: Module at an absolute URL with a fallback in the package
- **WHEN** an item declares `<qti-interaction-module id="graph" primary-path="https://cdn.example/graph.js" fallback-path="modules/graph.js"/>` and the package holds `modules/graph.js`
- **THEN** the library yields `modules/graph.js` as the fallback location of `graph` and no primary location

#### Scenario: Module only at an absolute URL
- **WHEN** an item names the module `graph`, which the package's `modules/module_resolution.js` locates at `//cdn.example/modules/graph`, and nothing else locates
- **THEN** the library rejects the package, naming the item, `graph`, and `//cdn.example/modules/graph`

### Requirement: Adaptive section resources
The library SHALL read and write the engine settings, usage data, and metadata files an adaptive section references as resources of the package.

#### Scenario: Adaptive section settings
- **WHEN** a package contains a test whose section references an adaptive settings file
- **THEN** the library yields that file with the section's reference to it resolved

#### Scenario: Adaptive section usage data and metadata
- **WHEN** a package contains a test whose section's `qti-adaptive-selection` holds a `qti-usagedata-ref` to `cat/usage.xml` and a `qti-metadata-ref` to `cat/metadata.xml`
- **THEN** the library yields both files with the section's references to them resolved

### Requirement: Included fragments
The library SHALL resolve each `xi:include` of a packaged QTI document as XInclude 1.0 does, but for the language of what it includes, to the file its `href` names relative to the document, declared in a resource of type `imsqti_fragment_xmlv3p0` or in the including resource. The file's root element, or with `parse="text"` its text, or else the `xi:fallback` when the file is absent, SHALL replace the `xi:include` before validation. Writing SHALL keep each `xi:include` and its file as read.

#### Scenario: Item body fragment
- **WHEN** an item's body holds `<xi:include href="rtest01-fragment.xml" parse="xml"/>` and the package holds that file, whose root is a `div` holding a hottext interaction
- **THEN** the library yields the item with the `div` and its interaction in the place of the `xi:include`

#### Scenario: Text fragment
- **WHEN** a `p` of an item's body holds `<xi:include href="name.txt" parse="text"/>` and the package holds `name.txt` with the text `Ada Lovelace`
- **THEN** the library yields the item with `Ada Lovelace` in that `p`

#### Scenario: Fallback content
- **WHEN** an item holds `<xi:include href="missing.xml"><xi:fallback><p>No passage</p></xi:fallback></xi:include>` and the package holds no `missing.xml`
- **THEN** the library yields the item with `<p>No passage</p>` in the place of the `xi:include`

#### Scenario: Fragment that states no language
- **WHEN** a `div` of `xml:lang="fr"` includes a fragment without an `xml:lang`, to which XInclude 1.0, section 4.5.6, gives an empty one
- **THEN** the library yields the fragment without one, so that its language is that of the `div`

### Requirement: Unresolvable inclusions
The library SHALL reject a package holding an `xi:include` whose file is absent and that has no `xi:fallback`, one carrying an `xpointer`, and one that includes itself through a chain of inclusions. Each rejection gives the including file's path and the line and column of the `xi:include`.

#### Scenario: Fragment absent from the package
- **WHEN** an item holds `<xi:include href="missing.xml"/>` with no `xi:fallback` and the package holds no `missing.xml`
- **THEN** the library rejects the package, giving the item's path and the line and column of the `xi:include`

#### Scenario: Pointer into a fragment
- **WHEN** an item holds `<xi:include href="passages.xml" xpointer="p2"/>`
- **THEN** the library rejects the package, giving the item's path and the line and column of the `xi:include`

#### Scenario: Fragment that includes itself
- **WHEN** the fragment `a.xml` holds `<xi:include href="b.xml"/>`, the fragment `b.xml` holds `<xi:include href="a.xml"/>`, and an item includes `a.xml`
- **THEN** the library rejects the package, giving the path of the fragment whose `xi:include` closes the chain

#### Scenario: Fragment written back
- **WHEN** a package whose item includes `rtest01-fragment.xml` is read and then written
- **THEN** the written item holds the same `xi:include` and the written package holds `rtest01-fragment.xml` unchanged

### Requirement: Inclusions beyond the reader limits
The library SHALL reject a package holding an `xi:include` whose inclusions nest deeper than the reader's depth limit of "Reader limits" in `specs/qti/content-model`, each file included as XML and each `xi:fallback` counted, and one by which the document passes the limit of `specs/qti/content-model` "Size of a document". Each rejection gives the including file's path and the line and column of the `xi:include`.

#### Scenario: Chain of inclusions deeper than the depth limit
- **WHEN** an item includes `f0.xml`, and each fragment `fK.xml` of 150 is the single element `<xi:include href="fK+1.xml"/>`
- **THEN** the library rejects the package, giving the item's path and the line and column of its `xi:include`

#### Scenario: Fallbacks nested through fragments
- **WHEN** an item includes `f0.xml`, and each of the fragments `f0.xml` to `f3.xml` includes the next inside 40 nested `xi:fallback`s, each of an inclusion whose file is absent
- **THEN** the library rejects the package, giving the item's path and the line and column of its `xi:include`

#### Scenario: Inclusions that pass the reader's limit of elements
- **WHEN** an item includes a fragment of 50,000 elements three times
- **THEN** the library rejects the package, giving the item's path and the line and column of the second `xi:include`, and includes nothing more

#### Scenario: Inclusions that reach the reader's limit of elements
- **WHEN** an item includes a fragment with which it holds exactly 100,000 elements and attributes
- **THEN** the library reads the package

### Requirement: XInclude fatal errors
The library SHALL reject a package holding a fatal error of XInclude 1.0: an `xi:include` whose `parse` is neither `xml` nor `text`, or that includes as XML without an `href` (section 3.1) or with an empty one (4.2.7), or that holds two `xi:fallback`s or another element of the XInclude namespace (3.1); an `xi:fallback` outside an `xi:include` (3.2); or text included that holds a character XML does not allow (4.3). It SHALL give the location "Unresolvable inclusions" gives.

#### Scenario: Second fallback
- **WHEN** an item holds `<xi:include href="missing.xml"><xi:fallback><p>A</p></xi:fallback><xi:fallback><p>B</p></xi:fallback></xi:include>`
- **THEN** the library rejects the package, giving the item's path and the line and column of the `xi:include`

#### Scenario: Text that XML does not allow
- **WHEN** an item holds `<xi:include href="name.txt" parse="text"/>` and `name.txt` holds the character U+0000
- **THEN** the library rejects the package, giving the item's path and the line and column of the `xi:include`, and the character

### Requirement: Response processing templates in the package
The library SHALL read a resource of type `imsqti_rptemplate_xmlv3p0` or `imsqti_resprocessing_xmlv3p0` as a `qti-response-processing` document, as the `qti-examples` package `maxfiles` holds them.

#### Scenario: Template supplied by the package
- **WHEN** an item's `qti-response-processing` declares `template="https://example.org/rptemplates/half_credit.xml"` and `template-location="../rptemplates/half_credit.xml"`, and the package holds that file as a resource of type `imsqti_rptemplate_xmlv3p0`
- **THEN** the library yields the item with the template's response rules resolved

### Requirement: Location of an item's template
When an item takes its rules from a template (`specs/qti/item-processing` "Whether an item takes its rules from a template") that entry INT-001 of the interpretation record does not identify, the library SHALL resolve its `template-location`, relative to the item, to a template document of the package, and SHALL reject the package, naming the item, when there is none.

#### Scenario: Template the package lacks
- **WHEN** an item's `qti-response-processing` declares `template="https://example.org/rptemplates/half_credit.xml"` and no `template-location`
- **THEN** the library rejects the package, naming the item and the template

#### Scenario: Item with rules of its own that names a template the package lacks
- **WHEN** an item's `qti-response-processing` holds a rule and declares `template="https://example.org/rptemplates/half_credit.xml"` and no `template-location`
- **THEN** the library yields the item with its own rule

#### Scenario: Standard template with a location
- **WHEN** an item declares `template="https://www.imsglobal.org/question/qti_v3p0/rptemplates/match_correct.xml"` and `template-location="../rptemplates/match_correct.xml"`
- **THEN** the library yields the item as one using the standard `match_correct` template

### Requirement: Outcome declaration resources
The library SHALL read a resource of type `imsqti_outcomes_xmlv3p0` as a document whose root is `qti-outcome-declaration`, a root element the QTI 3.0.1 XSD declares, as in the `qti-examples` package `CASEWithOutcome`, with the metadata of the resource, and SHALL write both back when it writes the package.

#### Scenario: Outcome declaration with curriculum metadata
- **WHEN** a package declares the resource `Outcome_01` of type `imsqti_outcomes_xmlv3p0` whose file `testoutcome01.xml` declares the outcome `SCORE`, with curriculum standards metadata, and the package is read and then written
- **THEN** the library yields `SCORE` from `testoutcome01.xml`, and the written manifest declares `Outcome_01` with the same type, file, and metadata

### Requirement: Versions of a manifest
The library SHALL read a manifest whose `schemaversion` is `3.0.0`, the one value the content package schema admits, or `3.0.1`, the version of QTI that 1EdTech's own examples name there (interpretation INT-092), SHALL reject any other value with a located diagnostic, and SHALL write `3.0.0`.

#### Scenario: Manifest of the version QTI 3.0.1
- **WHEN** the manifests of the `qti-examples` packages `QTI3_BPIG_Examples` and `QTI3_BeginnersGuide_Examples`, whose `schemaversion` is `3.0.1`, are read
- **THEN** the library yields their resources, and a package read with that version is written with a manifest that validates against the content package schema

### Requirement: Attributes of a manifest
The library SHALL reject, with a located diagnostic, an attribute that the content package schema, its extension, and the QTI metadata schema do not declare on an element of theirs that it reads: they admit no other, and the manifest it writes would lack it. It SHALL read `xsi:schemaLocation` on `manifest`, which addresses a validator, and write its own in its place.

#### Scenario: Attribute no schema of the manifest declares
- **WHEN** a manifest's `manifest` element carries `xsi:schemaLocation` and `version`, a resource's `imsqti:composite` carries `foo`, and its `file` carries `xsi:schemaLocation`
- **THEN** the library rejects the manifest, locating `version`, `foo`, and the `xsi:schemaLocation` of the `file`

### Requirement: Element of a manifest out of place
Of the elements in one element of a manifest, the library SHALL report as out of place the fewest without which the others stand in the order of their schema, each once, and SHALL NOT report as lacking what stands there out of order, as `specs/qti/content-model` "Violation reported alone" has it of a document.

#### Scenario: Metadata between the files of a resource
- **WHEN** the `metadata` of a resource stands after the first of its three files
- **THEN** the library rejects the manifest and reports the `metadata` alone

#### Scenario: Foreign element before the metadata of a manifest
- **WHEN** a `title`, which the content package schema does not declare, stands before the `metadata` of a manifest
- **THEN** the library rejects the manifest and reports the `title` alone

#### Scenario: Last element of the QTI metadata first
- **WHEN** the `toolVendor` of a resource's QTI metadata stands before its `itemTemplate`, `timeDependent`, and `composite`
- **THEN** the library rejects the manifest and reports the `toolVendor` alone

### Requirement: Manifest metadata is preserved
The library SHALL retain each resource's QTI metadata, and the curriculum standards and LOM metadata the content package schema admits in the manifest and in each resource uninterpreted, and SHALL write both back when it writes the package.

#### Scenario: QTI metadata round trip
- **WHEN** a package whose item resource declares QTI metadata with interaction type and scoring mode is read and then written
- **THEN** the written manifest declares the same QTI metadata for that resource

#### Scenario: Uninterpreted metadata
- **WHEN** a package whose manifest carries LOM metadata is read and then written
- **THEN** the written manifest carries the same LOM metadata

### Requirement: Item banks
The library SHALL read and write back an item bank, the elective feature P-3 of the QTI 3 Conformance Certification Guide, Appendix A.7: a package whose manifest metadata names the schema `QTI Item Bank`.

#### Scenario: Item bank
- **WHEN** a package whose manifest metadata declares the schema `QTI Item Bank` and that holds items and no test is read and then written
- **THEN** the library yields each item and the schema `QTI Item Bank`, and the written manifest declares the same schema

### Requirement: External metadata
The library SHALL read and write back external metadata, the elective feature P-9: a resource of type `resourcemetadata/xml` or `resourceextmetadata/xml`, which describes each resource that depends on it, and SHALL yield, for each, the resources it describes.

#### Scenario: External metadata
- **WHEN** a package whose item resource depends on a resource of type `resourcemetadata/xml`, whose file holds LOM metadata with QTI metadata, is read and then written
- **THEN** the library yields that metadata as describing the item, with its QTI metadata read, and the written package declares the resource and holds its file unchanged

### Requirement: LTI resource links
The library SHALL reject a package with an LTI resource link, the elective feature P-10, naming the resource: a tool of another party shows what the link stands for in the place of an item, and gives its score. A link is a resource of type `imsbasiclti_xmlv1p3`, or of `imslti_xmlv1p1` or `imsltia_xmlv1p0`, by which the guide's table and 1EdTech's examples name it.

#### Scenario: LTI resource link
- **WHEN** a manifest declares the resource `europa` of the type `imsbasiclti_xmlv1p3`, `imslti_xmlv1p1`, or `imsltia_xmlv1p0`
- **THEN** the library rejects the package, naming `europa`, and says to take it out with each reference to it

### Requirement: Variants
The library SHALL read and write back variants, the elective feature P-12: each `cpx:variant` of a resource, which names an alternative resource and, in its metadata, the conditions of its use.

#### Scenario: Variant
- **WHEN** an item resource declares a `cpx:variant` whose `identifierref` names another item resource and whose metadata states `es` as the language of adaptation, and the package is read and then written
- **THEN** the library yields the variant with its metadata, and the written manifest declares the same variant

#### Scenario: Variant of no resource
- **WHEN** a `cpx:variant`'s `identifierref` names no resource of the manifest
- **THEN** the library rejects the package, naming the variant

### Requirement: Write content packages
The library SHALL write a content package for a set of items, or for a test with every item, section, stimulus, and asset it references, with a manifest that declares each resource, its files, and its dependencies. It SHALL write only a package it would read within the limits its caller sets, and SHALL refuse a file given with a resource that does not declare it, naming the file.

#### Scenario: Written and read again
- **WHEN** a test is written as a package and that package is read
- **THEN** the content read is equal to the content written

#### Scenario: File name that a URI cannot hold
- **WHEN** a package whose resource declares the file `images/map [1].png` is written
- **THEN** the manifest names it `images/map%20%5B1%5D.png`, and validates against the content packaging XSD

#### Scenario: Shared asset
- **WHEN** two items written in one package reference the same image
- **THEN** the package contains the image once and both resources declare it

#### Scenario: Written within the caller's limits
- **WHEN** a package holding an image of 5,000 bytes is written with a limit of 4,999 bytes for one file
- **THEN** the library refuses it, naming the image

#### Scenario: File its resource does not declare
- **WHEN** a resource that declares `images/mars.svg` is given with the files `images/mars.svg` and `images/mras.svg`
- **THEN** the library refuses to write the package, naming `images/mras.svg`

### Requirement: Resources written as declared
The library SHALL write a resource given as a manifest declared it with its type, files, and metadata, with its identifier unless the manifest or an earlier resource has it, and with each dependency and variant that names a resource of the package. It SHALL leave out the others, so that a part of a package can be written as one.

#### Scenario: Part of a package
- **WHEN** a resource that depends on `glossary` and `notes` is written in a package that holds the resource `notes` alone beside it
- **THEN** the manifest declares its dependency on `notes`, and none on `glossary`

#### Scenario: File that two resources declare
- **WHEN** the resources of two items, given as declared, both declare `styles/planets.css`
- **THEN** the manifest declares both items, each with the stylesheet

#### Scenario: Two resources of one identifier
- **WHEN** two resources given as declared have the identifier `item-1`
- **THEN** the manifest declares the first with it, and the second with one that no other has
