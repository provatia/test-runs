# services/secrets Specification

## Purpose

Defines how the kernel, the LTI tool, and the assessment platform keep the secrets they must read back: encrypted under a key that their operator holds and can replace.

## Requirements

### Requirement: Secrets a service reads back
The LTI tool SHALL store the API credential of a registration and the private part of a signing key, and the assessment platform an organisation's API credential, a two-step verification secret, an access code, a photo, a report key's private part, a start code secret, and a quit password of Safe Exam Browser, only encrypted. The kernel keeps the credentials of CAT engines so too ("CAT engine credentials at rest" in `specs/kernel/adaptive-delivery`).

#### Scenario: Copy of the database
- **WHEN** a person reads every row of the database of an LTI tool with a registered learning platform and a signing key, or of an assessment platform with a published examination whose start code is released and whose quit password is drawn, photos of its candidates, and issued score reports, without the key
- **THEN** no row holds one of these secrets in a form that can be read

### Requirement: Key of the secrets
Each of these secrets SHALL be encrypted under the key of `PROVATIA_CAT_CREDENTIAL_KEY`, `PROVATIA_LTI_SECRET_KEY`, or `PROVATIA_PLATFORM_SECRET_KEY`, 32 bytes written in base64, so that it decrypts in its own row alone. `serve`, and each command that reads or stores one of these secrets, SHALL refuse with exit status 2 when the keys it is given do not decrypt what the database holds.

#### Scenario: Secret moved to another row
- **WHEN** a person who can write the LTI tool's database, without the key, copies the encrypted API credential of one registration to another, or an encrypted signing key to another row
- **THEN** the tool uses neither, and a login of the registration fails

#### Scenario: Another key
- **WHEN** an operator runs `serve` of the kernel, the LTI tool, or the assessment platform with a key other than the one the database's secrets were encrypted under
- **THEN** the command exits with status 2, naming the variable of the key and not its value

### Requirement: Replacement of the key
A service SHALL encrypt under its first key alone, and also read what is encrypted under the second, that of `PROVATIA_SECOND_CAT_CREDENTIAL_KEY`, `PROVATIA_LTI_SECOND_SECRET_KEY`, or `PROVATIA_PLATFORM_SECOND_SECRET_KEY`. Its command `replace-key` SHALL encrypt every stored secret again under the first while instances serve, and exit with status 0, printing how many it encrypted, once none is left under the second. Run again, it SHALL go on where it stopped.

#### Scenario: Key replaced during an adaptive attempt
- **WHEN** a candidate is at the first stage of an adaptive section, an operator runs `provatia-kernel replace-key`, and the kernel is then given the new key alone
- **THEN** the candidate receives the next stage, and no row holds a credential encrypted under the old key

#### Scenario: Key replaced while the LTI tool serves
- **WHEN** an instance that seals under the old key and reads the new one serves, the signing key is rotated and a learning platform registered under the new key, and an operator runs `provatia-lti-tool replace-key`
- **THEN** the instance answers the logins of every registration and publishes every signing key, during the run and after it, and the command prints the number of secrets it encrypted again, after which no row holds one encrypted under the old key

#### Scenario: Key replaced while the assessment platform serves
- **WHEN** an instance that seals under the first key and one that seals under the second serve one database, and an operator runs `provatia-platform replace-key`
- **THEN** a candidate enters an access code issued under either key on either instance, during the run and after it, and the command prints the number of secrets it encrypted again, after which no row holds one encrypted under the second key

#### Scenario: Replacement interrupted
- **WHEN** a run of `replace-key` is killed after it encrypted some of the secrets, and the operator runs it again
- **THEN** each secret is still read after the first run, and the second encrypts the rest

#### Scenario: Second key taken away too soon
- **WHEN** an operator starts the kernel, the LTI tool, or the assessment platform with the new key alone before `replace-key` has ended, and again after it
- **THEN** the first start exits with status 2, naming the variable of the key, and the second serves

#### Scenario: Publication repeated across the replacement
- **WHEN** a coordinator publishes an examination with an idempotency key, the key of the assessment platform is replaced, and the request is repeated within 24 hours
- **THEN** the examination is answered as it was published
