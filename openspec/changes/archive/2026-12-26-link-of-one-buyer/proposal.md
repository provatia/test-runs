# The link of one buyer

## Why

Whoever sells a tryout enters each buyer from their own system, at any hour, and shows them the way in. The answer that adds an entry holds the access code once, without its link, and a list that enters a candidate holds no code at all. A shop that lost the answer reads the codes of every buyer, a hundred at a time, to find one.

## What Changes

- The access codes and the entries of an examination are limited to those of one reference.
- Every answer that holds an access code holds its link.
- The answer to a list says how many of its candidates stay withdrawn.
- The API guide holds the path of a shop, from its credential to a refund.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `platform/entries`: the entry and the access code of one reference, the link wherever a code is disclosed, and who of a list stays withdrawn.

## Impact

One filter of two lists, three members of the platform's API, and one page of its guide. The staff interface no longer writes the link itself.
