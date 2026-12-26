# The link of one buyer: design

## Context

`POST /v1/examinations/{examination}/entries/import` creates a candidate record and its entry in one request that may be repeated, and answers with counts. `GET /v1/examinations/{examination}/access-codes` discloses the codes in pages.

## Decisions

### A filter, and no code in the answer to a list

A shop enters the buyer by its own number for them, and asks for the code of that number. Both requests may be repeated at any time, so a shop keeps no code and loses none. Codes in the answer to a list were not taken: an answer that is lost would lose them, and a list of 1,000 would disclose 1,000 codes to whoever only corrects a room.

### By the reference, which reading candidates allows

An entry's identifier would ask the shop to keep it. A request that may not read candidate records is refused the filter: whether a reference exists is a fact about a candidate.

### The reference as it is held

A reference is unique with its case, so a shop whose identifiers tell `aB3` from `AB3` has two customers. Compared without regard to case, as the start of a name is where a person types it, the filter would return both, and a shop that takes the first would show one customer the link of the other.

### Whoever was withdrawn stays so

A buyer whose money was returned may buy again, and a list may name whoever was withdrawn for a fraud. The list cannot tell them apart, so it enters neither, and says how many it left. The shop reinstates the buyer.

### The platform writes the link

The link was written in two places, the platform and the staff interface, which guessed the address of the candidates from its own.
