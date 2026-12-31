# platform/safe-exam-browser Specification

## Purpose

Defines an examination taken in Safe Exam Browser: the configuration the assessment platform writes and serves for it, the keys by which each request of its attempts is checked, what a request from another browser meets, and how the browser is left at the end. The documents of Safe Exam Browser cited are its developer pages "Integration", "Config Key", and "File Format", "Browser Exam Key, Request Hash For Validating Safe Exam Browser", and its "macOS User Manual", read on 2026-12-19; and its developers' source: the keys `browserMediaCaptureMicrophone` and `browserMediaCaptureCamera`, false by default, which `Classes/BrowserComponents/SEBAbstractModernWebView.swift` of `SafeExamBrowser/seb-mac` 3.7.2 reads, and `SafeExamBrowser.Browser/BrowserApplication.cs` of `SafeExamBrowser/seb-win-refactoring` v3.10.3, whose browser engine grants every request for a microphone or a camera and reads no key of either; the keys `clipboardPolicy`, `allowUploads`, and `allowCustomDownUploadLocation`, which `SafeExamBrowser.Browser/Content/Clipboard.js` and `BrowserWindow.cs` of the second read or follow, and `Classes/BrowserComponents/SEBBrowserWindow.m` of the first, which reads `allowUploads` alone; the keys `createNewDesktop` and `killExplorerShell`, which `SafeExamBrowser.Configuration/ConfigurationData/DataMapping/SecurityDataMapper.cs` of the second reads, and the first in its preferences window alone; and the keys `allowQuit`, `hashedQuitPassword`, and `quitURLConfirm`, which `Classes/SEBController.m` of the first and `SafeExamBrowser.Client/Responsibilities/ShellResponsibility.cs`, `IntegrityResponsibility.cs`, and `SafeExamBrowser.Browser/BrowserWindow.cs` of the second read: without a quit password both let whoever confirms it quit, and with one both also lock a session opened again after it was broken off.

## Requirements

### Requirement: Examination that requires Safe Exam Browser
An examination SHALL state as `safe_exam_browser` whether its attempts are taken in Safe Exam Browser, `false` unless the request states otherwise, changed only while the examination is a draft. Publication SHALL give its delivery the Config Key of "Config Key of an examination" and the examination's Browser Exam Keys (`specs/kernel/safe-exam-browser` "Keys of a delivery").

#### Scenario: Examination taken in Safe Exam Browser
- **WHEN** an invigilator creates an examination with `safe_exam_browser` true, lists two Browser Exam Keys, and publishes it
- **THEN** the kernel returns its delivery with the examination's Config Key and the two keys

#### Scenario: Requirement changed after the publication
- **WHEN** an invigilator changes `safe_exam_browser` of a published examination
- **THEN** the assessment platform refuses with 409 and the code `examination_published`

### Requirement: Safe Exam Browser with an invigilator
The assessment platform SHALL refuse with 422, naming `safe_exam_browser`, an examination that requires Safe Exam Browser and admits automatically, since an invigilator resumes what the browser's check suspends.

#### Scenario: Safe Exam Browser without an invigilator
- **WHEN** an administrator creates an examination with `safe_exam_browser` true and `admitted_by` `automatic`
- **THEN** the assessment platform refuses with 422, naming `safe_exam_browser`

### Requirement: Browser Exam Keys of an examination
An examination that requires Safe Exam Browser SHALL list as `browser_exam_keys` from 1 to 20 Browser Exam Keys of 64 hexadecimal digits, one for each version of the browser its candidates run, which a request with `examinations:write` SHALL change until the close, and its delivery's with them. A publication that lists none, a change that would leave a published examination none, and a list of an examination that does not require the browser SHALL be refused with 422, naming `browser_exam_keys`.

#### Scenario: Draft without a key
- **WHEN** an invigilator creates an examination with `safe_exam_browser` true
- **THEN** the examination is a draft, and lists no key

#### Scenario: Key of a new version added during the window
- **WHEN** an invigilator adds a third Browser Exam Key to a published examination at 09:10
- **THEN** a request carrying the hash of the third key is accepted from then, by the assessment platform and by the kernel

#### Scenario: Change of the keys whose answer was lost
- **WHEN** the kernel takes the Browser Exam Keys an invigilator gives a published examination, and the assessment platform fails before it records them
- **THEN** the examination lists the keys of its delivery once the assessment platform has read it, and the audit trail names the invigilator

