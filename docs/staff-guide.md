# Staff guide

[Bahasa Indonesia](staff-guide.id.md)

How staff members hold an examination in the staff interface, from the first sign-in to released results. Candidates have a [guide of their own](candidate-guide.md), and the operator who installs the assessment platform has [its guide](platform.md).

```mermaid
flowchart LR
  bank["Questions<br/>an author writes or imports,<br/>and assembles a test"] --> draft["Not published<br/>enter candidates,<br/>then publish"]
  draft --> published["Published<br/>hand out the<br/>access codes"]
  published --> open["Open<br/>admit candidates,<br/>release the start code"]
  open --> closed["Closed<br/>mark, sign<br/>the report"]
  closed --> released["Released<br/>candidates see<br/>their results"]
```

A name in bold is a button, a field, or a heading as the screen shows it. "…" stands for what the screen fills in, such as a number or a name. Every time is in your browser's time zone, which the foot of each screen names: "Times are in …".

## Roles

An administrator gives each staff member one role or more under **What they do**:

| Role | What the screen says it does | Arrives at |
|---|---|---|
| **Administrator** | Everything the others do, and correcting scores, and these settings. | **Examinations** |
| **Author** | Writes, imports, and tries out content, and assembles tests. | **Questions** |
| **Invigilator** | Registers candidates, prepares examinations, and watches over them. | **Examinations** |
| **Coordinator** | What the invigilator does, and releases the start code that the invigilator announces. | **Examinations** |
| **Marker** | Marks responses, without seeing whose they are. | **Marking**, the examinations with a response to mark or a mark to change |
| **Results** | Reads the results and their marks, releases them, withdraws a candidate after the close, and clears one of misconduct, without changing a score. | **Examinations** |

A staff member sees only the areas their roles give: **Examinations**, **Questions**, **Candidates**, and **Settings**. Everything of one examination is reached from its page.

## Tasks

