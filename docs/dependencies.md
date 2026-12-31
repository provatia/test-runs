# Dependencies

What Provatia takes from others, and, where the need leaves a choice, why this and not another. Versions stand where they are used, in `Cargo.lock`, `pnpm-lock.yaml`, and beside each image; `pnpm check` holds the npm packages' licences and the pins, `cargo deny check` the crates' licences and advisories, `pnpm audit` the npm packages' advisories, and `pnpm audit deprecations` those that their publishers mark deprecated. `.github/dependabot.yml` proposes the updates once a week, and [SECURITY.md](../SECURITY.md#flaws-in-dependencies) says within how many days a known flaw is mended.

## Taking one

```mermaid
flowchart TD
  need["A need that the repository, the language,<br/>the database, and the browser do not serve"]
  ships{"Is it compiled or<br/>bundled into a release?"}
  licence["A licence of the list in deny.toml,<br/>its own dependencies included"]
  open["Open source, and replaceable by another<br/>implementation of the same interface"]
  alive["No open advisory, one that calls it<br/>unmaintained included, and not<br/>marked deprecated on npm"]
  record["A row below, with the reason<br/>where another would serve"]
  need --> ships
  ships -- yes --> licence --> alive
  ships -- no --> open --> alive
  alive --> record
```

## In the services

