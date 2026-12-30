# Migrations

The SQL migrations of the kernel's schema, which `provatia-kernel migrate` applies in order. Each file holds one subject and is named `<four digits>_<subject>.sql`, numbered from `0001` without gaps, as are those of the two other services, each of which has a `schema_compatibility` of its own. It begins with the sentence `<Subject>: <what it holds>.`, and each table has a comment of its own unless that sentence describes it whole.

A database's schema version is the number of the last migration applied to it. A release serves a database of its own schema version, the number of its last migration, whose migrations it embeds as they stand, which it checks against the checksums the database records; and one of a later version whose every later migration declares the release's version compatible:

| Declaration | Declares |
|---|---|
| `INSERT INTO schema_compatibility (version, oldest_compatible_version) VALUES (<its number>, <N>);`, a statement of the migration | A release of schema version `<N>` or later may serve the database once the migration is applied, recorded in the migration's own transaction. Without it, only a release that embeds the migration may |
| `-- Removes what no supported release uses.`, a line of its opening comment | The migration is a removal, which the migration check lets drop and rename |

A migration that declares compatibility leaves the database one the earlier release serves, which two checks of the kernel's tests enforce, comments aside and strings and dollar-quoted bodies read as single words:

| Test | Fails on |
|---|---|
| `every_migration_declaring_compatibility_only_adds` | A migration that declares compatibility, is not a removal, and holds a statement of a form not known to leave the earlier release's reads and writes working. The forms known are: creating a table, a view, or a function, never replacing one, and any change to a table the migration creates; adding to another table one column, nullable or with a default; a policy that is not restrictive, a trigger running a function the migration creates, and a comment; a grant, the revocation of what the migration granted or of a right on a function it creates, and a new owner of such a function; and the migration's own `statement_timeout`, and the declaration. An index on a table that has rows is none, since nobody writes them while it is built. A migration that declares no compatibility is served by no earlier release, so it may hold any statement |
| `released_migrations_stay_and_later_ones_declare_compatibility` | From the first release tag `v<version>` on ([Releasing](../../../docs/releasing.md#making-a-release)): a migration of the last release that changed or is gone, and a later one that declares none compatible with its own number. It reads the tags from git, and fails in a shallow clone, which lacks them |

Until the first release, a change to a subject edits the migration that holds it ([Releasing](../../../docs/releasing.md#compatibility)), and a new migration holds only a subject that no earlier one holds; [Local services](../../../local-services/README.md#edited-migrations) says how to recreate a database migrated before the edit.
