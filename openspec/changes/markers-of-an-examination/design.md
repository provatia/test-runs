# Markers of an examination: design

## Context

A mark is a row of `marks`, kept as it was given. What counts of a response is read from its marks and its corrections, and settling sends the kernel whatever it does not hold yet (`settlements`), so a changed mark needs no road of its own to the kernel. `staff_assignments` binds invigilators and coordinators to rooms; nothing binds a marker.

## Decisions

### Marking and results

#### A changed mark is a new row, and the old one stays

The mark that is replaced keeps its values, its comment, and its time, gains the time it was replaced, and counts no more. A score that is contested is then explained by what its marker gave, and when.

*Alternative: overwrite it, with the change in the audit trail alone.* The audit trail names no values, and the marks of a response would say that the first one never was.

Which marks count was written as "not refused" in six places. It becomes a generated column, `counts`, that is true of a mark neither refused nor replaced, and every place reads that.

#### The marker's own mark is a resource, changed on what was read

`PUT /v1/responses/{response}/own-mark` with `If-Match`, as every request that replaces a score. Sent twice, it changes once.

*Alternative: record again through `POST /v1/responses/{response}/marks`.* A program that sends a mark twice by mistake is told so today, and would replace its mark unseen.

#### Each mark names the one given before it

A marker who wants to change a mark looks for its answer, and knows it when they see it. The progress of the marking and each response therefore name the last mark that its marker may change, and a response they marked the one before, over all questions of the examination, since a wrong key on the last answer to a question is seen on the first of the next.

*Alternative: a list of their marks.* It would show numbers and times, by which nobody knows an answer again, and the screens would ask for it besides what they ask for already.

#### What was decided on a mark fixes it

A mark stands once somebody has acted on it: the candidate, who reads the released result; an administrator, whose correction has a reason; a third marker, who has seen both marks. After that a change is a correction, with a reason. All three are refused with one code, `mark_stands`, so that a marker learns nothing of a colleague's mark. Where results are released at completion, the candidate reads the mark as it is settled, so it stands at once, and the marking screen says so before it is recorded.

*Alternative: a time limit, such as ten minutes.* A marker who sees after forty essays that they began too strictly would need an administrator for each.

*Alternative: hold a mark that the candidate reads at once back for a while.* The result would say that it awaits marking when it does not.

#### No answer tells a marker whether two marks agree

Recording a mark was answered with the state of its response, and the progress of the marking counted the responses that await others apart from those that have their scores. Both told the second marker whether the first had marked alike, which was too late to use. Once a mark can be changed, a marker could try one value after another until the response was settled, and so find out the colleague's, or bring theirs to it. The answer now names the mark and its response alone, for every marker, since no program or screen had a use for the state, and a response that awaits an adjudicator is counted as marked to those who gave its two marks.

What an examination awaits is told the same way: to whoever reads the marks, every response that awaits one, and to a marker, who may be an invigilator too, those that they may mark.

*Alternative: say the state once the response is settled.* That it is not said would tell the second marker the same.

#### A response may await adjudication again after it was settled

When one of two marks that settled a response is changed so that they no longer give a score, the response awaits adjudication, although the kernel holds the score they gave before and says that the result is final. The release leaves out an entry whose response is not settled, whatever the kernel says. Everything else that reads a result would show the old score, so the response keeps whether the kernel holds scores of it, `scored`, and the platform takes a result with such a response that awaits a mark for one that awaits marking, with no value, at the place where it reads it from the kernel or from what it keeps of it. Any outcome of the test may rest on the score, and the kernel, which knows which do, says so only of a score it awaits.

*Alternative: have the kernel give up a score it holds.* It would be a new operation of the kernel for this case alone, and as long as the kernel had not carried it out the platform would have to answer for it all the same.

*Alternative: refuse such a change.* It would tell the marker how their colleague marked.

#### The reason tells a correction from a changed mark

A score that the kernel holds already is a corrected one to it, whether an administrator corrects it or a marker changes a mark. The platform sends the reason of a correction with it, as the `explanation` of the scores, as it does for an outcome that staff give, and the history of a result names a revision with one a `correction` and any other a `mark`.

*Alternative: have the kernel keep which of the two it was.* A word of the platform's in the kernel's API, for what the reason says already.

#### The choice of markers is a table of its own

`examination_markers` holds who was chosen: a staff member or a platform credential, as `marks` names a marker. A chosen marker who is deactivated or loses the role stays in the table, so that the last one to leave does not open the examination to everybody.

*Alternative: `staff_assignments`.* Its rows name a room, bind only in an examination with rooms, and mean "nothing" where there are none, while here none means everybody; and one person may watch over a room and mark.

*Alternative: a member of the examination.* Whoever has `examinations:write` changes that, and only administrators read who the staff are.

#### The choice is asked at each request

Whether a marker marks the examination is read with each request that gives them a response or takes a mark, and what somebody holds who does not is free for everybody else. A choice therefore acts at once, also on whoever is marking.

*Alternative: free what those left out hold as the choice is made.* Whoever takes a response at that moment would hold one unseen, unless every take waited for the lock of the examination.

#### Administrators always mark

They change the choice whenever they like, so that leaving them out would stop nobody, and the responses always have somebody who can take them.

*Alternative: only whom they chose.* An examination whose last chosen marker left would wait unseen.

#### A platform credential is chosen like a person

What a program with `marks:write` fetches leaves the installation (`docs/data-protection.md` "A marking program"). An organisation that lets a program mark one examination can now keep the answers of the others from it.

*Alternative: staff members alone.* The program would go on fetching the answers of every examination.
