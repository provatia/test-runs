# Installation

What installs the kernel, the LTI tool, and the assessment platform from their release images with Docker Compose, as [Installing](../docs/installing.md#on-one-machine) says how.

## Layout

| Path | Holds |
|---|---|
| `compose.yaml` | PostgreSQL and the three services, on a network of their own |
| `compose.host-network.yaml` | Given after it on one machine: the three services share the host's network |
| `compose.proxy.yaml`, `proxy/` | Given after it: nginx, which publishes the three over HTTPS with the bounds of [In front of the services](../docs/installing.md#in-front-of-the-services), its configuration, and the page it shows while a service does not answer |
| `create-databases.sh` | Creates the role and the database of each service |
| `test/` | `pnpm test-installation` ([Testing](../docs/testing.md)), with the administrator who signs in and publishes an examination, the candidates who take it before and after a backup is restored, those who answer during an upgrade and the loss of a server, and the requests beyond the proxy's bounds; and `compose.public-api.yaml`, which `pnpm test-public-api` gives after `compose.yaml`: a kernel reachable through its HTTP API alone, which shares the host's network and reaches PostgreSQL, whose only network is its loopback interface, through a socket in a volume |
