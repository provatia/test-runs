# services/operations Specification

## Purpose

Defines what the kernel, the LTI tool, and the assessment platform do alike as services: how each is distributed, configured, migrated, watched, and stopped, what it asks of others, what a browser may do with its answers, and what its log and telemetry hold. What one of them does besides stands in its own specifications.

## Requirements

### Requirement: Release image
Each service SHALL be distributed as a container image that runs its executable, serves the player's or the interfaces' files from the image, takes its configuration only from the environment variables of "Configuration from the environment", and holds the licences, the notices, and the software bill of materials of what its executable is built from.

#### Scenario: Kernel run from its image
- **WHEN** an operator on a machine with only a container runtime starts PostgreSQL, runs the image's migration command against it, and then runs the image with the database URL and a filesystem object store directory
- **THEN** the readiness endpoint reports ready, and a request with an API credential issued from the image's command line lists the tenant's content

#### Scenario: LTI tool run from its image
- **WHEN** an operator runs the image's migration command against a PostgreSQL database, registers the test learning platform and binds a link with the image's commands, and runs the image with the kernel's URL
- **THEN** a learner's launch from the test learning platform shows the player

#### Scenario: Assessment platform run from its image
- **WHEN** an operator runs the image's migration command against an empty database, creates an organisation and an administrator with the image's commands, and runs the image
- **THEN** the administrator opens the invitation link at the image's address and signs in to the staff interface

#### Scenario: What an image is built from
- **WHEN** an operator copies `/usr/share/doc/provatia-<service>` out of the image of a service
- **THEN** its notices and its software bill of materials name, with their versions, the crates that the executable is built from, musl, and the certificate authorities

### Requirement: Installation that runs unattended
The Compose files of the release SHALL have each of their services started again when it stops by itself, and when Docker or its host has started again, also after a crash of either, and SHALL bound what is kept of its log, so that no log fills the disk that the databases write to. One command of the guide SHALL start each service that is away, whatever stopped it, with the release and the settings that it had, and SHALL interrupt none that runs.

#### Scenario: Installation left to itself
- **WHEN** an operator starts the services by the Compose files and their proxy
- **THEN** Docker starts each container again that stops by itself, and every one once Docker starts after a crash, and deletes the oldest of its log beyond the bound

#### Scenario: Services started again after an upgrade that was cut off
- **WHEN** an upgrade is cut off after its images were built, services stop, and an operator gives the command of the guide while candidates answer
- **THEN** each service is back with the earlier release, which its database fits, and PostgreSQL, the kernel, and the proxy ran on

#### Scenario: Services started again beside what was to replace them
- **WHEN** the machine loses its power while an upgrade replaces the services, so that the next container of one that runs, and of one that has stopped, stands beside it and was never started, and an operator gives the command while a backup is written
- **THEN** the one that ran runs on, the one that had stopped is back, and neither of the next is left

### Requirement: Configuration from the environment
Each service SHALL read its configuration from environment variables whose names begin with a prefix, `PROVATIA_` for the kernel, `PROVATIA_LTI_` for the LTI tool, and `PROVATIA_PLATFORM_` for the assessment platform, each command only those it uses, and SHALL stop before doing anything, with exit status 2 and a message naming the variable and not its value, when a variable the command needs is missing or holds an invalid value.

#### Scenario: Required variable missing
- **WHEN** an operator runs `provatia-kernel serve` or `provatia-kernel migrate` without `PROVATIA_DATABASE_URL`, `provatia-lti-tool serve` without `PROVATIA_LTI_PUBLIC_URL`, or `provatia-platform serve` without `PROVATIA_PLATFORM_KERNEL_URL`
- **THEN** the command exits with status 2, naming the variable, and the service's database is unchanged

#### Scenario: Invalid value
- **WHEN** the kernel is started with `PROVATIA_DATABASE_POOL_SIZE` set to `many`
- **THEN** it exits with status 2 and a message naming `PROVATIA_DATABASE_POOL_SIZE`

#### Scenario: Command given the database URLs alone
- **WHEN** `provatia-kernel migrate`, a `provatia-kernel tenant` command, or a `provatia-kernel credential` command runs with the database URL variables set and no object store configured
- **THEN** it reads the database URLs alone and runs

#### Scenario: Address of the kernel with a path
- **WHEN** an operator runs `serve` of the LTI tool or of the assessment platform with an address of the kernel that has a path, such as `https://platform.example/kernel/`, though a candidate's browser asks for the kernel's paths at the root of its origin
- **THEN** the command exits with status 2, naming the variable

### Requirement: Exit status of a command
A command of a service SHALL exit with status 0 when it did what it was given, with status 2 when it refused and changed nothing, since what it was given or what it found must change before it can succeed, and with status 1 when it failed otherwise, such as at a database or a kernel that does not answer. A refusal or a failure SHALL be written to standard error.