| Task | Who | Section |
|---|---|---|
| Set up your sign-in, and sign in | Everyone | [Signing in](#signing-in) |
| Change your language or password, or sign out | Everyone | [Your account](#your-account) |
| Add staff, one by one or from a file, and give them roles and rooms | Administrator | [Staff](#staff) |
| Let another system act, have old examinations deleted, keep photos, read the audit trail | Administrator | [Other settings](#other-settings) |
| Write a question, import a package, preview it, make a test | Author, administrator | [Questions](#questions) |
| Keep the questions secret until the day | Author, administrator | [Keep questions secret until the day](#keep-questions-secret-until-the-day) |
| Register candidates, with their access needs and photos | Invigilator, coordinator, administrator | [Candidates](#candidates) |
| Create an examination, enter its candidates, publish it | Invigilator, coordinator, administrator | [Preparing an examination](#preparing-an-examination) |
| Hold an examination in several rooms, places, or sessions | Invigilator, coordinator, administrator | [Hold it in several rooms](#hold-it-in-several-rooms) |
| Hold an examination in Safe Exam Browser | Invigilator, coordinator, administrator | [Take it in Safe Exam Browser](#take-it-in-safe-exam-browser) |
| Hand out the access codes | Invigilator, coordinator, administrator | [Access codes](#access-codes) |
| Admit candidates, pause, give time, end an attempt | Invigilator, coordinator, administrator | [Invigilation](#invigilation) |
| Release the start code | Coordinator, administrator | [Start code](#start-code) |
| Close the examination, and sign its report | Invigilator, coordinator, administrator | [Closing and the report](#closing-and-the-report) |
| Enter in a make-up examination who did not take the first | Invigilator, coordinator, administrator | [Enter candidates in another examination](#enter-candidates-in-another-examination) |
| Mark responses | Marker | [Marking](#marking) |
| Choose who marks an examination | Administrator | [Choose who marks an examination](#choose-who-marks-an-examination) |
| Read, download, and release results, and withdraw one | Results, administrator | [Results](#results) |
| Correct a score, rescore | Administrator | [Results](#results) |

## Signing in

### First sign-in

The operator gives the first administrator an invitation link ([The first organisation](installing.md#the-first-organisation)). An administrator gives one to everyone else.

1. Open the link. The page **Set up your sign-in** opens.
2. Under **Choose a password**, enter a **Password** of 15 to 128 characters, and press **Continue**.
3. Under **Add your authenticator app**, scan the **QR code of your key** with an authenticator app on your phone, such as Google Authenticator, or type the **Key** into it. On the phone itself, press **Open the app**, or **Copy the key** and paste it there. The key is shown on this page only.
4. Enter the 6 digits the app shows in **Code**. You are signed in. The page names your organisation and the address where you sign in from then on.

The link works once: an invitation link for 72 hours, a reset link for 24. If the page says "This link has been used, or is too old. Ask an administrator for a new one.", ask for a [reset](#reset-a-sign-in).

### Every day

1. Open the address of the staff interface.
2. Enter your **Email address** and **Password**, and press **Continue**.
3. Enter the 6 digits your app shows in **Code**. They are sent as the sixth is typed; **Sign in** sends them too.

If the screen says that these were not accepted, check all three. After ten failures in a row, sign-ins are refused for 15 minutes, and after a hundred until your sign-in is [reset](#reset-a-sign-in). If you were signed out while working, sign in again: you return to the screen you were on, with what you had entered.

A staff member who has lost their password or their phone asks an administrator to [reset their sign-in](#reset-a-sign-in). When no administrator can sign in, the operator resets one ([Recovering a staff member's sign-in](operating.md#recovering-a-staff-members-sign-in)).

## Your account

Press your name at the top of any screen.

| To | Do |
|---|---|
| Change the language | Choose it under **Language**, or **Your browser's language** |
| Stop keys from acting, as when you speak to your computer | Clear **Keys do what buttons do** |
| Change your password | Under **Change your password**, enter **Current password**, **New password**, and **Code**, and press **Change the password**. Every other browser is signed out |
| See where you are signed in | Look under **Where you are signed in**. **Sign out** ends one, and **Sign out all others** every one but this |
| Sign out | Press **Sign out** beside your name |

## Staff

Administrators alone. **Settings** › **Staff** lists everyone with the state of their sign-in, such as **Ready**, "Invited. The link works until …", **Deactivated**, or **Name and address removed**. **Find by the start of a name or address** shows only those.

If you signed in more than 10 minutes ago, you are asked for your **Password** and a new **Code** before someone is added, reset, or activated again, a file of staff is imported, their address or roles are changed, or a platform credential is issued. Enter both, and it goes on by itself. For the next 10 minutes you are not asked again. The same is asked before you sign out another browser of yours.

### Add a staff member

1. Press **Add someone**.
2. Enter **Name** and **Email address**, tick their roles under **What they do**, and press **Add**.
3. "… is added" appears with the **Invitation link**. Press **Copy the link**, and send it to them yourself. It is not shown again once you leave the page.

If the link did not arrive, open the person and [reset their sign-in](#reset-a-sign-in) to get another.

### Enter a list of staff

For many at once, such as the invigilators of every room.

1. Press **Enter a list**, then **Download the empty list**. Write one line for each person, or for each room of someone with several:

   | Column | What to write |
   |---|---|
   | Name | Their name |
   | Email address | The address they sign in with |
   | Roles | Their [roles](#roles), with `;` between two |
   | Examination | The title of an examination that is not closed, or nothing. When several have the title, the last part of the address of its page |
   | Room | The room, or nothing for every room |

2. Press **Enter the list** and choose your file, an Excel workbook or a CSV. The page says how many lines it read; the button below it enters them.
3. The invitation links are saved to a file, `invitation-links.xlsx`, with your lines and, for each, the link and until when it works. Send each person their own link and no other, since whoever has it can sign in as them, and delete the file. **Save the links again** gives it once more, until you leave the page.

When one line is refused, nothing is taken, and the page shows each line to correct, what stands there, and what may. Someone who is here already keeps their name and roles, so a line that has others is refused, and so is one of someone deactivated.

Enter the same list again whenever you like: nobody is added twice, and new rooms are added to those a person has. To take a room away, open the person.

Each link works for 72 hours. When you hand them out in stages, enter only those of the next stage, or enter the list again shortly before. The page then says how many were given a link before and have not set up their sign-in: **Give new links** gives each of them another, and the one they had stops working. Do the same when the file was lost, or someone else may have seen it.

### Change a name, an address, or roles

Open the person. Under **Name, address, and roles**, change what you need, and press **Save**. Another **Email address** signs them out everywhere, and an invitation or reset link they have not used stops working: [reset their sign-in](#reset-a-sign-in) for another. Do so too when a link went to a wrong address: whoever got it may have set a password with it, which works until then. An organisation keeps one administrator at least who can sign in: "No other administrator can sign in yet. Make someone else one, and wait until they have set up their sign-in."

### Assign to an examination or a room

In an examination whose candidates have rooms, an invigilator or a coordinator sees and acts on only the candidates of what they are assigned to. Nobody else is bound, and neither is an administrator who is an invigilator too. Results are read and released of every room. Who is assigned to rooms alone finds no **Settings** there, and can neither publish nor close the examination: these reach every room, and ask for an assignment to the whole examination. Whoever creates an examination is assigned to all of it, until an administrator removes that.

1. Open the person. Under **Examinations and rooms**, choose the **Examination**.
2. Choose the **Room** among those of the examination, **Every room**, or **Another room** and type it. Where it has no room yet, type it, or leave it empty for every room.
3. Press **Assign**. **Remove** takes an assignment away.

Under **Rooms** on the examination's page an administrator sees who is assigned to each, and assigns them there too. Before the day, look there for "no invigilator of its own yet". Whoever is assigned to the whole examination stands once, above the rooms.

### Reset a sign-in

For someone who has lost their password or their phone, or whose link is too old.

1. Open the person. Under **Sign-in**, press **Reset the sign-in**, and confirm.
2. They are signed out everywhere. Copy the **New link** and send it to them. They set up their sign-in again as on the [first sign-in](#first-sign-in).

### Deactivate

For someone who leaves. Open the person, and under **Access** press **Deactivate**, and confirm. They are signed out everywhere, and what they did keeps their name. **Activate** lets them sign in again.

A platform credential whose secret they know goes on working. Under **Settings** › **Platform credentials**, issue another for the system that uses it, then revoke the old one.

### Remove the name of someone who left

Once nobody needs to know who a deactivated staff member was, open them, and under **Access** press **Remove the name and address**, and confirm. Nothing brings the name back, and they can never be activated again:

- What they did shows "Former staff member" with the last 4 characters of their identifier, so you still see that one person did it.
- A report they signed keeps their name until its examination is deleted.
- Someone else can be given the email address.

## Other settings

Administrators alone, under **Settings**.

| Setting | Steps |
|---|---|
| **Platform credentials**: another system, such as a proctoring service, acts here | Press **Issue a credential**. Enter a **Name**, tick **What it may do**, and set **Until when**, or leave it empty. Press **Issue**, then **Copy the secret**, and enter it in that system: it is not shown again. To stop it, open the credential and press **Revoke** |
| **Closed examinations**, which are kept until you delete them, or for the days you choose | [Have old examinations deleted](#have-old-examinations-deleted) |
| **Photos of candidates**, which those who admit candidates compare with who comes | Enter **Days each photo is held**, from 1 to 1,095, and press **Hold photos**. The days count from the close of the candidate's last examination, or from the day the photo was stored where that is later, as for a candidate who is in no examination yet; a draft you never publish counts as closed at its closing time. **Choose photos of candidates** then leads to where [they are stored](#candidates). **Stop holding photos** erases every photo at once |
| **Audit trail**: who did what, and when | It opens on the records of the day. **Show only some of it** limits them by **Who**, **What they did**, **From**, and **Until**. From a staff member, an examination, or a candidate, **More** › **Who changed this** shows that one alone; what was done to the result of a candidate stands with [the result](#read-one-result). An auditor from outside needs no account: a program with a platform credential that may **Read the audit trail** alone [writes it to a file](platform-api/audit.md) |

### Have old examinations deleted

Under **Settings** › **Closed examinations**, enter **Days a closed examination is kept**, from 30 to 3,650, and press **Delete them after these days**. The screen names the examination that goes first and its day, and the page of each closed examination names its own.

| Question | Answer |
|---|---|
| What goes for good | The examination with every answer, mark, result, and score report, whose number nobody can look up any more; and each candidate who is in no other examination and in no group |
| What stays | Tests and questions, every other candidate, and who did what, in the **Audit trail** |
| How soon | Never within 7 days after you save. The 7 days begin again with each change, also when you raise the days |
| How many days, where others check your score reports | At least as many as a report is valid: its number can be looked up only as long as the examination is kept. Where that is more than 3,650 days, keep closed examinations |
| How to know later which score reports were withdrawn | Download the [results](#results) before its day, and keep the file for as long as a report may be checked. It holds the number of each report, and of each one withdrawn; once the examination is deleted, nothing else tells them |
| How to keep one examination longer | Download its [results](#results) before its day, or raise the days for all: no examination can be excepted |
| How to stop it | Press **Keep closed examinations** |
| How to delete one examination now | On its page, press **More** › **Delete the examination**, and confirm. Its candidates stay. One that is open is [closed](#closing-and-the-report) first |

## Questions

Authors and administrators. **Questions** holds the content of your organisation: questions, the passages they are about, question sets, and tests.

### Write a question

1. In **Questions**, press **New question**, or **Write a question** when nothing is there yet.
2. Write the **Question**, a new line for each paragraph, and its **Options**, and mark the right one. Options left empty are left out. **More** beside an option moves it or removes it, and **Add an option** adds one, up to 20.
3. A question scores 1 point when the right option is chosen, and wrong answers cost nothing. [Below the answers](#below-the-answers) says how to change that.
4. Press **Preview** to answer it as a candidate would, and **Back to the question** to go on writing.
5. Press **Save the question**. When something is missing, the page says what, and each line leads to it.
6. On the page of the saved question, press **Put it in a new test**, enter the **Title of the test**, and press **Create the test**. An administrator then presses **Use it in an examination**, or an invigilator chooses the test under **New examination**, and goes on as in [Preparing an examination](#preparing-an-examination).

The buttons above a text set words in it as **Bold**, **Italic**, **Underline**, **Superscript**, or **Subscript**. A candidate who listens with a screen reader does not hear which words are bold, italic, or underlined, unless it is set to say so. Where the question turns on that, write the word itself in it too, as in: The underlined word, "rapid", means …

Until you save it, the question is kept in this browser, also when it is closed. It is deleted from it when you sign out, or when someone else signs in.

### Kinds of question

Choose the **Kind of question** first. **More kinds** holds those from **Matching pairs** on. What you have written is kept when you choose another.

| Kind | What you write |
|---|---|
| **Multiple choice, one answer** | The options, one of them marked |
| **Multiple choice, several answers** | The options, every right one marked. The candidate may be told how many to choose |
| **Statements** | The statements, and what is right of each. **Candidates choose from** changes "True" and "False" |
| **Typed answer** | **A number**, or **A word or a few**, with every spelling you accept. [Some count as the same](#typed-answers-that-count-as-the-same) without that |
| **Essay** | The question, and the **Guide for markers** |
| **Spoken answer** | The **Seconds to prepare** and **Seconds to speak**, and the **Guide for markers** |
| **Matching pairs** | Each entry with its match. **Add one that matches nothing** makes it harder. Candidates find the matches mixed, in the order under **How candidates find them** |
| **Gaps in a text** | The text. Select a word and press **Make a gap**, then choose whether candidates fill it from a list, from one bank of words, or by typing. Candidates find the choices and the words mixed, in the order you see and can change. For a word with missing letters, select only those, and tick **Show a dash for each missing character**; the row of each gap says how many candidates see |
| **Marking words** | The text. Select each word that candidates may mark, press **Mark words**, and tick the right ones |
| **Choosing a place on a picture** | The picture, its places, and the right one |
| **Placing labels on a picture** | The picture, its places, the words, and the word of each place |
| **A question in parts** | A **Text before the parts**, and 2 to 20 parts, each of a kind of its own, but no essay and no spoken answer. **Points are for** gives points for **Each part**, or for **All parts right together** |

A place is added with **Add a rectangle** or **Add a circle**. Move it by dragging or with the arrow keys, size it with Shift and the arrow keys, or enter its position in per cent. Its name is read to candidates who cannot see the picture, so it must not tell the answer.

In a list of questions, matching pairs are under **Statements or matching pairs**, both kinds with a picture under **On a picture**, gaps filled by typing under **Typed answer**, and a question in parts under the kind of each part.

A marker scores the essay and the spoken answer; every other kind is scored by itself.

### Typed answers that count as the same

What candidates type is right if it is an answer you accept, or counts as one. Add any other with **Accept another**. Where you accept numbers, the page saves nothing else. If all of them are whole, it saves digits alone, and says of `1.500`, `1,500`, or `15 cm`: "Not saved yet: write a whole number in its digits alone, as in 1500."

| Candidates type | It counts as | The page tells them |
|---|---|---|
| `jakarta`, `JAKARTA`, or `Jakarta.` | `Jakarta` | "Saved" |
| `Jakarta,` or `Jakarta!` | Not `Jakarta`: wrong | "Saved" |
| `Dr` | Not `Dr.`: wrong | "Saved" |
| `Kuala Lumpur` with two spaces in it, or one behind it | `Kuala Lumpur` | "Saved" |
| `Al-Qur'an`, or another dash for the hyphen | `Al-Qur’an` | "Saved" |
| `cafe`, or `istanbul` | Neither `café` nor `İstanbul`: wrong | "Saved" |
| `2.5`, `2,5`, or `2.50` | 2.5 | "Saved" |
| `1,234.5`, `1.234,5`, or `1 234.5` | 1234.5 | "Saved" |
| `1.500` or `1,500` | No answer yet | "Not saved yet: this can mean 1500 or 1.5. Write one of the two." |
| `2.5 cm`, `50%`, `Rp 2.5`, `½`, or `1/2` | No answer yet | "Not saved yet: write the number alone, as in 1500 or 3.7, without a unit or a mark for thousands." |

An imported question may compare a number as text without saying so in its file. The page then saves `2.5 cm` like a word.

### Pictures, sounds, and help

Put the cursor in the text where it belongs, and press **Insert**.

| Insert | Then |
|---|---|
| **Formula**, **Table** | Write it in its place |
| **Picture** | Describe what it shows, for those who cannot see it, or tick **It only decorates** |
| **Sound** | Write **What is heard**, or tick **The question tests listening**, which the page of the question then says for whoever gives [access needs](#candidates). **Candidates may play it** limits how often |
| **Video** | Press **Choose captions** and take a WebVTT file, or tick **Nothing is said in it** |
| **Help with words** | Select the words first. Give them **What it means**, translations, or a **Video in a sign language**. Candidates whose [access needs](#candidates) ask for that help read it. An examination can offer the explanations to every candidate, under [**Every candidate may turn on**](#settings) |
| **Language of the selected words** | Select the words first, such as French ones in an English question, and choose their language: they are then read aloud in it, and run in its direction. With none selected it is the **Language of this paragraph**. Words in Arabic letters are marked as Arabic by themselves; choose another language for Persian or Urdu ones. **Same as the whole text** takes the mark away. The name of the language behind the words is for you alone |

A picture, a formula, and the language of the words of an option are under **More** beside it.

A sound and a video keep what their file tells beside what is heard and seen, such as a name or a place. Take that out before you choose the file, if candidates must not learn it. Of a picture, only what it shows is kept.

A sound is an MP3, an M4A, or a WAV of at most 50 MiB, and a video an MP4 of at most 95 MiB. Prefer MP3 or M4A, which take about a tenth of a WAV: a test whose files take more than 128 MiB together [cannot be exported whole](#export-or-delete).

### Below the answers

Leave as it is what a question does not need:

| Field or row | What it sets |
|---|---|
| **Points** | What the right answer gives, or the most a marker gives |
| **Topic** | A word to find the question by, such as Algebra. A test can show candidates their score on each topic |
| **Explanation** | Why the answer is right. The test and the examination say when candidates read it |
| **Wrong answers** | With one right answer: what a wrong one costs, or points of its own for each option. Before the start, candidates read in which sections a wrong answer can cost points |
| **Points are for** | With several right options, words, or places: **The whole answer**; **Each right one**, where each wrong one takes as much away; or **Each right one, and wrong ones cost nothing**, where candidates choose at most as many as are right |
| **Counts as** | Shown where a question has several answers. A text with ten gaps is one question, unless you tick **Each answer is a question of its own**: candidates then read Questions 11–20, and it counts as ten. An imported question may state another number, which the row shows and keeps until you tick it |
| **Look** | Such things as letters before the options, or the side on which words stand |
| **Instructions** | What candidates read before the question |
| **Language** | The language of the question, when it is another than yours. That of some of its words is under [**Insert**](#pictures-sounds-and-help) |

### Questions about a passage

1. In **Questions**, press **More** › **Write a passage**. Enter its **Title**, which candidates do not see, and the **Passage**, and press **Save the passage**.
2. On its page, press **Add a question** for each question about it, or **Paste questions** for those you have in a document or a spreadsheet, as [below](#paste-questions). Candidates see the passage with each of them.

### Correct a question

Open it, press **Change it**, and then **Save the change**. The question has a new version, and its page says what still has the one before:

| On its page | What to do |
|---|---|
| **Use the corrected question** names each published examination with an earlier version, held or still to come | An administrator presses **Rescore**, or **Use version …** where nobody has started. The answers of everyone who has started are [scored again](#rescore), and whoever has not started gets the corrected question |
| **For the next examination** names the tests and question sets with an earlier version | Press **Change the test**, and save it. A test that takes the question from a set follows the set: press **Change the set** first |

An administrator's first page does not name the published examinations that wait for this: if you are not one yourself, tell one which question you corrected.

An examination that is not published yet names the question on its own page. There, **Use the correction** changes the test for you. It does the same for a passage or a question set that was changed. A question that the test takes from a set follows the set: the button opens the question's page, where you press **Change the set** first. A test that was imported or made from a template keeps its points: a question or a set that gives other points since is not taken, and the page names it. It also names a question whose points could not be compared: check that it gives the same as before. Where the test uses a file of its package, such as a picture in its instructions, the page says so: correct the question in the program the test came from, and import it again.

When somebody imports an older package, a question can go back to an earlier version, with the key it had then. The page names it under **Put back to an earlier version since**, with both versions, and **Use the correction** leaves it as the test has it. Press **Use the earlier version again** only if the earlier version is right. If **Use version … of the test** would bring it, the page says so beside the question: see which version is right before you press it.

A corrected passage is shown in tests made or changed from now on. An examination that is published goes on with the version before, until an administrator takes it over:

1. On the passage's page, **Use the corrected passage** names each such examination. Press **Use version …**.
2. Press **Use the corrected passage**, and enter why.

Whoever begins from now on reads the corrected passage. Whoever has begun or finished keeps the one they began with, also in their review, and no score changes. The second step stores a new version of the test, so it needs the role **Author** too: without it, an author first presses **Change the test** and saves it. If a question about the passage was corrected as well, take both, or whoever begins reads the new question beside the old passage.

A question taken out of a question set, another order, or another time limit does not reach an examination that is published. Its page says so: press **Make another like this** for one that has the change.

Whoever has started keeps the question as they saw it: its text, its options, and its pictures. Once the examination is rescored, the right answer, the explanation, and the guide for markers are the corrected ones, also in results that candidates have read before. Only someone in the middle of an examination that shows explanations after each question still reads the old one there, until they finish.

A question without a right answer is not corrected: [everyone gets its points](#rescore).

### Write another like it

On a question's page, **More** › **Make another like this** opens a new one that starts as this one stands, as for a variant with other numbers or a translation. Change what differs, and press **Save the question**. It is a question of its own: a change of one leaves the other as it is.

### Paste questions

1. In **Questions**, press **Paste questions**.
2. Copy the questions from a document or a spreadsheet, up to 200 at once, and paste them in **Your questions**. Most papers can stay as they are: what is read stands below. Of messages copied from WhatsApp Web, the sender and the time before each are left out.
3. Look through what was found. Press the row of one, **Question …**, to see it as candidates will, with the letters of its options, each right one chosen, and its explanation. The first is open, and so is each that lacks something. Where it says **No answer line** or **Answer not clear**, choose **The right option** or, where several are right, name them in **Your questions**. Of a table, choose the column of each statement that has no clear answer. Where it says **No points for** an option, enter them. Where it says **Answer not clear** beside points, correct the answer line in **Your questions**. Where one option or statement **reads the same as** another, change one of them in **Your questions**. Where options **have their letter twice**, since another option of their row has none, take it out in **Your questions**, unless it is the initial of a name. Where it says **Scores another way than its section**, change its answer line there, or take the question out. What is under **Not read as questions** is not saved: correct it in the text above.
4. Enter the **Points for each question**, and a **Topic** to file them all under. **Points** in the row of a question gives that one others.
5. Compare the right answers, which stand above the button, with your own key, and press **Save … questions**. If the connection is lost, press **Save the other …** once it is back: none is saved twice.
6. A question that lost something is listed under **Saved without a part**, also when you return to the page in this browser. Open it to see whether it can be answered without it, or press **Put aside**. The list goes when you sign out.
7. **Put them in a new test** begins a test that has them in this order: enter its title, and go on as [below](#assemble-a-test).

| Of a question | How it stands in your document |
|---|---|
| Text | With its number, if it has one |
| Options | 2 to 20, each behind its letter, such as "A.", "a)", or "(A)": on lines of their own, beside one another, in columns, or behind the question. A question is not read where a letter within its options may begin one, as in "C. bacteria E. coli" before option D: leave out that full stop, and write it once the question is saved. Nor is it where a tick stands beside an option, or a page number between two: remove these |
| A sentence whose mistake is asked for | With a letter in brackets before, behind, or beneath each underlined part, three or more: "He [u]go[/u] (A) to [u]school[/u] (B) [u]by[/u] (C) bus." The underlined parts become the options, and the sentence stays whole. Where nothing shows which words are marked, as in a text from a chat or a PDF, the options are the letters alone, which the answer still fits, and the question says so: underline the parts to have their words as options |
| Right answer | On a line such as "Answer: B", "Key: B", or "The right answer is B". The words of the option may stand in place of its letter, as in "Answer: Mars". "Answer: A, C" makes it a question with several answers. Another word beside it, as in "Student answer: B", leaves it not clear. An answer stands beneath its question: where yours stand above, none is read. The answers may also stand together after the questions, each with the number of its question: "Answers: 1. B 2. A", or a line or a table row for each, or a table with the answers in a row beneath the numbers. Where each part of your paper counts from 1, write its heading, such as "A. Multiple choice", above the part and above its answers: answers that may be of two parts are left out |
| A part to match, such as "B. Matching" | It is not read: write it as **Matching pairs** in the editor. |
| Points of each option | In place of the letter, such as "Answer: A5 B4 C3" |
| Statements that are each judged, such as true or false | In a table: a row of headings, such as "Statement", "True", and "False", and beneath it a row for each of up to 20 statements, after its number if it has one. Beside them stand 2 to 5 columns with a box or a letter to circle, or one that says "True / False" in each row. Tick the right cell of each, or end with a line of the answers in their order or by their numbers: "Answer: True, False, True", "Answer: T, F, T", or "Answer: 1. T 2. F 3. T". The answers may also have a column of their own, headed "Answer". A cross is taken for a tick only where the table has no tick |
| Explanation | On a line before or after the answer that begins with "Explanation:", "Pembahasan:", or "Penjelasan:". It may take several lines, and ends at the next number, or at an empty line where your questions have no numbers |
| Essay | Without options. Its model answer stands in place of the letter, such as "Answer: Its dust holds iron oxide.", in as many lines as it takes: it becomes the **Guide for markers**, which no candidate reads. A question without options that has only an explanation is an essay too |
| Pictures | From Word and LibreOffice Writer they come with the text in Chrome, Edge, and Firefox. In any browser, one that you copy on its own goes where the cursor is. The text shows its place, such as "[picture 1]", which you move as you do words. In the row of its question, enter the **Description of the picture**, for those who cannot see it, or tick **It only decorates** |
| Bold, italic, and underlined words and punctuation | They keep their look. In **Your questions** they stand between marks, as in "the word [u]rapid[/u]": [b] for bold, [i] for italic, and [u] for underlined. You can write such marks yourself. A look that a whole question or a whole option has is left out, so that a right option in bold does not give itself away: write a question whose options differ in their look alone in the editor. Spaces that are underlined to be written on become "____" |
| Words struck through, in a colour, or highlighted | They lose that look, and their question says so. They stand between [strike] or [colour] and the mark that ends it: write [u] and [/u] in its place to have them underlined |
| Raised and lowered characters | They are written as in "m²" and "H₂O", or between [sup] and [/sup], or [sub] and [/sub], where no such character exists |

In a spreadsheet, or a table of your document, each question has a row. Copy the headings above them too: a table is read by its headings, and not without them. One of essays needs no more than "Question" and "Answer".

| No | Question | A | B | C | Answer | Explanation |
|---|---|---|---|---|---|---|
| 1 | Which planet is red? | Venus | Mars | Jupiter | B | Its dust holds iron oxide. |

A column that is headed otherwise, such as "Level", is left out, and stands under **Not read as questions**. The answer is the letter of the option's column, or its number where the headings are "Option 1", "Option 2", and so on. An answer that may be the first letter of an option instead says **Answer not clear**: "T" and "F" beside "True" and "False", "B" beside "Benar" and "Salah", and "C" beside "Cold", "Warm", and "Hot" in several rows, unless another question with the same options has an answer that is the first letter of none, such as "A". So does one that is all that another option says, as "A" is beside the blood groups O, A, B, and AB, where no other answer in the sheet shows that letters of columns are meant. In a document, where the options have their letters beside them, only the first two say so.

A table of statements is not read where it has a column for something else, such as reasons, or where a row says something else beneath "True" or "False": take that out of it. Its question gives its points only when every statement is right, until you choose **Each statement** at **Points are for** in its editor.

A formula comes as text on one line, such as "1/3", with "[formula]" behind it, and its question says so: once it is saved, write the formula there in its editor. Where a picture or a table was left out, the text says so without a number, such as "[picture]", and so does its question. Copy that picture on its own, and paste it over "[picture]". What a review of your document deleted, what it hides, and its comments stay behind.

### Import a package

1. In **Questions**, press **More** › **Import a package**, or **Import a package** when nothing is there yet.
2. Press **Choose a file**, and choose a QTI 3 package: a ZIP file of at most 128 MiB. A package of QTI 1.2 or 2 is refused: convert it first.
3. Press **Import**. A large package takes some minutes: keep the page open.
4. "… imported." lists **What was in it**. Or nothing is stored, and **What to correct in the package** names the **File**, **Line**, **Column**, and **What is wrong** of each fault. Correct the package where it was made, and import it again.

**… to check**, above the rest, lists what was stored and will not work: a question on which nobody can score, whose key has an answer that nobody can give, or that comes with a calculator or a document, which Provatia does not show to candidates. Open it to read what is wrong.

What an imported test itself says at its end, such as who has passed, candidates read above their answers, and only where the examination lets them read these.

Where an imported test takes points by rules of its own, the page before the start may not say whether a question left unanswered takes some, or, of an unusual rule, that anything does: tell the candidates yourself.

**Are these the same questions?** is asked where the package has names, such as `q1`, that are in use here for something else, since many authors number their questions from 1. Nothing is imported yet. Compare **In the package** and **Here**, and choose:

- **The same questions, in another version**, for a package that was corrected since.
- **Other questions, which only have the same names**, for a package from somebody else, or for another subject. Enter a **Name of the package**, which then stands before each name in it. To correct such a package later, enter the same name: you are asked once more, about the questions of that name, and now choose that they are the same. To find the name, open one of the questions imported with it, and read its **QTI identifier** under **QTI document**: `Kings-q1` is the question `q1` of a package named "Kings". A space in a name becomes "-", and a name that begins with a digit gets "_" before it.

Titles such as "Question 1" do not tell: two packages of different subjects can both have them. Then open what is **Here**, and compare it with the question in the package. It opens in a new tab, so that the file stays chosen.

The wrong choice mixes them up: an examination would then offer you somebody else's question as the correction of its own. Where a package cannot take a name, **What to correct in the package** says where its test names a section by the section's own identifier.

One answer holds for the whole package. Two tests of one name, such as `assessmentTest`, that share a question have no right one: as others, that question is stored a second time, and a correction of the one does not reach the other; as the same, the second test becomes a new version of the first. Give the second test a name of its own where its package was made, and import that: the question they share stays one.

A package imported again gives a new version to each question that changed, also where only its passage or a picture did; the others stay as they were. A package with a changed passage has to bring every question about it, or a question left out keeps the earlier passage. Examinations [keep the version they were given](#change-a-test).

**… put back to an earlier version** stands first where the package is older than what is here: it undid a change made since, such as a corrected key or passage. Press **See version …** to see the version it replaced, and make it again where it was right.

### Exchange questions

A test that was imported or made from a template keeps its parts, times, and scoring, and takes other questions in the places it has.

1. Open the test, and press **Exchange questions**.
2. Press **Exchange** beside a question, find another, and press **Use**. It must give the same points, also for a wrong answer. A question that was corrected since offers **Use version …** there.
3. **Put back** returns the question that stood there.
4. Press **Save version …**. Examinations already made [keep the version they have](#change-a-test).

A passage that was corrected since is named above the button, and the version you save has it, also where you exchange no question. A question set stays as it is in the test. Where a test uses a file of its package, such as a picture, or is too large, its page says that its questions cannot be exchanged: change it where its package was made, and import it again.

### Preview

1. Open a test or a question, and press **Preview**. It shows what a candidate sees; nothing you answer is kept.
2. Answer as a candidate would. At the end, "You have reached the end." appears.
3. **Start again** begins anew. Where the questions read values that an examination gives them, **Set the context**, then **Start**, tries some.

### Make a test from a template

A template has the parts, times, and scoring of a well-known test, and none of its questions: those are yours.

1. In **Questions**, press **New test**, then **From a template**. Find one by its group, or enter a word such as "physics", and open it. Templates are named by what a test is for, not by the name of a test. **Estimated scores** names the scores that are not computed as in the original test.
2. Enter the **Title of the test**.
3. Press **Choose** beside a section. A **Page of instructions, already in place** needs nothing from you. Add **Questions** one by one, or **Add all … shown**, add a whole set from **Question sets**, or press **Paste questions**, which puts them in this section once they are saved.
4. The line above says how many points the section has of those it asks for, and what is missing. Where a section has **Free places**, each takes one question of the points it names. A question also has to score as the section does: where the section says "a wrong answer costs 1 point" or "each option gives 1 to 5 points", so must its questions. One that does not says what it must give, in place of **Add**: open it in **Questions**, change its points, and come back. An essay, or a question with several right options, cannot score as some sections do: add another instead. Press **Done**.
5. Press **Create the test**. If something is missing, the page leads you to it.
6. The test is ready for [an examination](#preparing-an-examination), which has the cohort scores of the template without your entering them. Its questions can still be [exchanged](#exchange-questions).

What you chose stays in this browser, also when it is closed, until you sign out. To work on a section with a colleague, or on several devices, [make a question set](#share-questions-between-tests) and add it to the section.

### Assemble a test

1. In **Questions**, press **New test**, then **From scratch**.
2. Enter the **Title of the test**, and a **Time limit** if it has one, such as 100 or 42:30.
3. Find each question by title and press **Add**, or **Add all … shown**.
4. Put them in order with the arrows beside each, or with **To a number**.
5. Press **Create the test**.

Candidates then get every question in this order, move freely between them, get a score out of 100, and read that score alone in their result. Two rows under the questions say so, and open to change it:

| In **Settings of the questions** | What it sets |
|---|---|
| **Shuffle the questions anew for each candidate**, **Present only some of them: how many** | Which questions each candidate gets, and in which order |
| **Candidates may write a comment** | They can leave one with each question |
| **Tries at each question**, **Every question needs a complete answer** | Asked where candidates read explanations after each question: how often they may press **Check my answer**, and whether that, and in order **Next**, waits for a complete answer |

| In **Settings of the test** | What it sets |
|---|---|
| **How a candidate moves through the test** | **Freely**, or **In order** without a way back |
| **Score of the test** | **Out of 100**: 26 of 35 points give 74.29. **Points** adds the points up, which a test needs when one of its imported questions does not say how many points it gives at most. Where a section then gives each candidate some of its questions, of different points, the screen says how far their full scores are apart |
| **Score to pass, out of 100**, or **Points to pass** | The pass mark, such as 75. Candidates then read whether they passed |
| **Scores candidates see** | **The total**, **The total and each section**, or **The total and each topic** of its questions. A test with a pass mark can show **Only whether they passed** |
| **When candidates read explanations** | **After the test** leaves it to the examination. **After each question** shows them during the test, as candidates press **Check my answer**, which a question without an explanation does not have |
| **Least time** | How long nobody can end the test |
| **Instructions** | What candidates read with every question |

**Add a section** divides the test. Each section has a title, which candidates see, and questions of its own; **To another section** beside a question moves it. **Settings of the section** then stands in place of **Settings of the questions**, and holds more:

| In **Settings of the section** | What it sets |
|---|---|
| **Candidates cannot go back to the section before** | The section opens once the one before has ended |
| **Time limit of the section** | How long candidates have for it |
| **Points to pass this section** | Whoever has fewer does not pass the test. Before the start, candidates read what each score asks for, and with the total they read the score of this section |
| **Instructions** | What candidates read with every question of the section |

### Change a test

Open an assembled test and press **Change it**, then **Save version …**. Of a test that was imported or made from a template, only [the questions are exchanged](#exchange-questions).

A published examination goes on with the version it has, with its time limit, order, and instructions, even before anybody has started. The page of the test names each under **Examinations that keep an earlier version**:

| What you changed | What to do |
|---|---|
| The scoring, a question, or a passage | An administrator takes it over, as after [a correction](#correct-a-question) |
| Anything else, such as the time limit | Press **Make another like this**, and publish the new examination. Close the first: its page then [enters everyone who has not taken it in the new one](#enter-candidates-in-another-examination) at once, with new codes |

### Share questions between tests

1. In **Questions**, press **More** › **Make a question set**. Enter the **Title of the set**, add its questions, and press **Save the question set**.
2. In a test, press **Add a question set**, and add it.

A test keeps the version of the set it was made with. After a correction of the set, change the test and save it.

### Export or delete

On a test or a question, **More** › **Export** downloads it. **More** › **Delete** deletes what is open with every version of it, once confirmed; what an examination, a test, a question set, or a question uses is not deleted, and its page names what uses it. **More** › **Export some questions** in **Questions** exports up to 1,000 questions together. An export holds at most 128 MiB: of a test with more, export its questions in several parts.

### Keep questions secret until the day

An author or an administrator can open every question of their organisation, with its right answer. Where few may know the questions before the day, one organisation writes them, and another holds the examination. The [operator](operating.md#organisations) creates both; whoever works in both has an email address for each.

1. The authors write in the first, and assemble the test there. Where they may not know each other's questions, each group of them has an organisation of its own, and the test is assembled where their packages are imported.
2. In the second, where nobody is an author, register the candidates in a [group](#candidates) beforehand.
3. Shortly before the day, open the test in the first, and press **More** › **Export**. The file holds every question with its right answer: hand it over as you would the printed papers, and delete it afterwards.
4. In the second, an administrator [imports the package](#import-a-package), tries the test out in a [preview](#preview), and makes the examination.

Should a question become known outside, **Settings** › **Audit trail** names who had it, in each organisation. Under **What they did**, choose **Read a question or a passage**, **Started a preview**, **Exported content**, or **Imported a package**. Who reads the same question again within an hour is named once.

## Candidates

Invigilators, coordinators, and administrators. A candidate is registered once, and entered in any number of examinations.

| To | Do |
|---|---|
| Register many | **Candidates** › **Enter a list** takes [the list your school has](#enter-a-list-of-candidates) |
| Rename those whose number is somebody else's here | The page names each before it enters them, such as "Budi Santoso becomes Siti Aminah". Tick **Rename … candidates** only if they are the same people: every result of theirs then shows the new name. If not, give them other numbers, such as with the year in front |
| Register one | **Add a candidate**: enter **Name** and **Number**, such as a student number, and press **Add** |
| Tell the candidates of several schools apart | Begin each number with the school, such as `SMA1-0001`. Then type `SMA1-` into the search of **Candidates**, or of an examination's **Results**, to see that school alone |
| Gather a class | **Groups** › **New group**: enter **Name**, press **Create the group**, then **Add candidates** |
| Rename or delete a group | Open the group. **Name of the group** changes its name. **More** › **Delete the group** deletes it, and leaves its candidates and their examinations |
| Correct a name or a number | Open the candidate. Under **Name and number**, change it, and press **Save**. A score report that shows the earlier one is withdrawn, and issued again |
| Give access needs, such as more time or larger text | Open the candidate. Under **Access needs**, open **Change the access needs**, choose what they need, and press **Save the access needs**. The page then says it in one line, such as "Half as much time again, larger text". For the wrong candidate, press **Undo**. Every examination they start from then on follows it, but where one gives them a **Time of their own** for a time limit, that counts in place of the time here. The page names each such examination, and each in which everyone may have to stop before their time is over: whoever may change its settings can move **Everyone stops at** |
| Prepare for a candidate who listens with a screen reader | Choose **Uses a screen reader** as above, on from the start: each recording that would start by itself then waits until they press **Play**. The time of the question runs meanwhile, so give more time too: as a share, such as half as much time again, since minutes alone lengthen neither the time to prepare a spoken answer nor the time to speak, whose first seconds go to what the screen reader says of it. **Reading aloud** is another support, by a voice of the browser, and a candidate has one of the two |
| Take the needs from another system | Under **Access needs**, open **PNP document**, and add the XML file of at most 64 KiB that the system gave. It replaces the needs there, and the page names what the form has no field for. That stays when you change the needs |
| Prepare for a candidate who cannot see pictures | Choose a test without questions that ask for a point on a picture, for an object to be placed on it, or for a drawing, which an imported test may hold. They rest on sight: a screen reader says where the cursor is, and not what the picture shows there. The kinds that this editor offers under **On a picture** name each place |
| Store the photos of a class, where photos are held | Name each file after its candidate's number, such as `2027-0042.jpg`. **Candidates** › **Photos** › **Choose photos** takes up to 500 at once. The page shows each face above a name, and names each file it leaves out, with the reason. Compare them, then press **Store … photos**. Back on the first page, **Without a photo** names those in an examination that is not closed yet who still have none |
| Store one photo, or remove it | Open the candidate. Under **Photo**, press **Choose a photo**, then **Store the photo**, or **Remove the photo** |
| Give a person a copy of what is held about them, as an administrator | Open the candidate, and press **More** › **Download everything about them**. The ZIP file holds their name, their photo, their needs, what happened in each examination, and their answers, marks, results, and uploaded files. The results of an examination are in it once they are released. Read it before you hand it over: the comments of markers and the reasons of staff are in it too |
| Erase a candidate, as an administrator | Open the candidate, press **More** › **Erase everything about them**, and confirm. Their photo, their access codes, what was written down about them, and their answers, marks, results, and score reports go too, and a test they have open ends without a result. The scores and ranks of everyone else stay as they are, and so does who is within the cut: a rank still counts the candidate, without a name, and the list of results has a gap there. [Cohort scores computed again](#withdraw-a-result), later counts of how a question was answered, and the attendance in the report leave the candidate out |

### Enter a list of candidates

1. In **Candidates**, press **Enter a list**, then **Enter the list**, and choose your file, an Excel workbook or a CSV. It needs a number and a name for each candidate, in columns called **Number** and **Name**, or as schools call them, such as "NIS", "NISN", "Nomor Peserta", and "Nama Siswa". A column such as "Kelas" or "Rombel" gives the groups, with `;` between two. A title may stand above the columns, and others beside them. If you have no list yet, **Download the empty list** gives one to fill in. A number of more than 15 digits has to stand as text: a spreadsheet keeps no more digits of a number, and shows it as "3.27301E+15". The page refuses such a line. Format the column as text, then type or paste the numbers again. Do the same for a class such as "7-1", which a spreadsheet takes for a date. Look too whether the numbers of 16 digits or more in a CSV end in 0: a spreadsheet may have put it in the place of the digits it lost, and the page cannot tell.
2. The page shows the first lines and the last as they were read, so that a total below the names is seen, with what your file calls each column, and names each column that was not read. It also says how many of the lines the file hides, as a filter does: they are entered too. Of several numbers it reads the school's own before the NISN. To have another one read, write "Number" above it in the file, and choose the file again. Of a workbook with a sheet for each class it reads the first. To enter the next, move that sheet to the first place, save, and choose the file again.
3. The page also says how many candidates are new. The button below it enters them.

A number already there takes the groups of its line and leaves any other, also one you put together by hand, and keeps those it has where the list has none. One refused line holds back the whole list, as [with staff](#enter-a-list-of-staff).

## Preparing an examination

Invigilators, coordinators, and administrators. **Examinations** lists them under **Now**, **Next**, and **Done**, each with the one thing it needs next, such as **Finish it**, **Share the codes**, **Watch over it**, **Mark**, or **Release**. An open examination whose candidates enter with their code alone stands last under **Now**, with **Share the codes** until the first has entered, and then with its **Results**, unless a key may be wrong.

### Create it

1. In **Examinations**, press **New examination**, or the key N.
2. Complete the sentence "Give … to …, … at …, for … . Once released, they see … ." Press **which test** and choose the test; under its title stands who made it and when, which tells two of one title apart. Press **whom** and tick one group or several, or press **Choose all … groups**. Of ten groups or more, **Find a group by name** shows the ones you mean, such as "XII-". Without any group yet, the choice leads to where a list of candidates makes them. Or press **Choose later**. The day, the time, the length, and what candidates see are filled in; press one to change it. For an examination that opens at once, choose today as its day, and **Now** as its time. In place of a length, **Until the end of** takes a last day, as for a practice test open for months. Below stands until when candidates can start, and what ends the test for them. Where the test has no time limit, tick "Let everyone stop …" there, or the examination stays open until the last candidate has finished.
3. **More settings** holds the rest, but for cohort scores; most examinations need none of it. See [Settings](#settings).
4. Press **Create the examination**. Its page opens, "Not published, so nobody can enter."

What you entered stays while the page is open, and comes back if you return. Until it is published, **More** › **Delete the examination** on its page deletes one you do not need.

### Enter its candidates

1. On the examination's page, press **Add candidates**, or open **Candidates**.
2. To enter many people at once, press **Download the empty list**, or **Download the list** once some are entered, write one line for each candidate, then press **Enter the list** and choose your file, an Excel workbook or a CSV. Its columns are the number, the name, the room, and what the test needs, such as "Nilai SKD", with `-` for a candidate who has none. The list your school has will do too, as [for candidates](#enter-a-list-of-candidates). Whoever is not registered yet is registered too. Classes are not read here: to choose a class or hand out its codes, enter the same file under **Candidates** as well. Where a line needs correcting, nobody is entered yet, and the page names each such line. If the examination has rooms already, the page names those of your file that are new. Look there for a name spelt otherwise: it would be a room of its own, open at the examination's times. It also names those that differ in capitals or spaces alone, such as "Lab 06" and "lab 06", in your first file too.
3. To add people who are registered already, type the start of a name or number in the search field. Under **Not entered yet**, press **Add**, or **Add all … shown**. **Add a group** enters a whole group.
4. To enter a group or a candidate in a room, choose the **Room** where you choose them, or **Another room** and type it. The first room of an examination is typed, or added under [**Rooms**](#hold-it-in-several-rooms), by whoever created it or is [assigned](#assign-to-an-examination-or-a-room) to it, or by an administrator. Whoever has no room is divided among them there. If you are assigned to a room alone, it is chosen already, and also takes those whom your list gives no room.
5. Press a candidate for their own page in the examination, and **Save** there what you change:
   - their **Room**;
   - the **Parts they chose**, where the test lets each candidate choose. They can be changed until the candidate starts;
   - a score from elsewhere that the test weighs, such as "Nilai SKD". Administrators enter it, before the test or after it, and the results are computed again. For a candidate who has none, such as one without an interview, tick **No …**, with the name of the score, under **Has no such score**: their result then waits for none. The list shows it at the end of the row, or **None yet**. Once the results are released, the page asks **Why it changes**;
   - **Time of their own**, in minutes added to the test, or to a part or section that has a time limit of its own. They count in place of what the candidate's access needs add, also where that is more, and the page says what it is: a rule may set a candidate's time itself, as SKD CPNS sets 130 minutes in place of 100 for a candidate who is blind, where half as much time again would give 150. Where everyone may have to stop before that time is over, the page says so once it is saved. Once the attempt has started, press **More time** instead, under [Help one candidate](#help-one-candidate).

While someone has no score that the test needs, the list says how many, and **Show only them** shows them. **Download the list** gives a workbook of the candidates shown. Enter or correct the scores there, then **Enter the list** again: the page shows what changes, from what to what, before the button below it changes them. If a colleague changed one of these candidates meanwhile, the button changes nothing, or, of more than 1,000 candidates, only those before that thousand: the page says how many, and shows what the list would change now. An empty cell changes nothing.

On the page of a candidate, **Take out of this examination** takes them off a draft, and stops their code once it is published. **Reinstate** brings them back. Once the examination is closed, you [withdraw them from their result](#withdraw-a-result).

### Settings

**Settings** on the examination's page changes them. Those that can no longer change stand below the others with their values, under "What stays as it was published" or, once it is closed, "What stays as it was at the close".

| Group | Setting | What it does |
|---|---|---|
| At the top | **How often each may take it** | From 1 to 10 attempts |
| | **Opens at**, **Nobody starts after** | Who has started goes on until their own time is over, until they finish a test without a time limit, or until everyone stops. Changed once the examination is published, they leave the slips printed before with the former times: its page then offers **Print … again**. Set earlier, the end takes a further attempt, and the choice to cancel a result, from whoever still has it: the settings say from how many. Tell them |
| | **Everyone stops at** | Ends every attempt at one time, whatever is left, more time and breaks included. Where somebody's may not fit, the examination's page says so until it closes, with the end that would be late enough, also where the time was given or the end set earlier after you published it. Without it, an examination of a test without a time limit stays open until the last candidate has finished |
| | **Most minutes of breaks, for each candidate** | For those whose [access needs](#candidates) let them take breaks. The test goes on by itself once these minutes are used up. Empty for no limit |
| **Safe Exam Browser** | **Taken in Safe Exam Browser** | [Its keys and its configuration](#take-it-in-safe-exam-browser), and the [quit password](#quit-password) |
| **Admission** | **Who lets candidates in** | **An invigilator, who checks each**, or **Their code alone, as they enter it** |
| | **Minutes after which the start code changes** | From 5 to 120. Candidates then start only with the [start code](#start-code). Empty for none |
| | **Device check before Start** | **None**; **Sound: they hear a sample sound**; or **Sound and microphone: they also record their voice and hear it played back**. A new examination starts with the one that fits its test |
| **The question screen** | **End only once every question is answered** | Until then, it ends at a time limit or when everyone stops, where there is one |
| | **Minutes left when candidates are warned** | The time shows itself then |
| | **Every candidate may turn on** | The supports of [access needs](#candidates), in the same words: **Larger text**, **High contrast**, **Reading aloud** or **Uses a screen reader**, and, under **More supports**, the others. A candidate turns one on once the first question is shown, too late for a recording that starts with it |
| | **Each part opens and closes at its own time** | Times for each part of the test |
| **Marking** | **Who marks each response** | **One marker** or **Two markers**, with **How far the two marks may be apart** and **The score the two marks give**. Marks further apart need a third person with the role Marker, who decides |
| | **Choose who marks it** | Every marker does, until an administrator [chooses some of them](#choose-who-marks-an-examination) |
| **Results** | **Candidates see their result** | **Once you release it, after the close**, or **As soon as they end**. An invigilator chooses the second only for practice: **Their code alone, as they enter it**, and with the solutions only if they are also an author |
| | **Candidates may cancel their result** | They keep or cancel it as they end, until the close |
| | **Once released, candidates see** | **nothing**, **their score**, **their score and answers**, or **their score, answers, and the solutions**. An imported test may not allow its solutions to be shown: the screen then says so |
| | **Candidates see the solutions and explanations** | Asked where they see their result as they end: **From the close**, or **With their result**, for practice alone: whoever has finished can tell others the answers |
| | **Candidates read the marker's comment** | With their result, the comment of each mark that their score comes from. Of two marks, that is the higher one, or both where they are equal or their mean counts; after a third mark, that one alone. A comment written before you tick this never comes with it |
| | **Rank**, **Entries within a cut pass to the next stage** | Ranks the entries of every room together, by up to 5 scores, and marks a cut. The list of results shows the first of these scores beside each rank. A rank follows each new result within 30 seconds, and a candidate whose score has just changed has none until then. It is the rank so far until the examination is closed and every result that will be ranked is there, for staff and for candidates, and only then does anybody read who is within the cut. Candidates who see their result as they end see the rank so far with it. Of several attempts the last ranks a candidate, or the first where they see the solutions with their result. Where the test has a pass mark, choose **Passed** under **Only results for which this score is true**: with **Any result**, a candidate who did not pass can be within the cut too. For a rank within each formation, make one examination for each |
| | **Issue each final result as a score report** | A signed report the candidate downloads and you [print](#print-the-score-reports), which anyone checks by its number. Another title of the examination withdraws those issued so far, and issues each again. Turned off, it leaves them valid until something they show changes |
| **Cohort scores** | **Change the cohort scores** | Scores computed over every candidate after the close, for an administrator, or an invigilator who is also an author. A test made from a template brings its own. A standardised score, as in a tryout of UTBK, compares the candidates of one examination alone, and among fewer than 30 says little, while the same answers give another score in another: hold the sessions you compare [in one](#hold-it-in-several-rooms). An ability, as in TKA, rests on the answers of the candidate alone and on the discrimination and the difficulty that each question declares, without the constant 1.702: it is the likeliest value from -4 to 4 of a two-parameter logistic model, before which abilities are normally distributed around 0. It takes questions that are right or wrong, and nothing between. For an imported test, choose the JSON file that came with it: the screen shows its scores and what they change before you press **Use these scores**. Such a file holds: `[{"method": "standardised", "source": "PU_RAW", "mean": 500.0, "standard_deviation": 100.0, "target": "PU_STD"}]` |
| **Score board** | **Show the score board** | A public page of released results by entry number, without names. It needs results that candidates see **As soon as they end** |

Only an administrator, or an invigilator with the role **Results** too, lets candidates cancel, issues score reports, and shows the score board. To anyone else the screen shows how these stand.

### Take it in Safe Exam Browser

Safe Exam Browser, installed on each computer, shows candidates the examination and nothing else.

1. Before you publish, tick **Taken in Safe Exam Browser** in the settings, and press **Save the configuration**.
2. On one computer of each kind that candidates use, read the key of that file under "Exam": on Windows in the SEB Configuration Tool, which is installed beside the browser, and on a Mac in the browser's own settings. Save nothing there, as a file saved again has another key.
3. Enter each key under **Browser Exam Keys**, one a line. Each version has its own, and so have the browser for a Mac, for 32-bit, and for 64-bit Windows. You can add one until the examination closes. Take none out while somebody writes in its version: they are paused at once, and go on only in a version whose key is listed, once you resume them. After a change of the test or of the device check, save the configuration again and read its keys anew.
4. On the day, open the file on every computer before the candidates come, and answer what it asks the first time. Windows may ask about the location, which you can refuse. A Mac asks twice for the microphone where the examination records: allow it both times.

The browser does not open in a virtual machine, nor, on Windows, over Remote Desktop or beside a second screen. Where a candidate reads "This Safe Exam Browser was not opened for this examination.", open the file on that computer. "This examination does not accept this version of Safe Exam Browser." means that its key is not entered.

### Publish it

Publishing gives each candidate an access code, and fixes some settings for good.

1. On the examination's page, read what stands under "Once published, this can no longer be changed". **Change the settings** corrects it.
2. Press **Publish for … candidates**.
3. Where the examination shares questions with another, the screen names it, with when it opens, and asks once more. A question that was annulled there is faulty: [correct it](#correct-a-question) or exchange it first. The screen also names each question, passage, and question set that was corrected while this test still has the version before: press **Cancel**, and on the examination's page **Use the correction**. The examination then has a new version of the test. If the test was changed in another way since, the page says so too: press **Use version … of the test**.
4. "Published. Each candidate has a code." appears.

Where a section gives each candidate some of its questions, and these are worth different points, the page says before that "Candidates' papers are worth 18 to 23 points.", for example. Who draws those of few points can then reach fewer. Press **Score out of 100**, and everybody's full score is the same. This needs the role Author too. It does not even out how hard the questions are: put easy and hard ones in sections of their own, and draw from each. Drawn together, chance decides who gets the easy ones, and so who passes or ranks higher. The page says so wherever a section draws and the examination has a rank or a pass mark, also when all questions give the same points.

A question that turns out wrong can still be [corrected](#correct-a-question), before the day and after it.

With no candidate yet, press **Publish without candidates** instead, as for a test sold to [one buyer after another](#sell-one-place-after-another).

If the test cannot be shown to candidates, the screen lists why. Where it lets another service choose its questions, enter that service's details under **CAT engines** and publish again. The service is not told who has taken the test before, and may choose the same questions for them: for a second attempt, use a test with other questions.

### Make another like it

On an examination's page, **More** › **Make another like this** opens a new one with the same settings, as for a make-up examination, the next of a series, or one published with a wrong setting. Its candidates, rooms, codes, and times are not copied, nor is the choice of [who marks it](#choose-who-marks-an-examination). It has the latest version of the test, with what was [corrected](#correct-a-question) in it. Where that is another version than the first examination's, the form says so, and **Use version … of the test** takes the former one. [Standardised scores](#settings) of the two do not compare. With other questions, points do not either: one test may be harder, and the same pass mark is then harder to reach. To rank those of a make-up with the rest, give its candidates a [room with later hours](#hold-it-in-several-rooms) in the first examination instead, before it closes.

### Sell one place after another

A practice test that is sold opens before its first buyer:

1. Create the examination with **Until the end of** the last day of sale, and in **Settings** let candidates in by **Their code alone, as they enter it**, and say **How often each may take it**.
2. For buyers who learn from it at once, choose **As soon as they end**, **their score, answers, and the solutions**, and **With their result**, and tick **Candidates see their rank**. Where markers correct an essay, also tick **Candidates read the marker's comment**.
3. On its page, press **Publish without candidates**.
4. At each purchase, add the buyer under **Candidates**, and send them their link from **Access codes**. This works until **Nobody starts after**.

### Hold it in several rooms

One examination holds every room, place, and session, with one rank, one score board, and standardised scores that compare all its candidates. Open **Rooms** on its page:

1. Enter the **Name of the room**, such as "Lab 1", or "Bandung, session 1" where it needs both, and press **Add a room**. Go on with the next. The rooms that your list of candidates names are there already.
2. Press **Divide … candidates**. Each room has a number, filled in evenly, and takes that many in the order of the list. Where a room has fewer seats, type how many: the others share the rest. Below them stands who stays without a room, or how many are too many. **Divide … candidates** there places everyone at once.
3. Press **Set the times of several rooms**, fill in **Opens** and **Nobody starts after**, within the examination's, and tick the rooms, such as those of one session. Of ten rooms or more, type what their names share, such as "session 1", and press **Choose all … rooms**. Go on with the next session. For one room, open it and enter its times there. A room without times has the examination's, on each of its days: once another has its own, the list says which have none. Where somebody in a room may take longer by their access needs, the list says until when: let the next session begin there after that. Where everyone stops before, choose an earlier **Nobody starts after** for the room, or a later **Everyone stops at** in **Settings**.
4. Tick its **Invigilators**. They act in every room they are ticked in, and in no other. A room with candidates and no invigilator of its own stands out in the list.
5. Print the slips under [Access codes](#access-codes). Each says when its candidate comes, and until when they may start.

Once more candidates are entered, the examination's page and its list of candidates say how many have no room yet, and lead to their division.

| When | Do |
|---|---|
| The name of a room is wrong | Open the room, correct the **Name of the room**, and press **Save**. Its candidates and its invigilators go along |
| A session moves | Press **Set the times of several rooms**, and tick its rooms. For one room, open it, and change the times |
| A session is cancelled | Open its room, and press **Divide its … among the others**. Their codes stay good, and whoever has begun stays |
| Nobody needs a room | Press **Remove** beside it |

Once the examination is published, the page then offers **Print … again**. Every room takes the same test, so whoever has finished can tell those who come later.

## Access codes

On a published examination, press **Share the codes**, or open **Access codes**. The screen names the address at which each candidate enters their code.

Candidates who use a device of their own need Chrome or Edge 135, Firefox 136, Safari 16.4, or a later version, and on an iPhone or iPad iOS 16.4 or later. Tell them before the day, and have them open the address on it: the page should ask for the code.

**Reading aloud** uses a voice of the device, which needs one for the language of the test. Where it has none, the candidate is told so, and nothing is read. A voice that Chrome or Edge fetches from the network does not count, as the question would go to its maker. On Windows, press the Windows logo key, Ctrl, and N, choose to add voices, press "Add voices" under "Manage voices", and choose the language. Do so before the day on each computer at which such a candidate sits.

| To | Do |
|---|---|
| Hand out slips | Press **Print slips**. Each slip holds the candidate's name and number, the examination and its time, the room, their groups, the code, the address, and a QR code that enters the code by itself; and their photo, where photos are held. If some photos or QR codes do not load, the page says how many slips lack them before it prints: **Try again**, or **Print anyway** |
| Send one candidate their link, which enters the code by itself | Press **Copy the link** on their row |
| Keep them in an Excel workbook, each with the candidate's groups and its link | Press **Download** |
| Hand out those of one class | Choose it under **Group**, and **In no group** for candidates of none. The page then lists, prints, and downloads the codes of these alone |
| Give a candidate a new code, as when another has seen theirs | Press **Replace** on their row, and confirm. The old code stops working. If somebody is already taking the test with it, the page says so: where that is not the candidate, tick **Stop them: it is not …**. The candidate goes on from there with the new code, so have them look through what the other answered, and give the lost minutes back with **More time**. If the other has handed the test in, enter the candidate in [another examination like this](#make-another-like-it), and [withdraw](#withdraw-a-result) this result |

## Invigilation

Invigilators, coordinators, and administrators, once the examination is published. On its page, press **Watch over it**, or open **Invigilation**. The screen follows the examination by itself.

The heading says who needs you: "… people need you", or, where nobody else does, "… people wait for the start code". Then it says how many are not here yet, or have not started yet, then **All is well**, and at the end **Everyone has finished**. Where you see several rooms, choose yours under **Room**.

### Admit candidates

A candidate who enters their code waits at the top of the screen, the longest first, with their photo where photos are held. While others need a look, those who wait stand below them, under **Waiting to start**.

1. Check the person against the name, the number, and the photo. "No photo held" means that their record has none. Where it says "Photo not loaded", press **Try again**.
2. Press **Admit**, or **Refuse**. A refused candidate can enter their code again.
3. **Admit all …** admits everyone shown at once.

The candidate then presses Start on their own screen, and only then does their time begin. A candidate who moves to another computer enters their code there, and stands under **Look at each of these** with "Now on another computer. Their answers move along." Admit them there. Where you paused a room and its candidates come back at other computers, **Admit the … who are paused** admits them all at once.

The top of the page says until when candidates can start. Whoever you have not admitted by then is turned away, and so is whoever was admitted and has not pressed Start. An examination in which nobody writes at that time closes, and cannot be opened again. Where more time is needed, set **Nobody starts after** later before then, in **Settings**.

### Help one candidate

Press their name, from **Look at each of these** or from **Everyone**, which finds anyone by name, number, or where they stand.

| To | Press | Then |
|---|---|---|
| Pause their time | **Pause** | **Undo** takes it back for a few seconds. **Resume** lets them go on. Where they are paused with others, **Keep paused** leaves them so once these go on |
| Give more time | **More time** | **Give … minutes**, or **Other minutes** and **Give**. Where the time of the whole test and of a part of it both run, **Added to** chooses one. Time given cannot be taken back |
| Call them back from a break | **End the break** | A break stands still for their time, and they end it themselves. This ends it for them. So does **Resume**, where they were paused during it: only resuming the whole room gives the break back |
| End their examination, for misconduct | **End their examination**, write what they did, and confirm | The report, their record, and their result hold the reason. Their answers so far are kept, but what they wrote without a connection is lost: the question says since when they have none. They get no score report and no rank, and their code gives no other attempt. The list of results says "ended for misconduct" at their name. Whoever was ended by mistake is moved to another examination, by **Move to another examination** on their page, until the close, or [cleared](#clear-a-candidate-of-misconduct), also later |
| Move them to a make-up examination, as when taken ill | **Move to another examination** | Choose the **Examination**, and its **Room** where it has several, enter the **Reason**, and press **Move …**. Their saved answers are kept, but what they wrote without a connection is lost. Their new code is shown: **Copy the link**, or print it as a slip. If they ended the test after you opened the page, it says so and moves nobody yet, since their result would leave this examination with them: press again to move them all the same. Create the make-up examination first, or have an administrator [assign](#assign-to-an-examination-or-a-room) you to that of somebody else |
| Write down what happened | Under **Write down what happened**, enter **What happened**, and the time under **If it was not just now** | Press **Write it down**. It cannot be changed: write another to correct it |

**Everything that happened** lists each step of the candidate, from entering the code to finishing, and each score from outside the test that they were given, by whom, and why, and from which examination it came along, if from one.

Who stands under **Look at each of these** as "waiting for the CAT engine for …" has no next question, since the service that chooses it fails. There is nothing to press: tell whoever runs this installation. Their time stands still, their screen says so, and they go on by themselves once the service answers. After 10 minutes, their section [ends early](#when-a-section-was-cut-short).

Who stands there with "no connection since …" has sent nothing for more than a minute and a half: their page is closed, or their computer is off or not on the network. Go to them. If their page is still open, leave it open: it holds what they wrote since, saves it once the network is back, and goes on by itself. Only where it is gone do they enter their access code again, there or on another computer, and you admit them. Their time goes on meanwhile: **More time** gives it back. The report says from when to when each had no connection.

### The whole room

**Whole room** holds **Pause all …**, **Resume all … who are paused**, and **More time for everyone**, as for a fire alarm. Whoever was on a break as everyone was paused is on it again once you resume everyone, with the minutes they had left. What a candidate was writing or recording as you paused is saved within seconds, and moves along to another computer. Whoever was speaking an answer may give it again from its start, in place of what was recorded until then: where the time of that part is short, give them what they need for it with **More time**. A recording that they were listening to stops, and goes on from the same place afterwards, by itself or once they press **Play**. What they had heard by then is not played again. Where their screen still says "Your last change is not saved yet.", leave that page open, and have them go on there: another computer would lack that change. Where something was not done for a candidate, "It was not done for these:" names them.

Whoever was paused alone stays paused as everyone goes on, and a room that was paused by itself does as the whole examination goes on. The screen then says how many stay paused, and each row says when they were paused, by whom, and whether alone, with their room, or with everyone. **Resume** lets one of them go on. Once nobody is paused with everyone any more, **Resume all … who are paused** lets everyone go on whom the screen shows as paused. Where one of you pauses everyone while another resumes them, whoever pressed last decides for each of them.

**More time for everyone** goes to those who have begun. Whoever starts later has the usual time: give them more by themselves once they have begun. Time given cannot be taken back.

**Write down what happened**, there and under **What was written down**, keeps once what happened to everybody, such as the alarm: choose the room, or **The whole examination**, under **To whom it happened**. The report and the record of each of them tell it. What concerns one candidate alone, write down at that candidate.

While Provatia or your network does not answer, the page says "This page cannot be brought up to date now." There is nothing to press: it keeps trying by itself. Let everyone go on, with their pages open, which keep what they write. Which of the two it is, and so whether their time stands still, the page learns only afterwards.

"Provatia could not be reached", with its times, stands here, on the examination's page, and in the report after a failure, or after the server's clock was set forward. Give nobody more time for it: the time of everyone who was writing stood still, and an end that was near moved with it. A failure of up to 15 seconds is not told, and costs everyone those seconds; of several within 5 minutes, only the first does, and any of less than 6. A page whose time ran out meanwhile says that the time is up by its clock until it has reached Provatia again, about half a minute after the failure at most: let nobody leave before. If the server is switched off at night or its clock was set forward, and the end is not to move, set it back in **Settings**. If somebody could not start meanwhile, look at **Nobody starts after** in **Settings**: it does not always move, and you can set it later until the examination is closed. After that they take [another](#enter-candidates-in-another-examination).

Once an administrator, or whoever is assigned to every room, has paused the whole examination, nobody can start either, also after each candidate was resumed by themselves: the screen says "Nobody can start until it is resumed for everyone." **Resume for everyone** ends that, for the same people. The pause of one room holds back nobody who is admitted and has yet to press Start, also where every room was paused, each by itself: the screen says how many can still start. Have them wait, or ask an administrator to pause the whole examination.

Nobody loses their start by that pause. **Nobody starts after** moves by as long as it lasted, unless it is more than a day away, and never past **Everyone stops at**. **Resume for everyone** says until when candidates can start. An examination that nobody resumes, and in which nobody writes any more, closes by itself a day after that time. After a pause of one room, whose time to start does not move since the others go on, look at **Nobody starts after**: you can set it later until the examination is closed.

Where the examination states **Everyone stops at**, neither a pause nor more time moves it: the screen says "Everyone stops at …, paused or given more time or not." Where that leaves candidates less than their time limits and what you gave them, it says of how many, and at a candidate, of whom. To give everyone more, whoever may change the settings of the whole examination presses **Change when everyone stops** beside it, and enters a later time. To stop everyone earlier, enter a time at least two minutes ahead: until a minute has passed, a candidate's screen may still count down to the former one.

Where only the network is gone and the pages are still open, wait until it is back: what was written since is in those pages alone, and a move loses it. Before a move, an end, or the close, the screen says how many have no connection, whoever is paused included.

A room that cannot go on, as after a power cut, can take the test on another day:

1. Create the make-up examination. If somebody else created it, ask an administrator to [assign](#assign-to-an-examination-or-a-room) you to it, or to the room of it where they go on: until then you can move nobody there. Then choose the room that cannot go on under **Room**.
2. In **Whole room**, press **Pause all …**, then **Move them to another examination**. Those paused are ticked. Untick whoever stays, or press **Choose all …**.
3. Say where they go on and why, as for one candidate, and press **Move …**. The attempt of each ends with the answers saved so far, and cannot be taken up again. What each has of their own [goes with them](#enter-candidates-in-another-examination).
4. Press **Print … slips** for the new codes. Whoever was not moved is named with why, such as one who ended the test before.

### Start code

In an examination with a start code, candidates start only with the code the invigilator announces. It changes at the period the settings state.

1. A coordinator opens **Invigilation** from 30 minutes before the opening, and presses **Release the start code**.
2. The code shows large under **Start code**, on the screen of every invigilator, with "Announce it. It changes at …".
3. The invigilator reads it out. A new code replaces it by itself when it changes.

An invigilator who is not a coordinator reads "The coordinator releases the start code. It shows here then, for you to announce."

### Quit password

In an examination taken in Safe Exam Browser, candidates leave the browser with the link on their last page. Before that it asks for the quit password, which only staff know.

| When | Do |
|---|---|
| A candidate has to leave early, as when taken ill | Quit the browser on their computer, and type the password |
| The computer went off in the middle, and the browser opens locked | Type the password, let the candidate enter their code again, and admit them. On Windows this can happen at the next examination on that computer too: type that examination's password |
| A candidate reads that this Safe Exam Browser was not opened for this examination | It is open for another one. Quit it with the password of that examination, let the candidate enter their code in the computer's usual browser, and press **Open Safe Exam Browser** there |
| A candidate reads that this version of Safe Exam Browser is not accepted | Quit it, and give them a computer that has a version of the reference computer. Or, on this computer, find the key that this version computes, add it to the **Browser Exam Keys** of the examination, and press **Try again** |

1. Under **Quit password**, press **Show the quit password**. The audit trail names who reads it.
2. Type it on the candidate's computer yourself, as it is written, with its hyphens. A round sign is always a zero, and a straight one a one. Do not read it out: it is the same for everyone in the examination, and it cannot be changed.
3. Press **Hide the quit password**.

## Closing and the report

An examination closes by itself once nobody can start it and nobody is taking it any more. Where no time limit ends the test, one candidate may keep it open: after the last start, its page says how many are still taking it, and offers **Close the examination**. To close it earlier, press **More** › **Close the examination** on its page. It says how many are still taking it, how many may still start it, and how many may still cancel their result. Of those who have no connection it says since when: what they wrote since is lost, so wait for them while their pages are still open. Once you confirm, it ends for them at once, with their saved answers, keeps every result not cancelled by then, and does not open again. **Invigilation** says "The examination can be closed." once everyone in every room has finished, and nobody has an attempt left or a result to keep or cancel.

Once it is closed, **Report** on its page shows who did not take it, the **Attendance list**, **What happened**, with whose sections a CAT engine's failure cut short, and the **Signatures**. A room has a report of its own as soon as its times are over and everyone in it has finished, while the others still write: its staff open it from **Invigilation**, or from the examination's page, and sign for their room alone. The report of the whole then holds their signatures.

1. Read the report. **Print** prints it.
2. Press **Sign the report**. Your name and the time are added. If the report changed after you opened it, the page shows it as it is now and signs nothing: read it again, and press once more.
3. A signature reads "Unchanged since." until something changes the report, and then "The report has changed since." Sign again then.

Once the examination is closed, have the browser's data cleared on each computer that others use too. Where a candidate closed the page before the end, answers that were never sent and their notes stay there, and what the page deleted can still be read in the browser's files. Before the close, this would delete answers that are still to be sent.

### Enter candidates in another examination

Once an examination is closed, its page says how many did not take it, and names them: who never came, and who entered the code and was not admitted or had not begun when it closed. Nothing changes in it, and they get a new code for the other one.

1. Press **Enter them in another examination**, and untick whoever is not to go on. The page says of each who was not admitted that they had entered the code.
2. Press **Enter … candidates** beside the examination. Those of the same test stand first, each with who of them was entered in it already. Where it has several rooms, choose one next. If somebody else created it with rooms, an administrator [assigns](#assign-to-an-examination-or-a-room) you to it first.
3. Press **Print … slips**, or **Copy the link** beside each code. An examination that is not published gives the codes once it is.

Additional time, the parts that a candidate chose, and a score from elsewhere go with them. The page first names each additional time that goes with them, since it counts there in place of what their access needs add, and whatever the test there does not take: press again to go on.

**Create a make-up examination** makes a new one like the first, and leads back to them.

## Marking

Markers, while responses wait. A marker sees no candidate's name. A file that a candidate uploaded reaches them as it is, though, and may hold its author's name.

1. On **Marking**, press **Mark** beside the examination. Or press the examination's name there, which lists each question with how many are left.
2. The first response opens: the question, the answer, and the **Guide for markers**. Recorded answers have **Play** and **Pause**.
3. Press the mark, or type its key, or enter it under **Your mark**. **Comment** adds why, and says when the candidate reads it: with their result if the score comes from this mark, or only if they ask for their data.
4. Press **Record …**, or Enter. The next response opens by itself.

| When | Do |
|---|---|
| You can tell whose response it is, as by the handwriting | Press **Leave it to another marker** |
| You gave the wrong mark | Press **Change** beside "Your last mark was 3.", and the answer is there again. Press the right mark, and then **Change … to …**, or go back with **Keep …**. The answer before it is reached from there in the same way |
| You remember later that a mark was wrong | On **Marking**, press the examination's name. **Your marks** lists what you gave, the last first, with the question and the time. Press the question, and change the mark there. An examination with nothing left for you stands under **Marked** |
| It shows **Your earlier mark** | The question is worth other points since you marked the answer. Your mark stands there with those it was given out of, such as 8 of 10. Give a new one |
| Two marks are too far apart | The question shows **Decide**. Your mark decides the score |
| It says "… await another marker." | You have marked these. The next mark is somebody else's |
| Keys get in the way | Press **Turn the keys off** |

A response stays yours until the time shown, "Yours until …". You can change your mark until results are released, unless an administrator has [corrected the score](#correct-a-score) or a third marker has begun to decide between two marks. Where candidates read their results as soon as they finish, or may cancel them, you cannot change a mark once it is recorded, and the screen says so before. An administrator can still correct the score.

### Choose who marks an examination

Administrators alone. Everyone with the role **Marker** marks every examination, until you choose who marks one, such as the teachers of its subject.

1. In the examination's [settings](#settings), or under **Marking** on its page, press **Choose who marks it**. This works before the examination as well as while its answers are marked.
2. Tick who marks it. A program that marks stands below the staff, as "… (a program)".
3. Press **Save**. Only those you ticked are given its answers from then on, and administrators, who mark every examination.

The marks of someone you untick still count, and they are given no more answers. Untick everyone, and every marker marks it again.

Whoever is ticked and was deactivated since, or lost the role, stands there with "Can no longer mark." When that is so of everyone ticked, the answers wait for an administrator, and the page says so: tick somebody else.

Where several people have marked the same question, **Marking** on the examination's page lists them for you as an administrator below the questions, also once every answer is marked: how many marks each gave, their mean from 20 marks on, how often they decided between two others' marks, and how many responses they left to another marker, under the mean of all marks. Nobody else sees it. Unless two markers marked the same answers, a difference may be chance: among a few dozen essays of 10 points, equally strict markers can lie a point apart. Read some of the answers before you talk to a marker.

## Results

Administrators and the role **Results**. On the examination's page, press **Results**. The lead says how many are to release, how many are not final yet, and how many are released.

With the role **Results** alone you read, download, release, [withdraw](#withdraw-a-result), and [clear](#clear-a-candidate-of-misconduct). You see the score and the marks of each question and, once the examination is closed, the questions of a result with their answers, without the item bank. What changes or computes a score below is an administrator's.

### Release

The examination must be closed. The button counts the results that are final; one that waits for a mark is released later.

1. Check the keys. **Keys to check** lists every question where the answers say "Perhaps the key is wrong" and, if these are fewer than three, the next ones: first those whose wrong answer chosen most lies furthest above the right one, then those least often answered right. Press a question to read it. [The workbook](#download-the-results) shows every question. If its key is wrong, [correct it](#correct-a-question) and [rescore](#rescore) first. If no answer is right, [give everyone its points](#rescore). With the role **Results** alone, read the question in the result of a candidate who had it, and ask an administrator to do the rest. Right after the close the page says that the answers are being counted, and then shows the list. **Keys not checked** says how many questions the answers say nothing of, and why: a key is checked once its question has 30 scored answers. Where the page says that these are perhaps the keys of another paper, compare the whole answer key with the test.
2. Press **Release … results**.
3. The dialog first names the questions that were annulled in another examination, or corrected since this one, and are not so here, at most three of each: press **Look at it before releasing**, which lists them all, and [rescore](#rescore) or give everyone its points. With the role **Results** alone, ask an administrator to do so. The dialog says that candidates see their results at once, and that a release cannot be taken back. Where something was [written down](#help-one-candidate) about any of them, it says about how many, and the list says about whom. It also says how many keys are in doubt, or that they are not checked yet. Where candidates read their rank and some results are still to be ranked, it says how many: those you release see the rank so far, and nobody reads who is within a cut. To tell everybody their final rank at once, release after the last mark. Press **Release … results** again. Where a question was corrected, a key found doubtful, something written down about one of them, or one of them held back or withdrawn while the dialog was open, nothing is released yet: the dialog says so, and shows how it is now. Read it, and press again if the release still holds.

To hold back a result, such as one that is being looked into, press **More** › **Release only some** and untick it. Every one you untick is held back, and the dialog asks why. You can also open the candidate's result, before the close too, and press **Hold back the result of …**. Everyone who opens **Results** then reads how many are held back, and beside each since when, by whom, and why. No release takes them, and the examination no longer waits for them.

To release results that are held back, press **More** › **Release only some**, tick them, or all with **Tick everyone**, and release. If you release in turns, such as class by class, give that as the reason: those not released yet are held back until you tick them. Where a colleague has held one back since you opened the page, the dialog names it and asks whether to release the others. Where a release is refused or cut off half-way, the page says why and how many were released: look at the list again, and release the rest.

Where the settings say **As soon as they end**, each result is released as its candidate ends, and nobody presses Release. The keys are then checked while the examination is open, at most once a day, and once more at its close. The same holds where candidates may cancel their result, since they choose on the score that they read as they end. Where the answers say that a key may be wrong, **Examinations** says so beside the examination: press **Check the keys** or, while an invigilator still lets candidates in, open its **Results**. If the key is wrong, [correct the question](#correct-a-question) and [rescore](#rescore): the results already read change too. If it is right, press **The key is right** and confirm it, which cannot be taken back, and the question goes from the list. A question corrected since, or annulled in another examination, stands on the examination's own page, as it does while any examination is open: press **Look at it and rescore**.

A key in doubt is told after the release too, until you have rescored or said that it is right. Once the question is corrected, its row leads to **Rescore** instead.

### Download the results

**More** › **Download the results** saves an Excel workbook of three sheets:

| Sheet | A line for each |
|---|---|
| **Results** | Attempt: the candidate, their room and groups, when they started and finished, by your clock, whose time zone the headings name, whether it was ended for misconduct, and each score of the test. Where the ranks are not final yet, their heading is "Rank so far", and **Within the cut** is empty. Whoever made no attempt has a line too, with **Absent** or **Refused** as the status and no score |
| **Questions** | Question: how many opened it, how many were right, what they answered, and [what may be wrong with it](#judge-the-questions) |
| **Answers** | Question that a candidate had: the answer, the right one, and its points, before the test weighs them |

The name of the file, and the heading furthest right in **Results**, say when it was downloaded: once scores have changed, they tell which file is the later.

Withdrawn candidates and cancelled results are in **Results** alone. With the role **Results** alone, you have the questions and the answers in it once the examination is closed, and before that the points.

An answer in **Answers** is the letter or the words of the option chosen, and those to several gaps stand in the order of the text, with `;` between two. Where an examination has some millions of answers, or very many long ones, or where they cannot be read, the workbook holds **Results** alone. The page then says so, and **Download the answers** saves them as a table.

### Judge the questions

The sheet **Questions** counts the first attempt of each candidate, since in a later one they may know the answers. Of a question with at least 30 answers known to be right or wrong, **Look at it** says the first of these that holds:

| It says | It holds when | Then |
|---|---|---|
| Perhaps the key is wrong | A wrong answer was chosen more often than the right one, and those who were right have, on average, a smaller share of the points of all other questions than those who were not, or are fewer than 5. Where the question has no single right option: nobody was right, or, unless a CAT engine chose the question, those who were right have such a smaller share, with at least 5 of each. The answers are counted after the close and after a rescoring, so this can be older than a result withdrawn or a candidate erased since | Compare **Right answer** with **What they answered**. If the key is wrong, [correct it](#correct-a-question) and [rescore](#rescore). If the question has no answer or two, [give everyone its points](#rescore) |
| Perhaps too hard | Fewer than 3 in 10 were right | Check the key, and whether the question says clearly what it asks |
| Perhaps too easy | More than 9 in 10 were right | Leave the scores. It hardly tells candidates apart: change it before you use it again |

**Right (%)** leaves out who still awaits a mark, and the shares of the points leave out each question whose **Greatest points** are empty, as an imported one may have it. The keys are looked at once the examination is closed, and again after each rescoring; where results are released as candidates end, or candidates may cancel theirs, also once a day while it is open. Until then the heading says **Look at it (keys not checked yet)**. They are looked at by the answers of those who cancelled their result too, whom this sheet leaves out.

Read the question before you change anything. In simulated tests most wrong keys were found, though not all, so look at the questions that are perhaps too hard as well. A few right keys are named by chance, more of them with few candidates or in a hard test.

### Print the score reports

Where the examination issues score reports, **More** › **Download the score reports** saves one file to print on one side: a page for each report, in the order of the entry numbers. Where the examination has several rooms, **Score reports of** limits it to one of them. Each report is issued within a minute of its release.

The first pages list whoever has no report, with the reason, such as "Not released" or "No attempt". "Has letters that cannot be printed" stands for a name or a title in letters other than Latin, Greek, Cyrillic, Arabic, Japanese, or Korean ones, as those of Thai are. Write it in Latin letters, and a new report is issued under another number. Until then, whoever opens the page of the report by its number reads it there.

### Read one result

Press a candidate's name. The page answers a candidate who asks about their score, from the top down:

1. **What the candidate reads**: their scores, each with its greatest value, and their rank, where candidates read it, with the rule of your cut and whether they are within it, or outside it at any rank since they lack the score it asks for. Of a withdrawn candidate it says that they read that they are no longer registered, and the scores stand below for you alone. A score that is still awaited says so. A standardised score says how it was computed from the candidate's own points, with the mean and the standard deviation of everyone it compares, such as "Computed as 500 + 100 × (1 − 6.3898305085) ÷ 2.6038885469", so that you can compute it again with them.
2. **How this result came about**, the latest first: who released it, who ended the examination for misconduct or cleared the candidate, each mark, each correction, each score from outside the test, and each rescoring, with who gave, changed, or asked for it, why, and what became of the scores, and when the candidate finished, with which version of the test. A score you entered before the examination stands beside the end, when it came into the result. A mark that its marker changed says that it does not count. A rescoring names what it put in place of what, such as "Question 5 “Planets”: version 2 in place of version 1", and a pass mark that moved, from what to what: press the version to read it. Changes that reached the result at once, such as two rescorings asked for within seconds, stand together, each with who, when, and why, and below them what all of them made of the scores: which one took or gave a point cannot be told apart there. A new scale of the cohort scores, as after **Compute them again**, stands there too, with who asked for it and why, and with the mean, the standard deviation, and the number of candidates before and after. It counts every mark, score from outside, withdrawal, and rescoring since the scale before. Only an administrator reads the names of the others here: with another role you read your own, and "A colleague" for everybody else.
3. **Questions**: each with the answer given, the right one, and its points. A question the candidate never opened stands there too, so that the points add up. Where the test weighs its questions, as IELTS Writing counts Task 2 twice, they stand here before that. Press a question to see it as the candidate saw it.

Where the examination issues score reports, **Download the score report** beside the name saves the one the candidate holds, to print it.

### Give a score that did not arrive

The CAT engine of an adaptive test counts the last answers after the candidate has finished, mostly within a second. Until then the result says "Waits for a score of the test", and is not released. Where the score does not come, ask whoever runs the engine, and open the result. Under **Score that did not arrive**, enter it, and press **Give this score**, or press **Go without it** when there is none. The candidate then reads "No score", also for what is computed from it, and has no rank and no score report if the scores for these are missing. For a score from an earlier stage, such as "Nilai SKD", press **Enter on the candidate's page** there.

Later, **Change** beside the score puts a wrong one right. Once the result is released, the page also asks why it changes: whoever defends the result reads your words under **How this result came about**.

### When a section was cut short

A CAT engine that fails for 10 minutes ends its section early, and the candidate goes on with the rest. Its score follows once the engine answers again, or you [give it](#give-a-score-that-did-not-arrive). The list of results says "cut short by a failure" at their name, the result and the [report](#closing-and-the-report) name the section, and the candidate reads that a part ended early because of a failure. For them to write again, make [another like this](#make-another-like-it) before you release it.

### Correct a score

For an appeal that is upheld, of a question a marker marked. On the result, press the question, and then **Correct the score of …**. Enter the **New score** and **Why**, and press **Correct the score**. The marks stay. A released result changes at once. Where scores are computed over all candidates, only this candidate's change once results are released.

The ranks of others may change with it, and who is within the cut. The page of each candidate whose place changed says when, and so do the list of results, with "place changed …", or "rank or cut changed …" where there is a cut, and their result.

### Withdraw a result

For a fraud or a mix-up found after the examination was closed, whether or not the result is released.

1. On the result, press **Withdraw …**. The screen lists what follows.
2. Enter the **Reason**, and press **Withdraw …**.

| Who looks | What they see from then on |
|---|---|
| The candidate, with their code | That they are no longer registered, and to ask whoever gave them the code. Tell them yourself what happened: the reason is not shown to them |
| Whoever checks the score report | That the report is withdrawn |
| The other candidates | Their rank without the candidate, so those behind move up, and when their place changed |
| Staff | "Withdrawn since …" on the result, with the name and the reason, and the same in the [report](#closing-and-the-report) of the examination, where a signature given before reads "The report has changed since." |

Scores computed over all candidates stay as they are. To leave the candidate out of them too, an administrator opens **Cohort scores** on the examination's page, and presses **Compute them again**. That sets a new scale, on which released scores and ranks may change, and with them who passes. Once results are released, the page says how many, and asks why: whoever defends a result reads your words under **How this result came about**.

**Reinstate …** on the result takes it back, and asks for a reason too. The score report then has a new number.

### Clear a candidate of misconduct

For a candidate whose examination was ended for misconduct, and who turns out to be innocent, at any time after.

1. On the result, which says "Ended for misconduct.", press **Clear … of misconduct**. The screen lists what follows.
2. Enter the **Reason**, and press **Clear … of misconduct**.

Their examination then counts as one that ended at the close, with the answers they had by then: they are ranked, those behind them move down, and a score report is issued where the examination gives them. They get no time back. Whoever needs the time is moved to another examination instead, until the close.

The [report](#closing-and-the-report) lists both, the ending with its reason and "… was cleared of misconduct" with yours, and so does **How this result came about**. A signature given before reads "The report has changed since."

### Rescore

For an answer key, a conversion table, a weight, or a pass mark that was wrong.

1. [Correct the question](#correct-a-question) or [the test](#assemble-a-test), or import the corrected package.
2. Press **Rescore** on the question's page, or open the examination, then **Results** › **More** › **Rescore**.
3. **Changed since this examination** lists what has a later version, with what changed, when it was stored, and by whom. Press **Rescore** beside it, and enter why: whoever answers a candidate reads your words with each result.

Where an explanation was added or taken out, the row names the scoring beside it, since the scoring of a question also says when its explanation is shown. That alone changes no score.

Where the text or the options of a question changed, whoever has started answered it as it read before. That does no harm to a mended typing error. If none of its answers was right before, press **Open the question** instead, and give everyone its points. A right answer that candidates did not have cannot be used at all.

"This is version 1 again" is no correction: somebody put the question back, or imported an older package. Look at its right answer before you rescore with it. Where a version was used here until a rescoring replaced it, the row also says who asked for that, when, and why.

"Everyone has its points here" stands beside a question that you annulled and that was mended since. Leave it, unless the points are to be taken back: a rescoring with it scores everyone by its new right answer.

"Nothing was rescored: this has changed since you read it" comes when a colleague rescored, or gave everyone the points, while you entered why. The screen says who, and why. Ask them before you press **Rescore** again.

A [passage](#correct-a-question) has **Use the corrected passage** instead. Where an import brought nothing but another picture, sound, or style, **Rescore** gives it to whoever begins from now on: whoever has begun keeps the earlier one, and no score changes. A test can be used when nothing but these, its scoring, its corrected questions, and its corrected passages changed. Otherwise its row says what else did. A pass mark cannot be taken out of an examination that began with one: for everyone to pass, give the test one that everyone reaches, such as 0, and rescore with that. A question that is now worth other points goes with its test: [change the test](#assemble-a-test) to hold the corrected question, then rescore with the test.

A question without a right answer is annulled, and needs no new version:

1. On the question's page, press **Give everyone its points** beside the examination.
2. The window says how many people get how many points. Enter why, and press the first button. Where a colleague has rescored with another version meanwhile, nobody gets them yet, and the window says which, and how many points it gives: ask that colleague whether its key is right before you press again.

This changes the one examination. **Changed since this examination** then names the question in every other that has it, with the reason: press **Open the question** to give everyone its points there too.

Everyone who was given the question gets its points, whatever they answered, and also who never opened it. A rank, a standardised score, and an ability compare candidates with one another: whoever had the question right can fall in them, since the others have its points too. A score that a CAT engine computed [stays as it was](#when-a-score-comes-from-a-cat-engine). Who still writes has them once done. Each result then says who gave them, when, and why. A mark is [corrected](#correct-a-score) by hand instead. Leave the question out of later tests.

Released results change too. A mark counts while the question is worth the points it was given out of. Where it is worth others, such as 5 and not 10, every mark of it waits, also one of 5 or less: 5 of 10 is half an essay, and 5 of 5 a whole one. The screen says so before you press: "12 answers were marked out of 10 points, and this version is marked out of 5 points." Each of these answers waits for a marker again, and until it is marked its candidate has no score and no rank. If the points were a mistake, correct them and rescore again: the marks out of 10 then count again, and those given in between wait.

For an essay that is to count less without being marked again, leave its points, and correct its weight in the test, where the test was imported with one.

"Rescoring: … of … done." shows how far it is. Until it is done, every result of the examination says "Waits for the rescoring". Its candidate reads that the scores are being computed again, also if they read theirs before, and nothing can be released or downloaded. Then **Results** says how many scores and ranks changed. Press that to read whose, with the score and the rank before and after, first those who no longer pass and those who now do, with how many they are, and **Download what changed** to keep the list: the next rescoring replaces it. Where a mark, a withdrawal, or a computation of the cohort scores has changed a row after that, it says "Changed again since": press the name for what stands now.

A candidate whose score stayed may have another rank, because others moved. A cancelled result whose score changed says "Cancelled by the candidate", and stays cancelled until they keep it: they may have chosen on the old score, so tell them that the same code now shows the new one and lets them keep it, at any time. Once kept, it is released as any other. In an examination with cohort scores the list follows once these are computed again, within a minute.

Until then its results say "Waits for the cohort scores", and hold every other score, such as the total and an interview. That lasts while an answer waits for a marker again, or where the scores could not be computed: **Cohort scores** on the examination's page says why, and what to do. Where everyone waits because one result has no score that they are computed from, give that score, or [withdraw the candidate](#withdraw-a-result): they are computed within a minute.

Neither **Rescore** nor **Compute them again** is taken while someone who had a cohort score after the first release has no score that it is computed from, such as an interview set to **No …** since: everyone else's cohort score would change with it. The page leads to that result. Give the score, or [withdraw the candidate](#withdraw-a-result), and repeat it.

Some imported questions keep an old score, and so does [what a CAT engine computed](#when-a-score-comes-from-a-cat-engine). **Results** then says "The rescoring left an old score in … results."

1. Press **Show only these**, and press a candidate's name. The question says which version did not score it, and why.
2. If the score is wrong, press **Correct …**, change the question so that it can score it, and rescore. Only a mark can be [corrected](#correct-a-score) by hand.

| The question | Whose old score stays | A version that scores it |
|---|---|---|
| Gives hints between tries | Of a candidate who tried more than once, since only the last answer is kept | Gives no hints between tries, and scores every candidate by their last answer |
| Shows each candidate numbers of their own | Of a candidate to whom the version would have shown other numbers | Shows the same numbers, and corrects only how the answer is scored |
| Has an answer that could not be read when the examination ended | Of that candidate, who has no score for the question | None. Press **Correct …**, then **Give everyone its points**. That is refused for an imported question that adds a marker's points to those of a choice, or whose points the test gives itself: the result stays without a score, and the candidate needs another examination |

#### When a score comes from a CAT engine

In an adaptive test, the CAT engine computes a score such as an ability from the answers as they are scored during the examination. When you correct a key or give everyone the points of a question, the points of that question change, and the ability does not. Whoever answered the question otherwise than the old key said may have passed or failed by it.

1. In **Results**, press **Show only these**, and press a candidate's name. "This score is the one from before the rescoring" stands under each such score.
2. Have whoever runs the engine compute it again. They need the test, which you [export](#export-or-delete), and the points of each question the candidate had, from their result or, for several, from the sheet **Answers** of [the workbook](#download-the-results).
3. Press **Change** beside the score, enter the new one, and press **Give this score**. Enter it even if it stays the same: the result then says so no longer.