#### Scenario: Key that is not a hash
- **WHEN** a change lists a Browser Exam Key of 63 hexadecimal digits
- **THEN** the assessment platform refuses with 422, naming `/browser_exam_keys/0`

#### Scenario: No Browser Exam Key
- **WHEN** an administrator publishes an examination with `safe_exam_browser` true and no Browser Exam Key, or removes the last key of a published one
- **THEN** the assessment platform refuses with 422, naming `browser_exam_keys`, and the examination is as before

### Requirement: Configuration of the keys
The Browser Exam Keys that a draft lists SHALL count as computed from its configuration that staff downloaded last before they listed them. The assessment platform SHALL refuse with 422, naming `browser_exam_keys`, a publication whose configuration has another Config Key than that one, a change that keeps one of the keys beside others once another has been downloaded, and a key in the request that creates an examination, whose configuration no browser has read.

#### Scenario: Device check turned on after the key
- **WHEN** an invigilator downloads the configuration of a draft, lists the Browser Exam Key computed from it, sets `device_check` to `sound_and_microphone`, and publishes the examination
- **THEN** the assessment platform refuses with 422, naming `/browser_exam_keys`, and publishes it once `device_check` is as it was

#### Scenario: Device check turned on before the key was listed
- **WHEN** an invigilator downloads the configuration of a draft, sets `device_check` to `sound_and_microphone`, lists the Browser Exam Key computed from the file, and publishes the examination
- **THEN** the assessment platform refuses with 422, naming `/browser_exam_keys`

#### Scenario: Old key beside a new one
- **WHEN** a draft lists two Browser Exam Keys, and an invigilator sets `device_check` to `sound_and_microphone`, downloads the configuration, and lists a new key and the second of the two
- **THEN** the assessment platform refuses with 422, naming `/browser_exam_keys/1`, and the examination is as before

#### Scenario: Key in the request that creates the examination
- **WHEN** an invigilator creates an examination with `safe_exam_browser` true and a Browser Exam Key
- **THEN** the assessment platform refuses with 422, naming `/browser_exam_keys`, and creates none

### Requirement: Configuration of an examination
For an examination that requires Safe Exam Browser, the assessment platform SHALL write a configuration of plain data, gzip compressed with the prefix `plnd` ("File Format"), whose start address is the entry page of the candidate interface, whose quit address is that of "Quit link", which sends the Browser Exam Key and the Config Key, whose filter of addresses allows only the origins of the candidate interface and of the organisation's kernel, and whose `examKeySalt` is the examination's own.

#### Scenario: Keys of another examination
- **WHEN** the assessment platform writes the configurations of two examinations of one organisation, of one test
- **THEN** their Config Keys differ, and a request carrying the hashes of the one's keys is refused by the other

#### Scenario: Link to another site in an item
- **WHEN** an item of the examination's test holds a link to `https://example.org`, and a candidate in Safe Exam Browser follows it
- **THEN** the browser does not open it, and the item stays shown

### Requirement: Microphone in Safe Exam Browser
The configuration of an examination whose `device_check` is `sound_and_microphone`, or whose test holds a recording interaction (`specs/player/rendering` "Recorded spoken answer"), SHALL set `browserMediaCaptureMicrophone` true, and that of any other examination false; every configuration SHALL set `browserMediaCaptureCamera` false.

#### Scenario: Examination with a device check of the microphone
- **WHEN** the assessment platform writes the configuration of an examination whose `device_check` is `sound_and_microphone`
- **THEN** the configuration sets `browserMediaCaptureMicrophone` true and `browserMediaCaptureCamera` false

#### Scenario: Examination with a spoken answer
- **WHEN** the assessment platform writes the configuration of an examination whose `device_check` is `none` and whose test holds a recording interaction
- **THEN** the configuration sets `browserMediaCaptureMicrophone` true

#### Scenario: Examination with another custom interaction
- **WHEN** the assessment platform writes the configuration of an examination whose `device_check` is `none` and whose test holds a portable custom interaction of another type than the recording interaction's
- **THEN** the configuration sets `browserMediaCaptureMicrophone` false

#### Scenario: Examination without spoken answers
- **WHEN** the assessment platform writes the configuration of an examination whose `device_check` is `none` and whose test holds no recording interaction
- **THEN** the configuration sets `browserMediaCaptureMicrophone` and `browserMediaCaptureCamera` false

### Requirement: Clipboard in Safe Exam Browser
Every configuration SHALL set `clipboardPolicy` 0, by which the browser for Windows leaves cutting, copying, and pasting to the page. By its default it takes them from the page, and changes no field that stands in a shadow root, as the player's do.