#### Scenario: Refusal and failure of a command
- **WHEN** an operator gives a command what it refuses, as an unknown tenant to `provatia-kernel credential list`, or a revoked API credential to `provatia-lti-tool platform register` or `provatia-platform organization create`, and then what it takes, while the database or the kernel it needs does not answer
- **THEN** the first exits with status 2 and the second with status 1, and nothing is registered or created

### Requirement: Version of a release
The executable of each service SHALL print its name and the version of its release when it is run with `--version`, and SHALL name that version in the log record it writes once it listens, so that an operator can tell which release an instance runs.

#### Scenario: Version of a running instance
- **WHEN** an operator runs `provatia-kernel --version`, and starts `provatia-kernel serve`
- **THEN** the command prints the version and exits with status 0, and the instance's record `listening` names the same version

### Requirement: Database over a network
A service SHALL refuse to start, with exit status 2 and naming the variable, when the URL of a database names a host other than the machine it runs on and states neither `sslmode=verify-full` nor `sslmode=disable`, so that no connection goes on unencrypted without the operator having written so, and none trusts a certificate that does not name the server.

#### Scenario: Database on another machine
- **WHEN** an operator starts `serve` of a service with a database URL whose host is `db.example` and that states no `sslmode`, or `sslmode=require`
- **THEN** it exits with status 2, naming the variable and what the URL must state, and not the password, and starts once the URL states `sslmode=verify-full` or `sslmode=disable`

### Requirement: Migrations by a command
Each service SHALL apply the migrations of its schema through its command `migrate` alone, and applying them again SHALL change nothing. It SHALL refuse a database that holds a migration which its release lacks, and every other command one that lacks a migration of its release; each SHALL refuse one that holds a migration as it stood before an edit. A refusal SHALL change nothing and exit with status 2, naming the migration.

#### Scenario: Migrations applied twice
- **WHEN** an operator runs `provatia-lti-tool migrate` twice on an empty database
- **THEN** both runs exit with status 0, and the database holds each table of the tool's schema, with each migration recorded once

#### Scenario: Migration forgotten
- **WHEN** an operator runs any command of the LTI tool but `migrate`, or `provatia-platform serve`, on an empty database, or on one that lacks the last migration of the release
- **THEN** the command exits with status 2, naming the command that migrates, and changes nothing

#### Scenario: Migrating with an earlier release
- **WHEN** an operator runs `provatia-kernel migrate` on a database that a later release has migrated
- **THEN** the command exits with status 2, naming the first migration that its release lacks, and changes nothing

### Requirement: Schema of a later release
Each service SHALL serve a database that a later release has migrated, where each migration that its own release lacks declares that release compatible, so that the earlier release goes on during an upgrade, and again after one that failed. Every command SHALL refuse a database that holds another.

#### Scenario: Earlier release on the schema of the next
- **WHEN** `provatia-kernel serve` runs with a database that a later release has migrated, each of whose migrations declares the kernel's release compatible
- **THEN** it serves

#### Scenario: Later migration not declared compatible
- **WHEN** `provatia-kernel serve` runs with a database migrated by a later release, one of whose migrations does not declare the kernel's release compatible
- **THEN** it exits with status 2, naming that migration

### Requirement: Encoding of a database
`migrate` of each service SHALL refuse a database of another encoding than UTF-8, which does not hold every character of a name or a question, and SHALL name that encoding and how a database of UTF-8 is created, since a database keeps the encoding it was created with.

#### Scenario: Database of another encoding
- **WHEN** an operator runs `migrate` of the LTI tool on a database whose encoding is `SQL_ASCII`
- **THEN** the command exits with status 2, naming `SQL_ASCII` and `ENCODING 'UTF8'`, and the database holds no table

### Requirement: Installation by one command
One command SHALL install PostgreSQL, the kernel, the assessment platform, and the proxy on a host with Docker, given a domain. It SHALL make every secret itself, keep them in one file, in a directory that only its owner can open, and print none. It SHALL end once the platform answers at its public address. Where an installation exists it SHALL change nothing, and say so. The code of a dependency SHALL run in containers alone, those that build it included.

#### Scenario: New host
- **WHEN** an operator gives the command on a host to which the names `kernel` and `exams` of the domain lead
- **THEN** `https://exams.<domain>/health/ready` answers 200, and the file of the secrets belongs to the operator with the mode 600, its directory with 700

#### Scenario: Host without the tools that build
- **WHEN** an operator installs, and later upgrades, on a host that has Docker, and neither Rust, Node.js, nor pnpm
- **THEN** both commands end well

#### Scenario: Port that is taken
- **WHEN** a web server listens at port 443 of one address of the host alone, and an operator gives the command
- **THEN** the command refuses with status 2 before it builds anything, and names the address, and to root the program

#### Scenario: Given twice
- **WHEN** the operator gives it again
- **THEN** the command refuses with status 2, and the file of the secrets and every container are as they were

