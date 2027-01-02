# Glossary

What each term of Provatia means, in the order a reader meets them. A term is written as here in the specs, the code, the documents, and the interfaces, and never by a word of the last column.

| Term | Meaning | Not |
|---|---|---|
| kernel | The service that stores content and delivers, times, and scores attempts, behind a public HTTP API | server, system (in kernel documents) |
| kernel instance | One running process of the kernel | kernel (for one process of it) |
| tenant | One customer of a kernel, whose data no other tenant reads | — |
| client | A program that uses an HTTP API of Provatia | integrator, consumer, caller (of the HTTP API) |
| API credential | The secret by which a client of the kernel acts for a tenant, within its scopes | tenant credential, key |
| test version | A test as it was stored once, which never changes, with the version of every section, item, and stimulus it holds | — |
| delivery | A test version made available to candidates | — |
| attempt | One candidate's taking of a delivery's test | sitting |
| timed unit | The test, or a test part, section, or item of it, that has a time limit | — |
| review policy | What a delivery lets a candidate see of their completed attempt: nothing, their responses, or the solutions too | — |
| activity trail | The kernel's record of what happened in an attempt, and when | audit trail (which is an organisation's) |
| candidate session token | The secret by which a candidate's browser acts in one attempt | candidate token, token |
| attempt controller | What runs an attempt in the candidate's browser for whatever interface shows it: it keeps the state, holds the responses, and calls the kernel | player core |
| portable custom interaction | An interaction whose code the content carries, which runs in a sandbox | PCI (except in `qtiCustomInteractionContext` and similar identifiers) |
| PNP document | A candidate's access needs and preferences, in the form of the 1EdTech standard | PNP, profile |
| CAT engine | A service outside Provatia that chooses the items of an adaptive section | adaptive engine, external engine |
| last report | What the kernel tells a CAT engine of an adaptive section that an attempt left before the engine ended it: the answers that the engine has yet to count | — |
| learning platform | The service from which a learner launches the LTI tool, such as a course site | LMS, platform (alone) |
| assessment platform | The service in which an institution holds its examinations; a client of the kernel | platform (alone, which leaves "learning platform" ambiguous), administration service |
| organisation | One customer of the assessment platform, bound to one tenant of the kernel | institution, customer (for the thing the assessment platform stores) |
| staff member | A person who signs in to the assessment platform | user, staff user |
| former staff member | A staff member who left, and whose name and email address an administrator removed | deleted user, anonymised user |
| platform credential | The secret by which a client of the assessment platform acts for an organisation | API credential (which names the kernel's), key |
| audit trail | The assessment platform's record of who did what in an organisation, and when | activity trail (which is an attempt's) |
| question | An item, as the staff interface and the endpoints of questions call it and state it: by its kind, its texts, its answers, and its points, without the words of QTI | item (on a screen of the staff interface) |
| passage | A shared stimulus, by the same rule: a text that several questions are about | stimulus (on a screen of the staff interface), reading |
| item bank | The content of an organisation: its questions, passages, question sets, and tests. Its area of the staff interface is named "Questions", in Indonesian "Soal", since a teacher would have to ask what an item bank is | question bank, library |
| question set | A section kept in the item bank by itself, which several tests hold | testlet, pool, section (for one kept by itself) |
| candidate record | The name, reference, and access needs of a candidate, which only the assessment platform holds | candidate (for the row that holds a name; "candidate" stays the person and the kernel's identifier) |
| examination | One test version offered to a list of candidates within a window of time | exam, session, sitting |
| practice examination | An examination that admits its candidates by itself, without an invigilator | — |
| entry | One candidate record's place in one examination | registration, enrolment |
| access code | What a candidate types to reach their entry | — |
| slip | The printed piece of paper that gives a candidate the access code of their entry | card, ticket |
| entry token | The secret by which the browser that typed the access code follows the entry | entry session, candidate token |
| entry number | The number, drawn at random for each examination, by which an entry is shown where its candidate's name is not | — |
| invigilator | A staff member who admits candidates and watches an examination | proctor (which names a proctoring service's person) |
| coordinator | A staff member who releases an examination's start code | proctor (TKA's word for the role, which here names a proctoring service's person) |
| room | The place, named by staff, in which an entry's candidate sits; where a place is used twice a day, each time is a room of its own | venue, hall, session |
| hours of a room | From when the candidates of a room may enter, and after when none of them starts, within the window of the examination | sitting, slot |
| assignment | What binds an invigilator or a coordinator to an examination, or to one room of it, within which they act on its entries | allocation |
| start code | The code that a coordinator releases and an invigilator announces, without which a candidate of an examination that asks for one does not start; it changes at the period the examination states | session token, token, session code |
| break | A suspension of an attempt that its candidate, whose PNP document grants breaks, starts and ends, and that is limited where its delivery says so | pause, recess |
| outage | A time in which no instance of a service served its database; through one of the kernel, the time of the attempts in it stands still | downtime, interruption |
| cut off | Of a candidate whose attempt is in progress: the kernel has heard nothing of them for more than 90 seconds, since their page is closed, or their computer is dead or off the network. The staff interface says "no connection" | disconnected, offline |
| device check | What a candidate does on the start page before Start: hears a sample sound and, where the examination records answers, a recording of their own | equipment test |
| make-up examination | An examination in which staff enter a candidate who was absent from another, or to which they move, with the reason, an entry whose candidate could not finish | make-up session |
| report of an examination | The record of a closed examination: its attendance list, the releases of its start code, its suspensions, grants of time, terminations and their liftings, and incidents, and its staff's signatures | incident report, minutes |
| attendance list | The list, in a report of an examination, of each entry with its room, its state, and the times of its attempts | register, roll |
| mark (a marker's value), score (the value the kernel holds or a computation gives) | What a marker gives a response, and what the kernel records for it or a computation gives, such as a cohort score; in Indonesian, nilai and skor, and skor in the names of what shows scores, such as papan skor | the two used interchangeably |
| reject (a library refusing input), refuse (a service refusing a request) | What a library does with input it cannot take, and what a service does with a request | the two used interchangeably |
| final result | A result whose every score is given and counts: it awaits no mark and no other score, and neither a rescoring nor a computation of cohort scores is about to change it | definitive result |
| annul | To give everyone who was given an item found faulty the points it gives at most, whatever they answered; in Indonesian, menganulir | cancel (what a candidate does to their own result), void |
| score board | A public page of an examination's released results, a row for each entry number | live board |
| cohort score | A score computed over the completed attempts of an examination after its window, such as a standardised score, or for each attempt as it is completed, as an ability where results are released then | — |
| cut | The places of a rank, as a multiple of a number of places, within which an entry passes a stage; every entry tied at it is within | quota, cut-off |
| score report | The signed, numbered document of a released result, which its candidate and staff download and anyone verifies | certificate, test report form |
| report number | The number, drawn at random, by which a score report is looked up | certificate number |
| report key | The key of an organisation under which its score reports are signed, whose public part it publishes | certificate key |
| testing programme | A test that its owner sets for candidates, such as SKD CPNS or TOEFL ITP, for which a tenant may offer practice tests | — |
| demand | One thing a testing programme, or a practice test of it, asks of what delivers it, in a sentence that a run shows to hold or not | — |
| practice demand | A demand of practice tests that no owner of a testing programme publishes, such as taking a test without an invigilator, an explanation of each question after the attempt, or a rank among candidates; in Indonesian, tuntutan latihan | — |
| format sheet | The parts, question counts, time limits, and scoring of one edition of a testing programme, each value citing its owner's document | — |
| journey sheet | What a candidate must know of the day of a testing programme, its screens in the order they meet them, and what they can do on each, each statement citing its owner's document; in Indonesian, lembar perjalanan | experience sheet |
| reference simulation | A QTI content package that a command writes from a format sheet, with the structure, time limits, and scoring of its testing programme and nothing of its owner's material | reference exam |
| test template | The test of a testing programme without its questions, written from the format sheet for the parts one candidate takes, which an author fills with their own questions | — |

## Indonesian words a candidate meets

The Indonesian words of `packages/*/src/locales/` for the terms a candidate meets in simulations. Where the owner of a testing programme has a word, the table gives it, from the documents its format sheet cites, and says why another was taken.

| Term | Indonesian | The owner's word | Where, and why |
|---|---|---|---|
| rank | peringkat | peringkat | Peraturan Menteri PANRB Nomor 18 Tahun 2026, Pasal 28 ayat (5) |
| score board | papan skor | live score | BKN, "BKN Pamerkan Transformasi Digital & Transparansi Layanan Dalam Uji Keterbukaan Informasi Publik 2025". Not taken: BKN's board shows each answer as it is given, which Provatia's does not |
| entry number | nomor ujian | nomor peserta | BKN, "Buku Panduan untuk Panitia Instansi v2", p. 15. Not taken: "nomor" already names the reference of a candidate record in the staff interface |
| slip | kartu login | Kartu Login | BKPDM, "Keputusan Kepala BKPDM Nomor 017/F/AN/2026", p. 8, definition 35 |
| start code | token | Token | BKPDM, "Keputusan Kepala BKPDM Nomor 017/F/AN/2026", p. 10, definition 59 |
| device check | uji perangkat | uji perangkat | Universitas Indonesia, "Simulasi Ujian dan Ujian SIMAK Pascasarjana Gelombang 3 TA. 2026/2027" |
| score report | laporan skor | Sertifikat Nilai Hasil UTBK | Panitia SNPMB, "Paparan Konferensi Pers Hasil SNBT 2026", p. 22. Not taken: "sertifikat" is a certificate, which the table above does not write for a score report, and "nilai" is a marker's mark |
| report number | nomor laporan | kode unik | BKPDM, "Keputusan Kepala BKPDM Nomor 017/F/AN/2026", p. 45. Not taken: "kode" names the access code on the candidate pages |
| cut | batas peringkat | — | |
| Start | Mulai ujian | Mulai Ujian | BKN, "Buku Panduan untuk Panitia Instansi v2", p. 17 |
| keeping a result | pertahankan hasil | — | |
| attempt | kesempatan | — | The staff interface writes "percobaan" |
| cancelling a result | batalkan hasil | — | |
| break | istirahat | — | "Jeda" names a suspension by a client |
| highlight | sorot, for the act; sorotan, for the text | — | |
| note | catatan | — | |
| explanation | pembahasan | — | |
| recording | rekam, for the act; rekaman, for the sound | — | |
