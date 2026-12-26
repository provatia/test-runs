# Platform testing

`@provatia/platform-testing` holds the helpers the TypeScript tests of the assessment platform share; Layout lists each.

## Commands

| Command | Does |
|---|---|
| `pnpm --filter @provatia/platform-testing test` | Runs the unit tests of `test/` in Node.js |

## Layout

| Path | Holds |
|---|---|
| `src/platform.ts` | `startPlatform`, which serves the platform for a suite, with an organisation of its own; the operator's commands that create an administrator and reset a sign-in; and the scopes of the organisation's API credential |
| `src/staff-members.ts` | The enrolment of a staff member through a sign-in link |
| `src/staff-session.ts` | The staff session that a suite's setup signs in and its tests keep fresh, and requests of the API with it or with a platform credential |
| `src/staff-screens.ts` | Steps on the screens of the staff interface, such as signing in and entering a time |
| `src/candidates.ts` | A candidate of an examination of `content/examination`, from the access code to the end of the attempt, by requests |
| `src/examinations.ts` | An open examination of `content/examination` with as many entries as asked for |
| `src/packages.ts` | The archive of a package of `content/` with its documents edited |
| `src/report-document.ts` | A PDF document of score reports read back: what each page says to a screen reader, and its QR code to a decoder |
| `src/portable-answer.ts` | The answer to the portable custom interaction of `content/portable` |
| `src/authenticator.ts` | The codes that an authenticator app shows |
| `src/requests.ts` | A request that is given up after 60 s |
| `src/stand-in.ts` | The pages of a built interface, without a service: a test gives the answers of the platform and of the kernel |
| `src/screen-check.ts` | What every screen is checked for: its strings, headings, and layout, WCAG 2.2 AA in each variant of the theme, its controls reached with Tab, and the endpoints it asks |
| `src/string-pairs.ts` | Each string of an interface in English beside the one in Indonesian |
| `test/` | The unit tests of the codes and of the screen check |

`startPlatform` seals the platform's secrets under the key of `scripts/serve-local.sh`, which a database records the first time it is given one, so a suite runs on a database that has seen no other key. It gives the tests the platform's public URL and the organisation through the environment, which Playwright's workers inherit from the setup.