### Requirement: Certificate of an installation
An installation SHALL obtain the certificate of its names from an authority that speaks ACME (RFC 8555), Let's Encrypt by default, before it builds anything, and SHALL renew it by itself from two thirds of its time on, trying twice a day, unless the operator brings one. The proxy SHALL serve a certificate within 2 minutes after its files changed, whoever changed them, without a command and without failing a request, and go on with the one before while the key is another's.

#### Scenario: Name that leads elsewhere
- **WHEN** an operator installs for a domain whose names do not lead to the host
- **THEN** the command says of each name what the authority met, and ends with status 1 before it builds anything, and no container and no secret is left

#### Scenario: Certificate that is due
- **WHEN** the certificate is due, on a host that has started again, while candidates answer
- **THEN** the proxy serves another that covers the same names, and no request of a candidate to the kernel fails

#### Scenario: Certificate of a copied installation
- **WHEN** a program that follows links copied the directory of the certificate to the host, and the installation starts
- **THEN** the proxy serves the certificate that is issued then

#### Scenario: Certificate that cannot serve
- **WHEN** the certificate that an operator brings does not cover `kernel.<domain>` or `exams.<domain>` by a subject alternative name, has expired, is of an authority that the host does not trust, or lies beside the key of another
- **THEN** the command says which with status 2, before it builds anything

#### Scenario: Certificate issued that the host does not trust
- **WHEN** an operator restores a backup, and the authority that speaks ACME issues a certificate that the host does not trust
- **THEN** the command says so with status 1, before it builds anything, and nothing is restored

#### Scenario: Certificate replaced by hand
- **WHEN** an operator puts a certificate in the place of the one served, and its key a minute later
- **THEN** the proxy serves the one before until the key is there, its log says why, and then it serves the new one

### Requirement: Authority of an institution's own
Wherever the services of an installation, and what obtains its certificate, connect over TLS, they SHALL trust the certificate authorities that the host trusts, so that an institution which signs its own certificates tells the host alone.

#### Scenario: First organisation under an authority of the institution's own
- **WHEN** an operator creates an organisation, and the certificate of `kernel.<domain>` is of an authority that the institution runs, which speaks ACME, and which nothing but the host trusts
- **THEN** the assessment platform reaches the kernel by that name, and the command prints the administrator's link

### Requirement: Installation without the LTI tool
An installation SHALL run without the LTI tool, and ask for none of its settings. One command SHALL add it to a running installation without interrupting an attempt.

#### Scenario: Installation without it
- **WHEN** an operator installs, and gives nothing of the LTI tool
- **THEN** no container, role, or database of it exists, and the proxy serves the two others

#### Scenario: Added while candidates answer
- **WHEN** an operator adds it while 20 candidates answer
- **THEN** `https://lti.<domain>/configuration` answers, and no request of a candidate to the kernel fails

#### Scenario: Added while the certificate is renewed
- **WHEN** an operator adds it at a moment when the installation asks for its certificate by itself
- **THEN** the command waits its turn, and the certificate has the name of the LTI tool too

### Requirement: New organisation by one command
One command SHALL ask for the name of an organisation and for the name and the email address of its first administrator, create a tenant for it alone, the API credential, the organisation, and the administrator, and print the administrator's link. It SHALL refuse a name that an organisation has. When a step is refused, it SHALL remove what it made, and say which step was refused and why.

#### Scenario: Name of an existing organisation
- **WHEN** an operator gives the name of an organisation that exists, in other capitals
- **THEN** the command changes nothing, and says that its administrators invite others themselves

#### Scenario: Address in use
- **WHEN** the email address belongs to a staff member of another organisation
- **THEN** the command says so, and the installation has no more tenants and organisations than before

### Requirement: Backup by one command
One command SHALL write the databases of an installation as of one moment, and then its object store, into a new directory named by that moment, while the services serve. The directory SHALL have that name only once it is complete, and its owner alone SHALL be able to open it. The secrets SHALL NOT be in it.

#### Scenario: Backup while candidates start
- **WHEN** a backup is written while candidates start an examination of the assessment platform, everything the installation held is deleted, and the backup is restored
- **THEN** every candidate goes on with the attempt they had started, or starts one where the backup does not hold it, and ends it

#### Scenario: Backup cut off
- **WHEN** the command is killed before it ends
- **THEN** no directory has the name of a backup, and the restoration refuses what is left

#### Scenario: Disk that fails
- **WHEN** the disk fails as the last of a backup is written to it
- **THEN** the command ends with status 1, and leaves nothing of that backup

### Requirement: Restoration by one command
One command SHALL restore a backup on a host that has the file of the secrets of its time, and build there what that file describes. It SHALL refuse where the kernel has a tenant, and change nothing where it cannot find out. Before any service starts it SHALL move on the positions of events and the versions of open attempts, put off deleting closed examinations and photos, name what has to be ended again, and wait for the operator to confirm. One cut off SHALL leave a kernel that does not start.

