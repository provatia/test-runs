# Local services

The PostgreSQL and the object store of the tests and of the [local start](../README.md#run-the-whole-system-locally), run by `compose.yaml`. Every port is bound to `127.0.0.1`, and the credentials below exist only in these containers.

## Commands

| Command | Does |
|---|---|
| `docker compose --file local-services/compose.yaml up --detach --wait` | Starts the services and waits until they are ready |
| `docker compose --file local-services/compose.yaml down` | Stops them, keeping the data |
| `docker compose --file local-services/compose.yaml down --volumes` | Stops them and deletes the data |

## Layout

| File | Holds |
|---|---|
| `compose.yaml` | The services, with their images pinned by digest |

## Services

```mermaid
flowchart LR
  subgraph host["Host"]
    start["pnpm serve-local"]
    tests["Tests"]
  end
  subgraph compose["local-services/compose.yaml"]
    pg[("PostgreSQL, :5433")]
    seaweedfs[("SeaweedFS, S3 :8334")]
  end
  start -- "provatia_kernel, provatia_platform" --> pg
  start -- "a bucket, provatia-kernel" --> seaweedfs
  tests -- "a database each" --> pg
  tests -- "a bucket each, of the kernel's" --> seaweedfs
```

| Service | Address on the host | Access | Answers with |
|---|---|---|---|
| PostgreSQL | `127.0.0.1:5433` | User `provatia`, password `provatia`; databases `provatia_kernel` and `provatia_platform`, which the local start creates where they are missing | `docker compose --file local-services/compose.yaml exec postgres psql --username=provatia --dbname=postgres --command='SELECT version()'` |
| SeaweedFS | `http://127.0.0.1:8334` (S3) | Any bucket: with no credential configured, every S3 operation is permitted without authentication (SeaweedFS wiki, [S3-Credentials](https://github.com/seaweedfs/seaweedfs/wiki/S3-Credentials)), and the kernel's tests sign their requests with the credential `provatia`, which it serves | `curl --write-out '%{http_code}\n' --request PUT http://127.0.0.1:8334/provatia` |

`POSTGRES_INITDB_ARGS` takes effect only when the data volume is created, so a change of it needs `down --volumes`.

PostgreSQL does not wait for the disk (`fsync=off`), since each test creates and drops a database, and each drop would wait until all the tests' writes had reached it. A crash of the host may therefore lose every local database: nothing kept there may be the only copy, and no installation may copy the setting. After such a crash, recreate them with `down --volumes`.

It hashes a password in one round (`scram_iterations=1`) in place of 4,096, which a client repeats at each connection. In a build without optimisation these took 0.08 of the 0.09 seconds of a processor that a command of the kernel used, and 11 of the 59 that 34 tests of the LTI tool did. No installation may copy this setting either: the rounds slow down whoever guesses a password from a stolen hash.

PostgreSQL keeps the last hour of its log.

## Edited migrations

Before the first release a migration is edited in place ([Releasing](../docs/releasing.md#compatibility)), and `provatia-kernel migrate` then refuses a database migrated by an earlier commit, reporting that the migration was modified. Recreate the databases with `down --volumes` and start the services again.
