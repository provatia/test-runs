# Photos of a class

## Why

Whoever admits candidates compares their faces with a photo. A photo is stored on the page of one candidate, so a school with 300 of them opens 300 pages, and does without.

## What Changes

- Up to 500 photos are chosen at once, each named by the number of its candidate, checked beside the names, and stored together.
- The page says who sits an examination and still has no photo.
- Every photo is made small in the browser before it is sent.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `platform/candidates`: candidate records listed by their exact reference, and by lacking a photo.
- `platform/staff-interface/candidates`: photos of many candidates at once.

## Impact

Two filters of one operation of the platform's API, one new page, and the form that stores one photo.
