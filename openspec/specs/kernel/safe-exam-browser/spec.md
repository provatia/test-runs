# kernel/safe-exam-browser Specification

## Purpose

Defines a delivery whose attempts are taken in Safe Exam Browser: the keys it holds, the check of each candidate request of its open attempts, and the suspension of an attempt that a request from another browser reaches. The documents of Safe Exam Browser cited are its developer page "Config Key" and "Browser Exam Key, Request Hash For Validating Safe Exam Browser", read on 2026-12-19.

## Requirements

### Requirement: Keys of a delivery
A delivery MAY state `safe_exam_browser`, holding a `config_key` and from 1 to 20 `browser_exam_keys`, each 64 hexadecimal digits, which a request with `deliveries:write` SHALL set at the delivery's creation and change by an update while the delivery is open. The kernel SHALL return them to a request with `deliveries:read`, and to no candidate session token.

#### Scenario: Delivery with keys
- **WHEN** a client creates a delivery with a Config Key and one Browser Exam Key
- **THEN** the kernel returns the delivery with both

#### Scenario: Key that is not a hash
- **WHEN** a client creates a delivery whose Config Key has 63 hexadecimal digits, or that lists no Browser Exam Key
- **THEN** the kernel refuses with 422, naming `/safe_exam_browser/config_key` or `/safe_exam_browser/browser_exam_keys`, and creates no delivery

#### Scenario: Keys asked for with a candidate session token
- **WHEN** a candidate session token of an attempt of that delivery reads the attempt's state
- **THEN** the answer holds neither key

### Requirement: Hashes of Safe Exam Browser
A request checked for Safe Exam Browser SHALL carry in `X-SafeExamBrowser-ConfigKeyHash` the SHA-256, in hexadecimal, of its absolute address without the fragment followed by the Config Key, and in `X-SafeExamBrowser-RequestHash` that of one of the Browser Exam Keys; or, where the browser sends no such header, the values of its JavaScript API, each the SHA-256 of the address of the page they were read on followed by the key, with that address ("Config Key").

#### Scenario: Hash of another address
- **WHEN** a request carries in `X-SafeExamBrowser-ConfigKeyHash` the hash a browser computed for the address of another request
- **THEN** the request is refused with 403 and the code `safe_exam_browser_required`

#### Scenario: Browser on macOS without headers
- **WHEN** Safe Exam Browser for macOS, which sends no header, saves a response with the values of its JavaScript API and the address of the page
- **THEN** the kernel records the response

### Requirement: Requests of an open attempt checked
The kernel SHALL accept a request made with a candidate session token of an open attempt of a delivery that states `safe_exam_browser` only where it carries the hashes of "Hashes of Safe Exam Browser" for the delivery's keys, and SHALL refuse any other with 403 and the code `safe_exam_browser_required`, recording no response, file, or move of it. It SHALL accept these headers from a page of any origin, and SHALL not check a request of a completed attempt.

#### Scenario: Save from Safe Exam Browser
- **WHEN** Safe Exam Browser, opened with the configuration whose Config Key the delivery holds, saves a response of an attempt in progress
- **THEN** the kernel records the response

#### Scenario: Save without the headers
- **WHEN** a request saves a response of that attempt with its candidate session token and no header of Safe Exam Browser
- **THEN** the kernel refuses with 403 and the code `safe_exam_browser_required`, and the item keeps the response saved before

#### Scenario: Review after the attempt
- **WHEN** a candidate reads the review of a completed attempt of that delivery in an ordinary browser, as the review policy allows
- **THEN** the kernel returns the review

### Requirement: Attempt suspended on a failed check
At a request it refuses for `safe_exam_browser_required`, the kernel SHALL suspend the attempt if it is in progress, as a client's suspension does (`specs/kernel/attempts` "Suspending and resuming"), recording in its activity trail and in the suspension's event the reason `safe_exam_browser_required`, and the attempt SHALL stay suspended until a client resumes it.

#### Scenario: Candidate session token taken to another browser
- **WHEN** a request from an ordinary browser saves a response with the candidate session token of an attempt in progress with 25 minutes remaining
- **THEN** the attempt is suspended with 25 minutes remaining, and a save from Safe Exam Browser is refused as of a suspended attempt until a client resumes it

#### Scenario: Reason of the suspension observed
- **WHEN** a client observes that attempt after the suspension
- **THEN** its activity trail ends with the suspension and the reason `safe_exam_browser_required`