#### Scenario: Restoration on a new host
- **WHEN** an operator restores a backup on a host to which the names of the domain lead, with nothing but a copy of the file of the secrets, and the backup holds an organisation that set a retention of 30 days a year ago
- **THEN** no service runs until the operator confirms, no closed examination and no photo is deleted within 7 days, each event recorded from then on has a higher position than any that a client can have read, and a candidate's page that stayed open shows the question at which the backup has the attempt

#### Scenario: Restoration cut off
- **WHEN** the command is killed while it copies the files, and an operator then starts the services
- **THEN** the kernel is not ready and says what its object store lacks, and the command restores the backup once what was left is deleted

#### Scenario: Backup that lacks a file
- **WHEN** an operator restores a copy of a backup that reached the host without one of its files
- **THEN** the command names the file, and changes nothing

#### Scenario: Restoration for practice
- **WHEN** an operator restores a backup on a host to which the names do not lead, with a copy of the file of the secrets and of the certificate
- **THEN** the command goes on with that certificate, asks no authority, and ends once the services of this host answer

#### Scenario: Files that only their owner can open
- **WHEN** an operator installs, restores a backup, or upgrades with a checkout or a copy of the settings that was made with a umask of 077
- **THEN** PostgreSQL and the proxy read what the command copies for them, and the assessment platform serves every file of its interfaces

#### Scenario: Backup from before the LTI tool
- **WHEN** an operator restores a backup that was written before the LTI tool was added, with the file of the secrets as it was after
- **THEN** the tool serves beside the two other services, and knows no learning platform

#### Scenario: Installation in use
- **WHEN** an operator gives the command where the kernel has tenants
- **THEN** it names them, and changes nothing

#### Scenario: Docker that does not say what it holds
- **WHEN** an operator gives the command where an installation is, and Docker fails to list its volumes
- **THEN** the command ends with status 1, and the installation holds what it held

### Requirement: Upgrade by one command
One command SHALL write a backup beside the last one, and then upgrade an installation to the release of its checkout: the kernel first, then the two other services, each once its new release is ready beside the earlier one. When a service does not migrate or become ready, its earlier release SHALL go on, on the database as it is, and the command SHALL print the end of the log of what did not become ready, say which release serves or that neither does, and end with status 1.

#### Scenario: Platform that does not migrate
- **WHEN** the migration of the new assessment platform fails, after the new kernel has taken the place of the earlier one
- **THEN** the earlier platform goes on, beside the new kernel

#### Scenario: Platform that does not start
- **WHEN** the new assessment platform has migrated its database, and is not ready within 60 seconds, or ends five times before
- **THEN** the earlier platform has served throughout, and nothing that was recorded is lost

#### Scenario: Platform that a setting stops
- **WHEN** the settings of the installation, or the Compose files of the new release, hold a value that the assessment platform refuses to start with
- **THEN** the earlier platform, started before with others, has served throughout, and the log that the command prints names the setting

#### Scenario: Platform of which neither release starts
- **WHEN** a setting is one that the assessment platform refuses to start with, and the earlier platform has stopped before the command
- **THEN** the command says that the earlier platform does not become ready either

#### Scenario: Checkout at another path
- **WHEN** the command is given from another checkout than the one that installed the earlier release
- **THEN** it replaces neither PostgreSQL nor the proxy for that, and both start again after the earlier checkout is deleted

#### Scenario: Release that replaces PostgreSQL
- **WHEN** the release changes the image or the configuration of PostgreSQL or of the proxy
- **THEN** each is replaced once the new platform serves, and the command prints for how long answers waited

#### Scenario: Upgrade cut off
- **WHEN** the command is killed once it has stopped the earlier kernel, while it migrates the assessment platform, or before it replaces PostgreSQL, and is given again
- **THEN** it upgrades every service, and no request of a candidate to the kernel has failed

#### Scenario: Upgrade cut off, and given again in vain
- **WHEN** the command is killed while it waits for the new assessment platform, or once it has stopped the earlier kernel, and is given again, and what it starts does not become ready
- **THEN** what served last answers again: the platform of the earlier release, and the kernel that had taken the place of the earlier one

#### Scenario: Upgrade beside a command that was cut off
- **WHEN** a command that an operator gave in the image of the assessment platform was cut off as it started, its container has stood there since before the release that serves, and a new kernel does not become ready
- **THEN** the release that served goes on, and not that of the container

#### Scenario: Upgrade before any backup
- **WHEN** an operator gives the command, and no backup was written before
- **THEN** it changes nothing, and names the command that writes one

### Requirement: Faults of an installation by one command
One command SHALL print what is wrong with an installation, a line for each, and end with status 1, or print nothing and end with status 0. It SHALL find a service that has not answered for 1 minute, a certificate that ends within 10 days, no backup from the last 26 hours, a nightly copy that failed, a disk more than 90 % full, a clock that no time server sets, an attempt's deadline unapplied for 3 minutes, a score unpublished for 1 hour, and a failure the log still tells of after 12 minutes.