#### Scenario: Sentence of an essay moved
- **WHEN** the assessment platform writes the configuration of an examination, and a candidate in Safe Exam Browser for Windows cuts a sentence of their answer with Ctrl+X and pastes it elsewhere in the answer with Ctrl+V
- **THEN** the configuration sets `clipboardPolicy` 0, and the sentence stands where it was pasted

### Requirement: Files in Safe Exam Browser
The configuration of an examination whose test holds an upload interaction SHALL set `allowUploads` and `allowCustomDownUploadLocation` true, by which the browser lets a candidate choose a file from any folder and drive of the computer, and that of any other examination both false.

#### Scenario: Examination with a file to hand in
- **WHEN** the assessment platform writes the configuration of an examination whose test holds an upload interaction
- **THEN** the configuration sets `allowUploads` and `allowCustomDownUploadLocation` true

#### Scenario: Examination without a file to hand in
- **WHEN** the assessment platform writes the configuration of an examination whose test holds no upload interaction
- **THEN** the configuration sets `allowUploads` and `allowCustomDownUploadLocation` false

### Requirement: Screen reader in Safe Exam Browser
Every configuration SHALL set `createNewDesktop` false and `killExplorerShell` true, by which the browser for Windows stays on the computer's usual desktop, ends its shell, and hides the windows of other programs. By its default it opens a desktop of its own, on which a screen reader that was started before it says nothing, and the on-screen keyboard does not work.

#### Scenario: Screen reader started before the browser
- **WHEN** the assessment platform writes the configuration of an examination, and a candidate whose computer runs a screen reader opens it in Safe Exam Browser for Windows
- **THEN** the configuration sets `createNewDesktop` false and `killExplorerShell` true, and the screen reader says the pages of the attempt from the entry page on

### Requirement: Config Key of an examination
The assessment platform SHALL compute the Config Key of an examination's configuration as "Config Key" states, and SHALL return it with the examination to a request with `examinations:read`.

#### Scenario: Config Key computed by the assessment platform
- **WHEN** an invigilator reads the Config Key of a published examination
- **THEN** it is the Config Key that "Config Key" computes for the examination's configuration, and the one its delivery holds

### Requirement: Configuration served to the examination's candidates
The assessment platform SHALL serve an examination's configuration only at an address it gives with the refusal of "Entry outside Safe Exam Browser", which answers for 10 minutes from that refusal, and with 404 before and after, as for an address it never gave. It SHALL give no such address before `opens_at`, nor after `closes_at` for an entry with no open attempt, and the configuration SHALL hold nothing of a candidate, an entry, or an access code.

#### Scenario: Configuration served within its time
- **WHEN** a candidate's access code is refused outside Safe Exam Browser at 07:58 in an examination that opens at 07:55, and the browser opens the address it was given at 08:01
- **THEN** the configuration is served, and the same address asked for at 08:09 is answered with 404

#### Scenario: Address guessed
- **WHEN** a person asks for the configuration of an examination at an address the assessment platform never gave
- **THEN** the assessment platform answers 404

### Requirement: Configuration served to staff
The assessment platform SHALL return an examination's configuration to a request with `examinations:write` from its creation until `closes_at`, a draft's as its publication will write it, and to a request with `examinations:read` alone from 30 minutes before `opens_at` until `closes_at`. It SHALL refuse it at any other time with 409 and the code `configuration_not_served`.

#### Scenario: Keys computed before the publication
- **WHEN** an invigilator downloads the configuration of a draft, opens it in Safe Exam Browser on a reference computer, lists the Browser Exam Key the browser computes, and publishes the examination
- **THEN** the configuration published is the one downloaded, and the key passes the check of its requests

#### Scenario: Computers of a laboratory prepared
- **WHEN** an invigilator downloads at 07:35 the configuration of an examination that opens at 08:00, opens Safe Exam Browser with it on a computer, and a candidate enters the access code there at 08:01
- **THEN** the entry is `waiting`, and the candidate typed the access code once

#### Scenario: Configuration asked for the day before
- **WHEN** a client with `examinations:read` alone asks for the configuration of a published examination at 15:00 the day before it opens
- **THEN** the assessment platform refuses with 409 and the code `configuration_not_served`

### Requirement: Requests of an entry checked
In an examination that requires Safe Exam Browser, from `opens_at` until the entry's attempt is completed, an access code that would make its entry `waiting` or `admitted`, and every request with an entry token of the entry until it ends, SHALL carry the hashes of `specs/kernel/safe-exam-browser` "Hashes of Safe Exam Browser" for the examination's keys. Any other SHALL be refused with 403 and the code `safe_exam_browser_required`, changing nothing, except a released result read after the close.

