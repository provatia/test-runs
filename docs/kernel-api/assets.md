# Assets

The asset URLs from which a candidate's browser loads the images, media, stylesheets, and modules of portable custom interactions that a view of an item shows (design decision "The kernel serves the files of a package, at addresses it signs"), which `specs/kernel/candidate-session` requires.

## Asset URLs

```text
/v1/assets/<grant>/<asset>
```

`<asset>` is the identifier of the asset, which the kernel makes of its root and its path, so that the file's name, which may tell an answer, stays with the author. The URL of some files goes on after it:

| A view names | After `<asset>` | The URL opens |
|---|---|---|
| An image, a recording, a video, or a text track | Nothing | The file |
| Another file of a catalog card, such as braille | `/<name>`, under which a browser saves the file | The file |
| A stylesheet | `/<path>`, its path within its root | The file; and with another path, a file that the stylesheet names |
| A module of a portable custom interaction, a module resolution file (`.js`), or a web page (`.html`, `.htm`) | `/<path>` | The file; and with another path, a file of the root, but one that a document has named, other than as a module or a module resolution file, and one that the package declares as metadata, usage data, a control file, an extension, a response processing template, an outcome declaration, or a fragment |

A relative reference of a stylesheet or a module, such as `url("../images/starfield.png")`, thus resolves to a URL that opens the file it means. The kernel reads what a stylesheet names when it stores it, and answers one that another imports with `307 Temporary Redirect` to its own URL, against which the references in it resolve. It cannot tell what a module or a web page loads, so these reach every module, and what no document names, such as pictures of their own; a file that a document names too, they take from the markup of the item that shows it.

Each octet of a path but its `/` and the unreserved characters of a URI (RFC 3986, section 2.3) is percent-encoded, so that a file named `mars #1.css` loads as any other. A module is served in the media type `text/javascript` that its extension `.js` gives, into the [frame](../player.md#portable-custom-interactions) of its interaction; the item view names each module's URLs ([Candidate](candidate.md#portable-custom-interactions)).

The grant, `<tenant>.<delivery>.<hour>.<signature>`, is for one delivery. The hour is the number of whole hours from the Unix epoch to its issue. The signature is the HMAC-SHA256, in hexadecimal, of the rest, a `/`, and what follows the grant, without the path of a file that loads others, under a key the kernel generates for each tenant and keeps in the tenant's database. Changed to name another asset, a URL opens nothing.

## Validity and caching

| Hour | Grant |
|---|---|
| The one before its own | Accepted, so kernel instances whose clocks straddle the end of an hour accept each other's grants |
| Its own, and the next | Valid, so an item carries URLs that stay valid for one hour to two |
| Any later | Refused with `403` and `grant_expired`; retrieving the item again gives a valid URL |

An asset URL of a suspended tenant is refused with `403` and `tenant_suspended` within its validity too, as a request with the tenant's API credential is ([Suspending a tenant](../kernel.md#suspending-a-tenant)).

An item view states in `asset_urls_valid_seconds` how many seconds after the response its URLs remain valid, so no clock of the candidate's device is compared with the kernel's; the player retrieves the item on screen again before they expire ([`@provatia/attempt-controller`](../../packages/attempt-controller/README.md#how-it-works)).

Every candidate of a delivery receives the same URL within an hour, and a response is marked `Cache-Control: public, max-age=<seconds until the grant expires>, immutable`, so a content delivery network in front of the kernel serves repeated requests. A grant whose signature does not verify, and a path that opens no file, are answered as not found.

## Byte ranges

A request with a `Range` of one byte range receives that range of the asset with `206 Partial Content` and `Content-Range`, as RFC 9110 section 14 states, so that a browser seeks in a video or an audio recording without loading it all; one whose range starts at or beyond the asset's end receives `416 Range Not Satisfiable` with `Content-Range: bytes */<size>`. A `Range` of several ranges or of another unit, and one sent with `If-Range`, are answered with the whole asset, since the route sends no validator an `If-Range` could match. Every asset response carries `Accept-Ranges: bytes`.

## Access

The route needs no credential: the grant is the access control. Every response, a refusal included, carries `Access-Control-Allow-Origin: *`, so a page on any origin may load an asset and a script there may read the response.

An asset is served from the kernel's origin, so its response carries `X-Content-Type-Options: nosniff` and `Content-Security-Policy: sandbox`: the browser keeps the stated media type, and runs an HTML or SVG asset opened as a page in an opaque origin. `GET /v1/roots/<root>/file` sends both headers with an asset too.