#### Scenario: Installation that is well
- **WHEN** an operator gives the command after an upgrade, which wrote a backup
- **THEN** it prints nothing, and ends with status 0

#### Scenario: Installation with faults
- **WHEN** the assessment platform is stopped, the last backup is 27 hours old, the nightly unit failed to copy it to another machine, the disk is 91 % full, no time server sets the clock, a deadline passed 4 minutes ago and is not applied, a score has waited for 2 hours, and the log has told for 18 minutes that following the kernel failed
- **THEN** the command names each of the eight, and ends with status 1

### Requirement: One command at a time
While a command makes an installation, backs it up, restores it, upgrades it, or adds to it, another such command SHALL refuse, and change nothing.

#### Scenario: Given again while it builds
- **WHEN** an operator gives the command that installs, and gives it again while the first builds the images
- **THEN** the second ends with status 2 and says that another command is at work, and the first installs to its end

#### Scenario: Backup of the night during a restoration
- **WHEN** a timer starts a backup while a restoration waits for the operator to confirm
- **THEN** the backup ends with status 2 and says that another command is at work, and the restoration goes on

### Requirement: Health reporting
Each service SHALL serve two endpoints that take no credential: `/health/live`, which answers 200 while the process runs, and `/health/ready`, which answers 200 as soon as the database of the service, and what else its own specification names, has answered the instance, and 503 when it has not within 10 seconds, and from a termination signal on. An instance SHALL log each dependency that did not answer, and why.

#### Scenario: Database unreachable
- **WHEN** the database of an instance can no longer be reached
- **THEN** `/health/ready` answers 503 and `/health/live` still answers 200

#### Scenario: Database that gives no connection
- **WHEN** an instance waits in vain for a connection to its database, because the server refuses one or because the instance's own are all in use
- **THEN** the log says which of the two, and with what words the server refuses

### Requirement: Instance that hangs
An instance that serves and has carried out nothing for 30 seconds, as when its threads all wait for one another, SHALL log that it hangs and end with status 1 within 45 seconds of its last work, since Docker starts a container again that exits, and none that only answers no more (its documentation, "Start containers automatically").

#### Scenario: Instance that hangs
- **WHEN** every thread on which an instance answers requests waits for good
- **THEN** the log says that the instance hangs, and the process ends with status 1

### Requirement: Start while the database fails
An instance whose database server is gone as it starts SHALL write the failure to standard error and end with status 1 within 1 minute of the server's last answer, so that it is started again.

#### Scenario: Database server gone as an instance starts
- **WHEN** the server is gone, without closing its connections, while an instance of any service waits for its answer as it starts
- **THEN** the process writes to standard error that the database failed, and ends with status 1 within 1 minute

### Requirement: Stopping
From a termination signal on, an instance SHALL accept requests for 5 seconds more, since Kubernetes stops routing to a pod while it signals it (its documentation, "Termination of Pods"), each answer closing its connection. It SHALL then accept no connection, answer a request arriving within 1 second on an open one, answer each request that waits for a change as if its wait had elapsed, complete those in progress within 20 seconds, and exit with status 0 within the 30 seconds Kubernetes grants.

#### Scenario: Termination while routed
- **WHEN** a request reaches an instance after a termination signal and before the 5 seconds have passed
- **THEN** the request is answered while readiness answers 503, and the instance accepts no connection once the 5 seconds have passed

#### Scenario: Request as the instance stops accepting
- **WHEN** a request is sent as the 5 seconds end, on a connection the instance has answered before the signal, or on one that has carried none yet
- **THEN** the request is answered, and the answer closes the connection (`Connection: close`, RFC 9112, section 9.6)

#### Scenario: Termination while idle
- **WHEN** a termination signal reaches an instance serving no request
- **THEN** the instance exits with status 0 within 25 seconds of the signal

#### Scenario: Termination during a save
- **WHEN** a termination signal arrives while the kernel records a candidate's response
- **THEN** the response is recorded and acknowledged before the process exits

#### Scenario: Termination during a wait
- **WHEN** a termination signal reaches an instance of the kernel on which a candidate's request has 40 seconds of its wait left, or one of the assessment platform on which those of 200 waiting candidates are open
- **THEN** each request is answered with the state as it is once the instance accepts no connection, and the instance exits within 25 seconds of the signal

### Requirement: Stopping before it serves
An instance SHALL await `SIGINT` and `SIGTERM` from its first step on, since the first process of a container gets neither before it awaits them (Linux, `pid_namespaces(7)`), and would serve until it is killed. Told to stop before it listens, it SHALL log that it stopped, and exit at once with status 0.

#### Scenario: Termination while it starts
- **WHEN** a termination signal reaches an instance of any service that waits for its database as it starts
- **THEN** it exits with status 0 within 5 seconds, before it would give the database up, and its log holds `stopped` and no `listening`

