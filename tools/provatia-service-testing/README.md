# Service testing

`provatia-service-testing` holds what the tests of more than one crate need. Each helper has a timeout, so that a service or a child process that stops answering fails a test and does not hang it.

| Helper | Is |
|---|---|
| `TestDatabase` | A PostgreSQL database of the test's own, dropped with it, or by the next run where its process was killed, on the server of [Configuration](../../docs/testing.md#configuration); its dump; its copy, restored from one; its connections ended and refused; one whose owner is no superuser, as an installation has it; one of another encoding; and one whose clock is off the server's |
| `server_url` | The URL of that server's own database, for a test that needs no table |
| `StatementLog` | The statements that a database is sent, so that a test counts them |
| `foreign_keys_without_an_index` | The foreign keys for which a deletion reads the whole table |
| `rows_by_table` | How many rows of a tenant, or of another owner, each table holds, the tables read from the catalogue, so that a test of a removal misses none that a migration adds |
| `refuse_limited_deletions` | A database that refuses to delete a row in a statement with a time limit, by which a test of a removal knows that many rows do not cut it short |
| `LocalServer`, `StandIn` | A router on a local port; a server that gives one answer and keeps what it was asked |
| `free_address` | An address on which nothing listens, and which the system gives to nobody else until the server a test starts listens on it |
| `FreezingProxy` | A server that is gone without closing a connection, or that answers late |
| `CuttingProxy` | A PostgreSQL server whose connection is lost at one message of a transaction |
| `wait_for_locks` | That as many connections to a database wait for a lock, by which a test knows that its requests wait for each other |
| `database_now` | The time by a database's own clock, with which a test compares what `now()` stored there, since that clock and the test's differ |
| `pass_time` | An hour that passes at once by the clock of a database that has its own, so that a test of a time limit does not wait for it |
| `assert_commands_told` | A guide that gives each command of a service with every option it takes |
| `Description` | A service's OpenAPI description, which a response must match, with no member or status it does not name |
| `LogCapture`, `metric_data` | The log records of the test's process, and the metrics a `StandIn` received as a collector |
| `http_client`, `output`, `output_with_input`, `output_within` | Requests, and child processes |
| `stops_while_it_starts` | A service that is told to stop while it waits for its database |
| `content` | The packages of `content/`: the files of `content/planets`, one file, the package with one file edited, a ZIP archive of files, or a writer of one to which a test adds entries; and the files of any other package whole |
| `validate_against_schema`, `validate_all_against_schema` | Documents held to an XSD of QTI 3, by one run of `xmllint` |
| `remove_on_drop`, `seconds_since_epoch` | What the helpers above and the tests of tokens use |
