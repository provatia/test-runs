# Design

## Context

An entry states its room as a text, which a list from a spreadsheet brings, and staff are assigned to a room by that text.

## Decisions

#### An examination names rooms, and an entry may state any other

The examination holds the rooms it names, in the order given, with their hours. A room that entries alone state is answered after them, for as long as one does, so that there is one list of rooms.

*Alternative: a table of rooms, to which entries refer.* A list would be refused for a room that nobody named before, or would name it, and each room typed wrongly would stay behind.

#### A room is renamed in the change that gives the rooms

`renamed_from` says which room has the name from then on, and its entries and assignments follow in the same transaction. A signature of its report stays under the former name, which is what was signed.

*Alternative: an operation of its own.* A page that changes the name and the hours of a room would send two requests, and could be left with half of it.

#### Candidates are divided by numbers

A request says how many each room is given, and the platform takes them in the order of the list, without those who have begun. Where fewer are left than it names, it gives none, so that of two who divide at the same moment one is refused.

*Alternative: the candidates of each room by their identifiers.* A page would have to read all 5,000 first, and would send those whom a colleague has given a room meanwhile.

#### The question before a close opens at once

Its first sentence follows the counts of the invigilation, and is a general one until they are read.

*Alternative: count first, and then ask.* Where the kernel answers late, nobody could close the examination.
