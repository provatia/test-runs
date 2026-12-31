# Installation

What installs the kernel, the assessment platform, and the LTI tool on one machine from their release images, as [Installing](../docs/installing.md#on-one-machine) says how, and keeps them, as [Operating](../docs/operating.md) does.

## Layout

| Path | Holds |
|---|---|
| `installation.sh` | A command each to install, to create an organisation, to write and restore a backup, to upgrade, to add the LTI tool, and to find what is wrong |
| `compose.yaml` | PostgreSQL and the three services, on a network of their own, the LTI tool behind a profile |
| `compose.proxy.yaml`, `proxy/` | Given after it: nginx, which publishes the services over HTTPS with the bounds of [In front of the services](../docs/installing.md#in-front-of-the-services), its configuration, the page it shows while a service does not answer, and what obtains and renews its [certificate](../docs/installing.md#the-certificate) |
| `create-databases.sh` | Creates the roles and the databases of the kernel and of the assessment platform |
| `test/` | `pnpm test-installation` ([Testing](../docs/testing.md)): `test.sh`, the administrator who signs in and publishes an examination, the candidates who take it before and after a backup is restored, those who answer during an upgrade and the loss of a server, and the requests beyond the proxy's bounds; `compose.authority.yaml`, the authority that issues the test's certificates; and `compose.host-network.yaml`, with which the services share the host's network, for a browser and a learning platform that do not know the proxy's certificate |
