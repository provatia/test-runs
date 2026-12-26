## ADDED Requirements

### Requirement: Photos after the loss of the key
The command that records a key in the place of a lost one SHALL delete the photos that only the lost key opens, and print how many, so that a candidate record says that it holds a photo only where one can be shown.

#### Scenario: Photos sealed under a lost key
- **WHEN** an operator who has lost the key records another, in an installation where one candidate record holds a photo sealed under the lost key, and one a photo sealed under the other
- **THEN** the command prints that 1 photo was deleted, and the second candidate record alone is returned as holding a photo
