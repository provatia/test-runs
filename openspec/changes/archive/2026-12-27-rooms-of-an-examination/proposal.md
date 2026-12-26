# Proposal

## Why

Whoever holds an examination for 60 candidates in three labs names the labs first, and then shares out the candidates. The staff interface lets them do neither: a room begins with a candidate in it or with hours of its own, and candidates are given one each on a page of their own, or in a list made elsewhere. Whoever closes an examination while candidates write is not told so.

## What Changes

- An examination names its rooms, each with hours of its own or without, and is answered with them and with how many candidates each has. `rooms` takes the place of `room_hours`.
- A room is renamed, with everybody in it and whoever is assigned to it. One that nobody is in is removed, and brought back.
- The candidates without a room, or those of one that is not used, are divided among the others at once, in the order of their list. It takes the place of giving everyone of a room one other.
- The question before a close says how many are taking the examination at that moment, and that it ends for them.
- The invigilation screen names the only room that a staff member sees, and offers no choice of a room.

## Impact

The assessment platform with its API and its table of examinations, and of the staff interface the pages of an examination, of its rooms, and of its invigilation.