#### Scenario: Request from Safe Exam Browser
- **WHEN** a candidate in Safe Exam Browser, opened with the examination's configuration, enters the access code
- **THEN** the entry is `waiting`

#### Scenario: Page loaded again on macOS
- **WHEN** a candidate in Safe Exam Browser for macOS, whose JavaScript API gives a page its hashes 300 ms after the page began, loads the page again during the attempt
- **THEN** the attempt goes on, with the responses saved before

#### Scenario: Page that answers late on macOS
- **WHEN** that candidate loads the page again and its first byte takes 6 seconds, after which the JavaScript API gives the hashes as before
- **THEN** the first request of the page carries them

#### Scenario: Browser of another version
- **WHEN** a candidate whose Safe Exam Browser computes a Browser Exam Key the examination does not list enters the access code
- **THEN** the assessment platform refuses with 403 and the code `safe_exam_browser_required`, and the entry is still `absent`

#### Scenario: Result read in another browser
- **WHEN** a candidate enters the access code in a browser of their own after the examination is closed and the entry released
- **THEN** the candidate reads the result

### Requirement: Entry outside Safe Exam Browser
When an access code is refused with `safe_exam_browser_required` in another browser, the entry page SHALL say that the examination is taken in Safe Exam Browser, SHALL offer a link that opens the browser with the examination's configuration, by the address of "Configuration served to the examination's candidates" under the scheme `sebs`, and SHALL say what to do where the browser is not installed.

#### Scenario: Code entered in an ordinary browser
- **WHEN** a candidate enters the access code of an examination that requires Safe Exam Browser in an ordinary browser at 08:01
- **THEN** the page says that the examination is taken in Safe Exam Browser, offers the link that opens it, and the entry is still `absent`

#### Scenario: Before the opening
- **WHEN** a candidate does so at 07:40 in an examination that opens at 08:00
- **THEN** the page says that the examination opens at 08:00 and offers no link

### Requirement: Entry in a Safe Exam Browser that is refused
In Safe Exam Browser, the entry page SHALL say of an access code refused with `safe_exam_browser_required` whether the browser was not opened for this examination, or the examination does not accept its version, SHALL send the candidate to whoever gave them the code, and SHALL offer no link, which the browser would block. The refusal SHALL give no address of the configuration where the request carries the hash of the examination's Config Key.

#### Scenario: Browser open for another examination
- **WHEN** a candidate enters the access code in a Safe Exam Browser that is open with the configuration of the examination before
- **THEN** the page says that this Safe Exam Browser was not opened for this examination, sends the candidate to whoever gave them the code, and offers no link

#### Scenario: Version whose key is not listed
- **WHEN** a candidate enters it in a Safe Exam Browser that is open with the examination's configuration, and computes a Browser Exam Key that the examination does not list
- **THEN** the refusal gives no address, and the page says that the examination does not accept this version, sends the candidate to whoever gave them the code, offers no link, and enters by the same code once the key is listed

### Requirement: Attempt suspended outside Safe Exam Browser
A request with the entry token or a candidate session token of an open attempt that the assessment platform or the kernel refuses for `safe_exam_browser_required` SHALL leave the attempt suspended with the responses saved before it, until an invigilator resumes it (`specs/platform/invigilation` "Suspending and resuming an attempt"); an access code refused so SHALL suspend nothing. The invigilation screen SHALL show the attempt suspended, saying that a request came from outside Safe Exam Browser.

#### Scenario: Attempt continued in an ordinary browser
- **WHEN** a person copies a candidate's entry token from Safe Exam Browser into an ordinary browser at 09:20, during an attempt with 40 minutes remaining, and asks for a candidate session token
- **THEN** the assessment platform refuses with 403 and the code `safe_exam_browser_required`, the attempt is suspended with 40 minutes remaining and the responses saved before 09:20, and the invigilation screen shows it suspended with that reason

#### Scenario: Neighbour's code typed in an ordinary browser
- **WHEN** a person types, in an ordinary browser, the access code of a candidate whose attempt is in progress in Safe Exam Browser
- **THEN** the assessment platform refuses with 403 and the code `safe_exam_browser_required`, and the attempt is still in progress