### Requirement: Limit of open files
An instance SHALL raise the soft limit of open files of its process to the hard limit as it starts, since each connection takes a file, each waiting candidate a connection, and Docker Engine 29 starts a container with a soft limit of 1,024 (its release notes).

#### Scenario: More waiting clients than the soft limit
- **WHEN** an instance is started with a soft limit of 128 open files and a higher hard limit, and 200 clients wait on it, each on a connection of its own
- **THEN** it answers the request of another client

### Requirement: Slow request heads
A service SHALL close a connection that has not sent the whole head of a request within 30 seconds of starting to read it, the wait of an idle connection for its next request included, so that clients sending their heads slowly hold no connections for long.

#### Scenario: Request head sent slowly
- **WHEN** a client opens a connection, sends part of a request's head, and sends nothing more
- **THEN** the service closes the connection 30 seconds after it started reading the head, and answers no request on it

### Requirement: Answers sent as they are read
A service SHALL send each part of an answer as soon as it has it, without waiting for the client to acknowledge the part before.

#### Scenario: Files asked for one after another
- **WHEN** a client on Linux asks for a file of less than 2 KB 20 times on one connection, and the service reads the file after it has sent the head of the answer
- **THEN** the files take less than 20 milliseconds each

### Requirement: HTTPS alone
Every answer of a service SHALL carry `Strict-Transport-Security: max-age=31536000; includeSubDomains`, so that a browser that has reached it once over HTTPS sends it no request over HTTP for a year, on which a person on the network would read a password typed into the sign-in page (OWASP ASVS 5.0.0, requirement 3.4.1).

#### Scenario: Pages and answers read over HTTPS
- **WHEN** a browser opens the sign-in page of the staff interface, the address of an answer of the assessment platform's API, and the LTI tool's key set
- **THEN** each response carries `Strict-Transport-Security: max-age=31536000; includeSubDomains`

### Requirement: Addresses kept from other sites
Every answer of a service SHALL carry `Referrer-Policy: same-origin`, and a page of the LTI tool `strict-origin`, so that a browser names to no other site an address, which may hold a grant, a login hint, or the number of a score report (OWASP ASVS 5.0.0, requirement 3.4.5). The tool's pages name its origin, since under `same-origin` a browser posts a deep linking response with `Origin: null`, which a learning platform may refuse.

#### Scenario: Page and answer of the LTI tool
- **WHEN** a login request arrives from an issuer that is not registered, and a browser opens the key set
- **THEN** the page that refuses the login carries `Referrer-Policy: strict-origin`, and the key set `Referrer-Policy: same-origin`

#### Scenario: Page of a score report
- **WHEN** a browser opens the page of a score report, or the address of an answer of the assessment platform's API
- **THEN** the response carries `Referrer-Policy: same-origin`

#### Scenario: Asset that loads from another site
- **WHEN** a browser opens the address of an asset at the kernel
- **THEN** the response carries `Referrer-Policy: same-origin`

### Requirement: Answers a browser does not run
An answer of a service that is neither a page nor a file SHALL carry `Content-Security-Policy: default-src 'none'; base-uri 'none'; frame-ancestors 'none'; sandbox`, and every answer `X-Content-Type-Options: nosniff`, so that a browser that opens its address runs nothing of it, shows it in no frame, and reads it as no other type than the one stated (OWASP ASVS 5.0.0, requirements 3.4.3, 3.4.4, and 3.4.6).

#### Scenario: Answer opened in a browser
- **WHEN** a browser opens the address of an item at the kernel without an API credential, that of an answer of the assessment platform's API, or the LTI tool's key set
- **THEN** the answer carries both headers, and `Cache-Control: no-store`

### Requirement: Answers a browser does not keep
An answer of a service SHALL carry `Cache-Control: no-store`, so that a computer that candidates or staff share keeps no question, response, or result in its browser's cache, unless it is a page, a file of a bundle, or an asset at its asset URL, which is stored until the URL expires ("Asset URL lifetime" in `specs/kernel/candidate-session`).

#### Scenario: Attempt read in a browser
- **WHEN** a candidate's browser reads the item on screen, saves a response, downloads a file of the attempt, ends the attempt, and reads its review
- **THEN** each response carries `Cache-Control: no-store`

#### Scenario: Computer shared after an attempt
- **WHEN** a candidate ends an attempt in a browser, goes back to its page, and closes the browser
- **THEN** the player shows the completed attempt, and the browser's cache on disk holds no response of the HTTP API but assets

### Requirement: Files of a bundle
A service SHALL send a script or a stylesheet of the player or of an interface as a copy compressed when the bundle was built, with Brotli or else gzip, to a browser that accepts the coding. It SHALL let a browser keep a file whose name is derived from its content for a year without asking for it again, SHALL have a browser ask whether any other file changed before each use, and SHALL answer 404 for a file of that kind it does not hold.

#### Scenario: First load of a bundle
- **WHEN** a browser that accepts Brotli and gzip loads the staff interface for the first time, and one that accepts gzip alone the player
- **THEN** each script and stylesheet arrives compressed, with Brotli for the first and with gzip for the second

