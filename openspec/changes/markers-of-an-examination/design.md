# Markers of an examination: design

## Context

A mark is a row of `marks`, kept as it was given. What counts of a response is read from its marks and its corrections, and settling sends the kernel whatever it does not hold yet (`settlements`), so a changed mark needs no road of its own to the kernel.

## Decisions

### Marking and results

#### A changed mark is a new row, and the old one stays

The mark that is replaced keeps its values, its comment, and its time, gains the time it was replaced, and counts no more, which the generated column `counts` says wherever marks are read. A contested score is then explained by what its marker gave, and when.

*Alternative: overwrite it, with the change in the audit trail alone.* The audit trail names no values, and the marks of a response would say that the first one never was.

#### The marker's own mark is a resource, changed on what was read

`PUT /v1/responses/{response}/own-mark` with `If-Match`, as every request that replaces a score. Sent twice, it changes once.

*Alternative: record again through `POST /v1/responses/{response}/marks`.* A program that sends a mark twice by mistake would replace its mark unseen.

#### Each mark names the one given before it

A marker knows the answer whose mark they want to change when they see it. The progress of the marking and each response therefore name the last mark that its marker may change, and a response they marked the one before, over all questions of the examination, since a wrong key on the last answer to a question is seen on the first of the next.

*Alternative: a list of their marks.* It would show numbers and times, by which nobody knows an answer again, and the screens would ask for it besides what they ask for anyway.

#### What was decided on a mark fixes it

A mark stands once somebody may have acted on it: a candidate, by a result it adds to; an administrator, by a correction; a third marker, who has seen both marks. With cohort scores every mark adds to every result, so the first release fixes all. Where a candidate reads a result, or chooses by it, before any release, a mark stands at once. The one code, `mark_stands`, tells nothing of a colleague.

*Alternative: a time limit, such as ten minutes.* A marker who sees after forty essays that they began too strictly would need an administrator for each.

#### No answer tells a marker whether two marks agree

A marker who learned whether their mark agrees with a colleague's could try one value after another until it does. Recording a mark is therefore answered with the mark and its response alone, a response that awaits an adjudicator counts as marked to those who gave its two marks, and an examination awaits of a marker what they may mark.

*Alternative: say the state once the response is settled.* That it is not said would tell the same.

#### A response may await adjudication again after it was settled

When one of two marks is changed so that they give no score, the response awaits adjudication, although the kernel holds the score of before and calls the result final. The response keeps whether the kernel holds scores of it, `scored`, and wherever the platform reads a result with such a response, it takes it for one that awaits marking.

*Alternative: refuse such a change.* It would tell the marker how their colleague marked.

*Alternative: have the kernel give up a score it holds.* Until it had, the platform would have to answer for it all the same.

#### The reason tells a correction from a changed mark

To the kernel a score that replaces another is corrected, whether an administrator corrects it or a marker changes a mark. The platform sends the reason of a correction with it, as the `explanation` of the scores, and the history of a result names a revision with one a `correction` and any other a `mark`.

*Alternative: have the kernel keep which of the two it was.* A word of the platform's in the kernel's API, for what the reason says.

#### The choice of markers is a table of its own

`examination_markers` names a staff member or a platform credential, as `marks` names a marker. One who is deactivated or loses the role stays in it, so that the last to leave does not open the examination to everybody.

*Alternative: `staff_assignments`.* Its rows name a room, and none means nobody, while here none means everybody.

*Alternative: a member of the examination.* Whoever has `examinations:write` changes that, and administrators alone read who the staff are.

#### The choice is asked at each request

Whether a marker marks the examination is read with each request that gives them a response or takes a mark, and what somebody holds who does not is free for everybody else. A choice therefore acts at once, also on whoever is marking.

*Alternative: free what those left out hold as the choice is made.* Whoever takes a response at that moment would hold one unseen, unless every take waited for the lock of the examination.

#### Administrators always mark

They change the choice whenever they like, so that leaving them out would stop nobody, and the responses always have somebody who can take them.

*Alternative: only whom they chose.* An examination whose last chosen marker left would wait unseen.

#### A platform credential is chosen like a person

What a program with `marks:write` fetches leaves the installation (`docs/data-protection.md` "A marking program"), and an organisation that has it mark one examination keeps the answers of the others from it.

*Alternative: staff members alone.* The program would fetch the answers of every examination.