#### Scenario: Resumed by the invigilator
- **WHEN** the invigilator resumes that attempt at 09:30, and the candidate goes on in Safe Exam Browser
- **THEN** the candidate has 40 minutes remaining, and the responses the attempt controller held since 09:20 are saved

### Requirement: Suspension through a kernel failure
Where the kernel cannot be reached at a refusal of "Attempt suspended outside Safe Exam Browser", the refusal SHALL stand, and the assessment platform SHALL ask for the suspension again as background work until the kernel makes it (`specs/platform/operations` "Background work through a database failure").

#### Scenario: Kernel unreachable at the refusal
- **WHEN** an entry token copied into an ordinary browser asks for a candidate session token while the kernel accepts no connection for 2 minutes
- **THEN** the request is refused with 403 and the code `safe_exam_browser_required`, and once the kernel is reachable again the attempt is suspended with the responses saved before the refusal

### Requirement: Quit password
The configuration SHALL let nobody quit the browser before the quit link, or unlock it where it has locked itself, without the examination's quit password: it SHALL set `allowQuit` true and `hashedQuitPassword` to the SHA-256 of the password, 12 symbols drawn at random, of 60 bits, which SHALL stay the same from the draft on. The quit link SHALL ask for neither the password nor a confirmation, by `quitURLConfirm` false.

#### Scenario: Password of the configuration
- **WHEN** an invigilator reads the quit password of a draft taken in Safe Exam Browser, downloads its configuration, and publishes it
- **THEN** the configuration published is the one downloaded, holds the SHA-256 of the password and not the password, and sets `allowQuit` true and `quitURLConfirm` false

#### Scenario: Password of another examination
- **WHEN** an invigilator reads the quit passwords of two examinations taken in Safe Exam Browser
- **THEN** they differ

### Requirement: Reading the quit password
The assessment platform SHALL return the quit password of an examination to a request with `invigilation:write`, and to no other request, and SHALL refuse it with 409 and the code `no_quit_password` for an examination not taken in Safe Exam Browser.

#### Scenario: Candidate taken ill
- **WHEN** a candidate taken ill leaves the room during the attempt, and the invigilator reads the quit password to quit the browser on the candidate's computer
- **THEN** the invigilator receives the password whose SHA-256 the published configuration holds

#### Scenario: Quit password with a read scope
- **WHEN** a platform credential with `examinations:write` and `invigilation:read` alone asks for the quit password of an examination
- **THEN** the assessment platform refuses with 403 and names `invigilation:write`

#### Scenario: Examination in any browser
- **WHEN** an invigilator asks for the quit password of an examination not taken in Safe Exam Browser
- **THEN** the assessment platform refuses with 409 and the code `no_quit_password`

### Requirement: Quit link
In an examination that requires Safe Exam Browser, the end page and the page of `specs/platform/candidate-interface` "Result at the end" SHALL offer a link to the configuration's quit address, labelled as leaving Safe Exam Browser, once nothing remains to be saved or chosen, as SHALL the page of "Released result" there, read in Safe Exam Browser. The quit address SHALL be of the candidate interface, and SHALL answer with a page that says that the examination is over.

#### Scenario: Browser left at the end
- **WHEN** a candidate in Safe Exam Browser ends the attempt and every answer is saved
- **THEN** the end page offers a link to the configuration's quit address

#### Scenario: Browser left from the result
- **WHEN** a candidate in Safe Exam Browser opens the review from the end page and goes back to the result, or enters the access code of a released entry
- **THEN** the page of the result offers the link, which it does not in another browser

#### Scenario: Result read in a school's own Safe Exam Browser
- **WHEN** a candidate reads, in a Safe Exam Browser that the school has configured itself, the released result of an examination that does not require it
- **THEN** the page offers no link that leaves the browser, which would open the quit address as a page like any other

#### Scenario: Choice still open
- **WHEN** a candidate of an examination whose candidates may cancel a result reaches the end page in Safe Exam Browser
- **THEN** the link is offered only once the candidate has kept or cancelled the result

### Requirement: No link out of the attempt
In an examination that requires Safe Exam Browser, the entry, waiting, start, and end pages and the player's pages of the attempt SHALL hold no link to an address outside the candidate interface, except the quit link and, outside Safe Exam Browser, the link of "Entry outside Safe Exam Browser".

#### Scenario: Pages of an attempt read for links
- **WHEN** a candidate of an examination that requires Safe Exam Browser and has a score board enters, waits, starts, answers every item, and ends the attempt
- **THEN** no page shown holds a link outside the candidate interface except the quit link, and the link to the board opens a page of the candidate interface
