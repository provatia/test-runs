-- Installation: its identifier, which its first instance chose, once it had
-- stored an empty object at `installations/<identifier>`. An instance whose
-- object store lacks that object, as another store does, or a directory that
-- is not mounted, refuses to start. Only the database named main uses it, and
-- only the owner of the tables reads and writes it.
CREATE TABLE installation (
    recorded boolean PRIMARY KEY DEFAULT true CHECK (recorded),
    id       uuid    NOT NULL
);
