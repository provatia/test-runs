# player/performance Specification

## Purpose

Defines how much code the player loads and how quickly it shows an item and responds to input on the reference device.

## Requirements

### Requirement: Load only what the item needs
The player SHALL load the code of an interaction, or of the portable custom interaction host, only when the item on screen uses it, the rules of the shared CSS classes, but for those that hide a text or mark a word, only when the content shown names one, and the code of a support only when its behaviour needs code and the attempt's PNP document activates it at initialisation or the candidate turns it on.

#### Scenario: Test with only choice items
- **WHEN** a candidate completes a test containing only choice interactions
- **THEN** no code for any other interaction and no portable custom interaction host code was downloaded

#### Scenario: Shared CSS class of a later question
- **WHEN** a candidate opens a question whose interaction has the class `qti-labels-upper-alpha` and whose text holds a word of the class `qti-underline`, and then one with a paragraph of the class `qti-align-center`
- **THEN** the word is underlined, and the rules of the other shared CSS classes are downloaded with the second question alone, whose paragraph is centred

#### Scenario: Support not offered
- **WHEN** a candidate completes a test whose PNP document neither activates nor offers `spoken`
- **THEN** no read-aloud code was downloaded

#### Scenario: Catalog card of a support that is off
- **WHEN** an item holds a catalog card of `glossary-on-screen`, and the candidate has not turned that support on
- **THEN** the player loads no code of catalog cards, and shows no control of the glossary once the support is turned off again

### Requirement: Reference device
The player's budgets SHALL be measured in Chromium on a machine running no other build, test, or container, with downloads at 1.6 Mbit/s, uploads at 750 kbit/s, 150 ms added to each round trip, and the processor slowed by `Emulation.setCPUThrottlingRate` at `4 × r` ("Calibration rate"): Lighthouse calibrates its fourfold slowdown of a mid-tier mobile device for a desktop of BenchmarkIndex 1500 to 2000 (Lighthouse, `throttling.md`).

#### Scenario: Download on the reference device
- **WHEN** a page on the reference device downloads a 200,000-byte file
- **THEN** the download takes at least 1.15 seconds: 1 second to transfer 1.6 Mbit and 150 ms of latency

#### Scenario: Machine in the calibrated range
- **WHEN** the budgets are measured on a machine whose Lighthouse BenchmarkIndex is 1750
- **THEN** the processor is slowed fourfold

### Requirement: Calibration rate
A machine's calibration rate `r` SHALL be a rate of `Emulation.setCPUThrottlingRate` at which the Lighthouse BenchmarkIndex measured in a page throttled at `r` is from 1500 to 2000, found by measurement, and 1 on a machine already in that range. Each run of the budgets SHALL record the machine's BenchmarkIndex, `r`, the BenchmarkIndex at `r`, and `4 × r`. A machine whose BenchmarkIndex is below 1500 SHALL record no budget result.

#### Scenario: Slowdown calibrated to the machine
- **WHEN** the budgets are measured on a machine whose Lighthouse BenchmarkIndex is 3000
- **THEN** the processor is slowed at `4 × r`, where `r` is a rate at which the BenchmarkIndex measured in the throttled page is from 1500 to 2000, and the run records 3000, `r`, that BenchmarkIndex, and `4 × r`

#### Scenario: Machine slower than the reference device
- **WHEN** the budgets are measured on a machine whose Lighthouse BenchmarkIndex is 1200
- **THEN** the measurement reports that the machine cannot be slowed to the reference device and records no budget result

### Requirement: Player performance budget
On the reference device, the player SHALL stay within these budgets, code compressed with gzip at its highest level and each timing in one run on a new page:

| Measure | Budget |
|---|---|
| Compressed code loaded before the first item | 56.9 kB |
| Compressed code of each part loaded later | 12.4 kB |
| Compressed font of formulas, on a device without one | 207 kB |
| Navigation start until the first item is visible | 2.5 s |
| Longest interaction to next paint | 200 ms |

#### Scenario: First item on the reference device
- **WHEN** the player loads an attempt on the reference device
- **THEN** the first item is visible within 2.5 seconds of navigation start and at most 56.9 kB of compressed code has been loaded

#### Scenario: First item in the PNP document's language
- **WHEN** a page that names no language loads an attempt whose PNP document asks for Indonesian, and the attempt opens within 1 second
- **THEN** the words of Indonesian alone are loaded before the first item, and nothing is shown in English

#### Scenario: Slow opening in the browser's language
- **WHEN** a page that names no language, in a browser that prefers Indonesian, loads an attempt whose PNP document asks for Indonesian, and the opening takes more than 1 second
- **THEN** the player tells that the attempt is opening in Indonesian, and the words of Indonesian alone are loaded before the first item

#### Scenario: Part loaded later
- **WHEN** the candidate reaches the first item that uses an interaction not yet loaded
- **THEN** at most 12.4 kB of compressed code is loaded for it

#### Scenario: Responding to input
- **WHEN** a candidate selects a choice on the reference device
- **THEN** the next paint follows within 200 ms