#### Scenario: Bundle loaded again
- **WHEN** the browser loads the staff interface, or the player's page, again on the next day, after no new release
- **THEN** it asks whether the page, or `provatia-player.js`, changed, and asks for no script whose name is derived from its content

#### Scenario: File of an earlier release
- **WHEN** a page open since an earlier release asks for a script that the release installed since does not hold
- **THEN** the service answers 404, with no page in the script's place and no instruction to keep the answer

### Requirement: Bounded requests to another service
Every request that the LTI tool and the assessment platform make, to the kernel or to a learning platform, SHALL fail when no connection is made within 10 seconds, or when its response is not read within 30 seconds of sending, beyond the wait a waiting read of the event log asks for. The import of a package and the storing of a file SHALL have 10 minutes in place of the 30 seconds, as long as the kernel gives either to arrive.

#### Scenario: Key set URL that never answers
- **WHEN** a launch needs a key set whose URL accepts the connection and never answers
- **THEN** the LTI tool refuses the launch 30 seconds after sending the request for the key set

#### Scenario: Score service that accepts no connection
- **WHEN** the learning platform's score service accepts no connection
- **THEN** the request to the score service fails 10 seconds after the LTI tool began to connect, and the score stays waiting

#### Scenario: Kernel that never answers
- **WHEN** an author lists the item bank while the kernel accepts the connection and never answers
- **THEN** the assessment platform responds with 503 and `kernel_unavailable` 30 seconds after sending its request

#### Scenario: Package that takes the kernel minutes
- **WHEN** an author imports a package, or stores a file of a question, and the kernel answers 9 minutes after it was sent
- **THEN** the request succeeds

#### Scenario: Kernel that never answers an import
- **WHEN** an author imports a package while the kernel accepts the connection and never answers
- **THEN** the assessment platform responds with 503 and `kernel_unavailable` 10 minutes after sending its request

### Requirement: Redirects not followed
The LTI tool and the assessment platform SHALL follow no redirect that the kernel or a learning platform answers a request with, and SHALL treat it as a failure, since the address an operator gave is the one trusted with a credential, a score, or candidates' data, and a browser's rule turns a redirected `POST` into a `GET`, whose answer says nothing of the request.

#### Scenario: Score service that redirects
- **WHEN** the learning platform's score service answers a score with 303 and the address of its sign-in page, which answers 200
- **THEN** the score stays waiting and is retried on the schedule, and the LTI tool logs a warning naming the learning platform

#### Scenario: Kernel that redirects
- **WHEN** the kernel's address answers a request with 307 and another address
- **THEN** nothing is sent to the other address, and the request fails

### Requirement: Requests through a database failure
A request whose database server is gone, lacks disk or memory, or has ended its transaction as silent, SHALL be answered with 503 within 1 minute of the server's last answer, by an API with the code `temporarily_unavailable` and by the LTI tool with a page that says to try again in a moment, and the instance SHALL serve requests again within 1 minute once another answers in its place. A request that waits for a change SHALL hold no connection meanwhile, and SHALL NOT be ended so for its wait.

#### Scenario: Database server gone during requests
- **WHEN** the server is gone while every connection of an instance serves a request, and the database answers on new connections
- **THEN** each request is answered with 503, and the instance then serves the next

#### Scenario: Database server stopped during requests
- **WHEN** the server ends the connection of a request it serves, as it does when it stops, and answers on new connections
- **THEN** the request is answered with 503, and the instance then serves the next

#### Scenario: Instance that stood still within a transaction
- **WHEN** an instance stands still within the transaction of a request, as a suspended machine does, until the server ends the transaction for its silence, and then goes on
- **THEN** the request is answered with 503

#### Scenario: Full disk of the database server
- **WHEN** a statement of a request needs more room on the disk of the database server than is left, which the server answers with `disk_full`
- **THEN** the request is answered with 503

#### Scenario: Database server gone between requests
- **WHEN** the server is gone while no connection of an instance serves a request, and the database answers on new connections
- **THEN** the next request is served

#### Scenario: Request while the database server is gone
- **WHEN** the host of the database server is gone as a user follows a login initiation
- **THEN** the LTI tool answers with 503 and a page that says to try again in a moment

#### Scenario: Database server gone as a wait ends
- **WHEN** the server is gone as a candidate's request to the kernel that waited for a change reads the attempt's state again
- **THEN** the request is answered with 503 and `temporarily_unavailable`, which a page of any origin can read

#### Scenario: Wait longer than a silence
- **WHEN** a request to the kernel for an attempt's state and one for events wait for 55 seconds, and nothing changes
- **THEN** each is answered with 200 once its wait has elapsed

### Requirement: More requests than an instance serves
An instance asked for more than its connections to the database serve SHALL keep each of them at work for one request after another, and SHALL refuse the others with 503 and `Retry-After`, an API with the code `temporarily_unavailable`: each that has waited 10 seconds for a connection and, once requests have waited at every moment of the last 10 seconds, each that has waited a quarter of a second for its first. It SHALL close no connection because the wait of a request for it has ended.

