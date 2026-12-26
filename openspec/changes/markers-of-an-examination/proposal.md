# Markers of an examination

## Why

A marker who presses the wrong key sees it at once, or after ten answers more, and can do nothing: only an administrator corrects a score, with a reason, as for an appeal. And every marker of an organisation is given the answers of every examination, so that the chemistry teacher marks history, and a program that may mark one examination fetches the answers of all.

## What Changes

- A marker changes a mark that they gave, until its result is released. The mark it replaces stays on record.
- An administrator chooses who marks an examination: staff members, and programs. Until one is chosen, every marker does, as today.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `platform/marking`: a mark changed by its marker; the last mark a marker may change; the markers of an examination.
- `platform/results`: a result whose marks no longer agree once one of them is changed.
- `platform/examinations`: what an examination awaits of a marker, who learns from it nothing of another's mark.
- `platform/staff-interface/results`: the last mark within reach on the marking screen; the page that chooses the markers.

## Impact

The tables of marks and of responses, one new table, three new operations of the platform's API, every reading of a result, the marking screen, one new page, and the guides that describe them. The kernel is not touched: it is sent another score as it is for a correction.
