# Local services

The services the kernel, the LTI tool, the assessment platform, and their tests use in development, run by `compose.yaml`. `installation.yaml` installs the three services from their release images ([Kernel](../docs/kernel.md#installation)). Every port is bound to `127.0.0.1`, and the credentials below exist only in these containers.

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
| `postgres-init.sql` | Creates the databases |
| `installation.yaml` | An installation: PostgreSQL, and the kernel, the LTI tool, and the assessment platform built from their release images, on a network of their own |
| `installation-host-network.yaml` | The installation on one machine, its three services sharing the host's network |
| `installation-proxy.yaml` | The installation published over HTTPS by a proxy, with the bounds of [In front of the services](../docs/kernel.md#in-front-of-the-services) |
| `installation-proxy/` | The configuration of that proxy, nginx, and the page it shows while a service does not answer |
| `installation-public-api.yaml` | The installation's kernel reachable through its HTTP API alone: it shares the host's network, and reaches PostgreSQL, which has no network but its loopback interface, through a socket in a volume |
| `installation-init.sh` | Creates the role and the database of each service of the installation |
| `otel-collector.yaml` | The collector's pipelines: traces and metrics in over OTLP, its log out |

## Services

```mermaid
flowchart LR
  subgraph host["Host"]
    kernel["Kernel, :8080"]
    tool["LTI tool, :8081"]
    platform["Assessment platform"]
    tests["Tests"]
  end
  subgraph compose["local-services/compose.yaml"]
    pg[("PostgreSQL, :5433<br/>provatia_kernel_1, provatia_kernel_2,<br/>provatia_lti, provatia_platform")]
    collector["OpenTelemetry Collector<br/>OTLP/HTTP :4319"]
    seaweedfs[("SeaweedFS, S3 :8334")]
  end
  kernel --> pg
  tool --> pg
  platform --> pg
  tests --> pg
  tests -- "PROVATIA_TEST_S3_ENDPOINT" --> seaweedfs
  kernel -. "PROVATIA_OTLP_ENDPOINT" .-> collector
  kernel -. "PROVATIA_S3_ENDPOINT" .-> seaweedfs
```

| Service | Address on the host | Access | Answers with |
|---|---|---|---|
| PostgreSQL | `127.0.0.1:5433` | Databases `provatia_kernel_1`, `provatia_kernel_2`, `provatia_lti`, and `provatia_platform`; user `provatia`, password `provatia` | `docker compose --file local-services/compose.yaml exec postgres psql --username=provatia --dbname=provatia_platform --command='SELECT current_database()'` |
| OpenTelemetry Collector | `http://127.0.0.1:4319` (OTLP/HTTP), not the default 4318, which the kernel's tests keep free | Prints the traces and metrics it receives to its log | `curl --write-out '%{http_code}\n' --header 'Content-Type: application/json' --data '{"resourceSpans":[]}' http://127.0.0.1:4319/v1/traces` |
| SeaweedFS | `http://127.0.0.1:8334` (S3) | Any bucket: with no credential configured, every S3 operation is permitted without authentication (SeaweedFS wiki, [S3-Credentials](https://github.com/seaweedfs/seaweedfs/wiki/S3-Credentials)), and the kernel's tests sign their requests with the credential `provatia`, which it serves. The data is in an anonymous volume, which `down` keeps and `down --volumes` deletes ([`docker compose down`](https://docs.docker.com/reference/cli/docker/compose/down/)) | `curl --write-out '%{http_code}\n' --request PUT http://127.0.0.1:8334/provatia` |

Two kernel databases exercise the routing of tenants to their database. `postgres-init.sql` and `POSTGRES_INITDB_ARGS` take effect only when the data volume is created, so a change to either needs `down --volumes`.

PostgreSQL does not wait for the disk (`fsync=off`), since each test creates and drops a database, and each drop would wait until all the tests' writes had reached it. A crash of the host may therefore lose every local database: nothing kept there may be the only copy, and no installation may copy the setting. After such a crash, recreate them with `down --volumes`.

PostgreSQL keeps the last hour of its log.

## Edited migrations

Before the first release a migration is edited in place ([Releasing](../docs/releasing.md#compatibility)), and `provatia-kernel migrate` then refuses a database migrated by an earlier commit, reporting that the migration was modified. Recreate the databases with `down --volumes` and start the services again.

## Telemetry

With the collector as its endpoint, the kernel's traces and metrics appear in the collector's log; [Kernel](../docs/kernel.md#logs-and-telemetry) lists the signals:

```sh
PROVATIA_OTLP_ENDPOINT=http://127.0.0.1:4319 cargo run --package provatia-kernel -- serve
docker compose --file local-services/compose.yaml logs --follow otel-collector
```