#### Scenario: Twice as many requests as an instance serves
- **WHEN** an instance of one connection, which each request holds for 20 milliseconds, is sent a request every 10 milliseconds for a minute
- **THEN** it serves 3,000 of them within the minute, and from the 20th second on none waits for longer than a quarter of a second

#### Scenario: Four hundred requests at once
- **WHEN** 400 requests come to that instance at once, and 400 more 12 seconds later
- **THEN** it serves them all, one after another

#### Scenario: Requests refused as their turn comes
- **WHEN** a hundred clients ask an instance of one connection, each again once it is answered, so that the wait of some ends as the connection becomes free
- **THEN** these are refused, and the connection that served the first request serves the last

#### Scenario: Request that has begun its work
- **WHEN** requests have waited for 10 seconds, no connection becomes free, and a request asks for one and then for another
- **THEN** it waits a quarter of a second for the first, and 10 seconds for the second

### Requirement: Structured logs
Each service SHALL write its log to standard output as structured records, one for each request, holding the method, the route it matched, the status, the duration, and the `code` of a refusal. A request dropped before its response, as when its client closes the connection, SHALL be recorded with the error `aborted` in place of the status, in its log record and in its metrics.

#### Scenario: Request record
- **WHEN** the kernel answers a request for `/v1/content/itm_01`
- **THEN** one structured record on standard output holds the method, the route `/v1/content/{content}`, the status, and the duration

#### Scenario: Request whose client disconnects
- **WHEN** a client closes its connection while its waiting read of the event log is open
- **THEN** one structured record holds the route `/v1/events`, the error `aborted`, and no status, and the request metrics count the request with the error type `aborted`

### Requirement: Who made a request
The record of a request SHALL name, once the request is authenticated, who it came from: at the kernel the tenant, and the API credential or the attempt; at the assessment platform the staff member, the platform credential, or the entry.

#### Scenario: Record of a refusal
- **WHEN** an API credential without the scope `deliveries:write` asks the kernel for a delivery, and a candidate asks for another candidate's attempt
- **THEN** the record of the first holds the code `missing_scope` and the credential's identifier, and that of the second the code `not_found` and the identifier of the candidate's own attempt

#### Scenario: Refusal of staff
- **WHEN** a marker asks the assessment platform for the staff members, and a platform credential without the scope `candidates:read` for the candidates
- **THEN** the records of the two requests hold the refusals' codes, and the identifiers of the marker and of the credential

### Requirement: Metrics and traces
Each service SHALL export through OpenTelemetry, to the endpoint its configuration sets, a trace and the duration of each request, the share of its connections to the database in use, and the metrics its own specification names, and SHALL attempt no export, and read nothing from its database for one, when no endpoint is set. Of the exports of a signal that fail in a row it SHALL log the first, with the reason, and then the first that the collector takes.

#### Scenario: Collector configured
- **WHEN** an OpenTelemetry endpoint is configured and a candidate saves a response
- **THEN** the collector receives a trace of the request, and the request counters and latency histogram include it

#### Scenario: Collector that refuses exports
- **WHEN** the collector answers 404 to three exports of metrics in a row, and then takes the fourth
- **THEN** the log holds one record of the level `error` with the collector's address and the 404, and after it one that says that the metrics are exported again

#### Scenario: No endpoint configured
- **WHEN** the kernel runs with no OpenTelemetry endpoint configured, a collector listens on `127.0.0.1:4318`, the default OTLP/HTTP address, and a candidate saves a response
- **THEN** the collector receives nothing, and the kernel does not read its gauges

#### Scenario: Only the standard endpoint variable set
- **WHEN** the kernel runs with `OTEL_EXPORTER_OTLP_ENDPOINT` naming a collector and no endpoint of its own configured, and a client lists content
- **THEN** the collector receives nothing

#### Scenario: Database connections in use
- **WHEN** 8 connections of a database's pool of 32 are in use
- **THEN** the metric of connections in use reports 0.25 for that database

### Requirement: Trace context
Each service SHALL make each request's span a child of the W3C Trace Context the request's `traceparent` and `tracestate` headers carry, SHALL send the current trace context with each request it makes, and SHALL write the trace and span identifiers of the current span in each log record written while one is current.

#### Scenario: Request with a traceparent
- **WHEN** a client sends a request with the `traceparent` `00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01`
- **THEN** the request's log record has the `trace_id` `4bf92f3577b34da6a3ce929d0e0e4736`, and the request's span is exported in that trace

#### Scenario: Request a service makes
- **WHEN** the LTI tool fetches a learning platform's key set, or the assessment platform starts an attempt at the kernel, within the trace `4bf92f3577b34da6a3ce929d0e0e4736`
- **THEN** the request carries a `traceparent` that names the trace