| Need | Taken | Because |
|---|---|---|
| Async runtime, HTTP server and client | `tokio`, `axum`, `hyper`, `hyper-util`, `tower`, `tower-http`, `reqwest` | One stack. `hyper` is used directly, since `axum::serve` sets no timeout for a request's head |
| PostgreSQL, and its migrations | `sqlx` | Statements are SQL, checked by the tests that run them |
| Objects | `object_store` | One interface to a directory and to an S3-compatible service |
| XML, ZIP, gzip, and JSON | `quick-xml`, `zip`, `flate2`, `serde`, `serde_json` | `quick-xml` only tokenises and escapes: the reading of QTI is written here. `flate2`, which `zip` already brings, writes the configuration of Safe Exam Browser. `serde_json` has its feature `float_roundtrip`, without which about one float of ten, such as 1 / 11, is read back as the float beside it, so that a score kept in the database is no longer the one computed |
| API descriptions | `utoipa`, `utoipa-axum` | The router and the description come from one list of handlers, so neither has an endpoint that the other lacks |
| Signed tokens, in LTI | `jsonwebtoken`, `pem` | `openidconnect` would validate the ID token, and leave what the tool signs, the answers of Deep Linking and its client assertion, to these |
| Cryptography | `aws-lc-rs`, `sha2`, `argon2`, `getrandom` | `aws-lc-rs` is also the provider of rustls in every binary, so there is one |
| Passwords that are refused as common | [Mark Burnett's ten million](https://github.com/danielmiessler/SecLists/blob/c205c36a445b/Passwords/Common-Credentials/xato-net-10-million-passwords-1000000.txt), in SecLists | The author released them "to the public domain". `common-passwords.txt` holds the 3,000 most common of 15 to 128 characters, in lower case, as many as ASVS 5.0 asks for in 6.2.4: a password of another length is refused before the list is read. The file read has the SHA-256 digest `424a3e03a17df0a2bc2b3ca749d81b04e79d59cb7aeec8876a5a3f308d0caf51` |
| Regular expressions of XML Schema | `regex-automata`, `regex-syntax` | Every search takes time linear in its input. The grammar of XML Schema is read here, so no other dialect is accepted |
| Raising a process's limit of open files | `nix`, which `zip` brings | The standard library has no call for it, and that of `libc` is `unsafe`, which the workspace forbids |
| The message and the cause of each error | `thiserror` | A message stands beside the variant it describes. It leaves the types as they are, so a crate can stop using it alone |
| Caches bounded by the memory they take | `quick_cache` | It weighs each entry |
| A candidate's photo, read as JPEG or PNG and written as a small JPEG without its metadata | `image`, for JPEG and PNG alone | Its decoders are written in Rust and refuse an image beyond the limits given before it is decoded |
| A photograph for a question, made smaller while it is decoded | `zune-jpeg`, which `image` brings | `image` decodes a JPEG whole, which took 520 MB for 100 million pixels, and does not pass on its decoder's reduced scales, with which it took 146 MB |
| The PDF document of a score report | `krilla`, without its default features | It writes tagged PDF, with the structure, the language, and the replacement text a screen reader reads, and embeds of a font only the glyphs drawn, so that a report in Japanese takes kilobytes of a font of 4.5 MB. It writes a document once every page is drawn, which held 16.5 MiB for 300 reports, so those of an examination are written one by one, and [joined](../crates/provatia-platform/src/score_reports/document/joined.rs) as they are sent. Its `simple-text` would shape with `rustybuzz`, which [RUSTSEC-2026-0206](https://rustsec.org/advisories/RUSTSEC-2026-0206) marks unmaintained, and returns no widths, which breaking lines needs |
| Shaping text, its fonts, and its direction | `harfrust`, `skrifa`, `unicode-bidi` | `harfrust`, the port of HarfBuzz that its project keeps, joins Arabic; 0.8 reads fonts with the `read-fonts` that `krilla` reads them with, so the graph holds one. `skrifa` gives the characters a font has, and `unicode-bidi` orders the runs of a line (UAX #9) |
| The dates of a score report's document in the reader's time zone | `jiff`, with the time zone database bundled | It reads the time zones of the IANA database by their names, which the release image, built from `scratch`, does not hold as files; `time` names none |
| The QR code of a score report's document | `qrcode`, without its default features | It encodes at the error correction level asked, as ISO/IEC 18004 defines it, whose tables its source cites, with no dependency of its own |
| The fonts of a score report's document | [Noto Sans](https://github.com/notofonts/notofonts.github.io/tree/1b7533d520de10deaac4179bd5c4735410868e2f/fonts), Noto Sans Arabic, and [Noto Sans JP and KR](https://github.com/notofonts/noto-cjk/tree/f8d157532fbfaeda587e826d4cd5b21a49186f7c/Sans), Regular and static, under the SIL Open Font License 1.1, which each project gives as [`fonts/LICENSE`](https://github.com/notofonts/notofonts.github.io/blob/1b7533d520de10deaac4179bd5c4735410868e2f/fonts/LICENSE) and [`Sans/LICENSE`](https://github.com/notofonts/noto-cjk/blob/f8d157532fbfaeda587e826d4cd5b21a49186f7c/Sans/LICENSE) | One family draws Latin, Japanese, Korean, and Arabic alike. A font is no crate, so no licence of `deny.toml` covers it: `crates/provatia-platform/fonts/fetch-fonts.sh` fetches each file at a commit, against its checksum, with the licence of its project. The licence's conditions, as its text states them, are met so: the files are sold by no one (condition 1); the release image holds them unmodified with the licence and their copyright notices, in the licence's file and in each font's own names (2); a subset is a Modified Version, which deletes glyphs, and condition 3 forbids it only a Reserved Font Name, which neither licence declares; and the subsets are within the documents of reports, to which, as documents created using the fonts, condition 5 says the licence does not extend |
| Comma-separated values that an export writes | `csv` | It writes RFC 4180, quoting a field only when it must. It reads any text without a fault, an unclosed double quote taking the rest of the file into one field, so an import, which names a record against the format, reads with [code of its own](../crates/provatia-platform/src/csv.rs) |
| Telemetry | The crates of OpenTelemetry | An open protocol, whose receiver the operator chooses |
| Encodings, text, times, identifiers, streams, and the command line | `base16ct`, `base64`, `bytes`, `clap`, `data-encoding`, `form_urlencoded`, `futures-util`, `time`, `unicase`, `unicode-normalization`, `uuid` | Most are already in the graph through the rows above |
| The base of the release images | None, with musl linked into the executable | Nothing to patch but the executable and the certificate authorities it carries |

## In the browser

| Need | Taken | Because |
|---|---|---|
| Web components | `lit` | The player is embedded in pages of any framework |
| The screens of the staff | `react`, `react-dom` | Screens that hold much state, redrawn where it changes. Their [components](../packages/staff-interface/README.md#the-components) are native elements: a library of controls announces strings of its own, and none was found with Indonesian ones |
| The editor of a question's texts | `prosemirror-view`, `prosemirror-model`, `prosemirror-state`, `prosemirror-commands`, `prosemirror-keymap`, `prosemirror-history`, `prosemirror-schema-list`, `prosemirror-tables` | A schema states what a text may hold, so nothing else can be typed, pasted, or sent. It composes with input methods in the three browser engines. Compared on 2026-12-22: Tiptap is ProseMirror with a layer that this editor would not use, Lexical has no schema and no stable version, the tables of Quill hold no header cells, and CKEditor 5 and TinyMCE are under GPL-2.0-or-later or a commercial licence, which `deny.toml` does not list. `prosemirror-tables` pastes some tables with merged cells wrongly or not at all, which its open pull requests [345](https://github.com/ProseMirror/prosemirror-tables/pull/345), [346](https://github.com/ProseMirror/prosemirror-tables/pull/346), [349](https://github.com/ProseMirror/prosemirror-tables/pull/349), and [358](https://github.com/ProseMirror/prosemirror-tables/pull/358) mend; `patches/` holds one line of each until a release does |
| The formulas of a question | `mathlive` to write one, `temml` to convert it | With MathLive a formula is written without knowing LaTeX. The MathML it converts to is not always valid, so Temml converts. What both have taken from others stands in `temml-and-mathlive-notices.txt` beside the bundle of the staff interface. The field is drawn in the fonts of MathLive's package, KaTeX's, of Design Science and the Khan Academy, under the SIL Open Font License 1.1, whose notice each font holds. The bundle of the staff interface holds them unmodified, under their own names, with the licence beside them as `katex-fonts-OFL.txt`; each is a file of its own, which a browser fetches when a formula being written needs it |
| The font of formulas, on a device that has none | [Noto Sans Math](https://github.com/notofonts/notofonts.github.io/tree/1b7533d520de10deaac4179bd5c4735410868e2f/fonts/NotoSansMath), Regular, cut to the characters of formulas, under the SIL Open Font License 1.1 | A root is drawn too small without mathematics tables, and Android brings no font that has them. The licence's conditions are met as for the [fonts of a score report's document](#in-the-services), but that the bundle holds a Modified Version, under the same licence, whose text stands beside it as `formulas-OFL.txt` |
| Modules of portable custom interactions | `requirejs` | The standard asks for AMD |
| The QR codes of a two-step verification key and of the access codes on their slips | `lean-qr` | No dependency of its own |

## To build and to test

| Need | Taken | Because |
|---|---|---|
| Packages, builds, formats, and lints | pnpm, Node.js, Vite, TypeScript, ESLint with `typescript-eslint`, Prettier | TypeScript stays at 6.0 until `typescript-eslint` supports 7 |
| Tests in a browser | Vitest, Playwright, `axe-core` | The Chromium that Playwright downloads is Google's Chrome for Testing ([release notes, version 1.57](https://playwright.dev/docs/release-notes#version-157)), which is not open source: its `ABOUT` file names Google's terms of service. It is run, and not distributed |
| Sequences of steps drawn at random | `fast-check` | It shrinks a failing sequence to its shortest, as `proptest` does for the crates |
| Galleries of components | Storybook | Built with its telemetry off. The install script of its esbuild only checks a binary, and is not run |
| Specs and the changes that plan them | `@fission-ai/openspec` | `pnpm check-specs` validates them, with its telemetry and its check for updates off |
| Cutting the font of formulas | `subset-font` | HarfBuzz compiled to WebAssembly, which keeps the mathematics tables |
| Design tokens | `style-dictionary` | It builds the open format of the Design Tokens Community Group |
| Types of the two APIs, in TypeScript and in Rust | None | `openapi-typescript` is deprecated, and the descriptions use so little of JSON Schema that [a script](../scripts/generate-api-types.ts) writes the types. The Rust client of the kernel [writes its own](../crates/provatia-kernel-client/README.md#how-it-works): of the types that `typify` 0.11 writes, one fails to read a scope or an error code that a later kernel adds, and none can remove the end of a delivery |
| Screen reader runs | `@guidepup/guidepup`, `@guidepup/playwright`, `@guidepup/setup` | It drives VoiceOver with preferences of its own, in place of the user's. The install script of its optional recorder, which downloads ffmpeg, is not run |
| Tests of the crates, and the tools | `proptest`, `jsonschema`, `tempfile`, `opentelemetry-proto`, `prost`, `peak_alloc`, `hayro-syntax`, `serde_path_to_error` | `jsonschema` brings a crate under MIT-0, which `deny.toml` allows for it alone, since no release contains it. `hayro-syntax`, without its features of images, reads back the documents of score reports, their structure, fonts, and text. `serde_path_to_error`, which `axum` brings, names the place in a format sheet that its types refuse |
| The QR code of a score report, read by a program that did not draw it | `qr` | No dependency of its own, and it decodes the picture of a code. Chromium has a decoder on macOS and Android alone |
| Types of libraries that ship none | `@types/node`, `@types/react`, `@types/react-dom`, `@types/k6`, `@types/subset-font` | |

## To run

| Need | Taken | Because |
|---|---|---|
| Database | PostgreSQL 17 or later | The tests run the oldest version supported |
| Object store in tests | SeaweedFS | MinIO's repository is archived. It is run with its report of statistics off |
| Load, shared between two kernel instances | k6, nginx | k6 is under AGPL-3.0: it is run, with its usage report off, and not distributed. nginx is the proxy of an installation too |
| The certificate of an installation | certbot | It asks any authority that speaks ACME, through a proxy too. nginx's own module stops serving a certificate that is still valid when a renewal is refused ([its issue 244](https://github.com/nginx/nginx-acme/issues/244), open in version 0.4.2) |
| A certificate authority in the installation's test | Pebble | Let's Encrypt makes it for tests. It is under MPL-2.0: it is run, and not distributed |
| Containers | Docker with Compose | Podman reads the same files |
| CI | The workflow format of GitHub Actions | Forgejo runs it on a server of one's own |
| Checks | `cargo-deny`, gitleaks, ShellCheck, `xmllint` | Each is run, and not distributed |
| API guides and scripts | curl, jq, Info-ZIP `zip` | |
