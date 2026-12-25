//! The migration check: the statements of a migration that are not of a
//! form known to leave the previous release's reads and writes working, and
//! the migrations of the last release that changed since.

use std::collections::{BTreeMap, BTreeSet};

/// The line of a migration's opening comment by which it marks itself a
/// removal, which may drop and rename what no supported release uses.
pub(crate) const REMOVAL: &str = "-- Removes what no supported release uses.";

/// The start of the statement by which a migration declares the oldest
/// schema version whose kernel may serve the database it leaves.
const DECLARATION: &str = "INSERT INTO SCHEMA_COMPATIBILITY ";

/// Whether `sql`, a migration, declares an earlier schema version
/// compatible, by a statement of its own.
pub(crate) fn declares_compatibility(sql: &str) -> bool {
    statements(sql)
        .iter()
        .any(|statement| statement.to_ascii_uppercase().starts_with(DECLARATION))
}

/// The statements of `sql`, a migration, that are not of a form known to
/// leave the previous release's reads and writes working, each with its
/// words joined by single spaces; a removal has none. The forms known are:
///
/// - creating a table, a view, or a function, never replacing one, and any
///   change to a table or a view the migration creates;
/// - adding to another table one column, nullable or with a default;
/// - an index that is not unique, a policy that is not restrictive, a
///   trigger running a function the migration creates, and a comment;
/// - a grant, the revocation of what the migration granted or of a right
///   on a function it creates, and a new owner of such a function;
/// - the declaration of compatibility.
///
/// Anything else, such as an update, a deletion, a constraint or a unique
/// index on an existing table, a new value of an enumerated type, or a
/// block of procedural code, is refused, since the check cannot tell that
/// it is safe.
pub(crate) fn statements_not_known_safe(sql: &str) -> Vec<String> {
    if opening_comment(sql).any(|line| line == REMOVAL) {
        return Vec::new();
    }
    let mut made = Made::default();
    statements(sql)
        .into_iter()
        .filter(|statement| !made.admits(statement))
        .collect()
}

/// For the migrations of the last release, `released`, and those of the
/// working tree, `current`, each by file name with its text: each released
/// migration changed or gone, and each later one that declares no
/// compatibility, described.
pub(crate) fn released_changes(
    released: &BTreeMap<String, String>,
    current: &BTreeMap<String, String>,
) -> Vec<String> {
    let mut changes = Vec::new();
    for (name, text) in released {
        match current.get(name) {
            Some(now) if now == text => {}
            Some(_) => changes.push(format!("{name} changed since its release")),
            None => changes.push(format!("{name} is gone since its release")),
        }
    }
    for (name, text) in current {
        if !released.contains_key(name) && !declares_compatibility(text) {
            changes.push(format!("{name} declares no compatibility"));
        }
    }
    changes
}

/// What a migration has made before a statement: the tables and views and
/// the functions it created, by name in lower case, and the schemas on
/// which it granted `CREATE`, with the role, in upper case.
#[derive(Debug, Default)]
struct Made {
    relations: BTreeSet<String>,
    functions: BTreeSet<String>,
    schema_grants: BTreeSet<(String, String)>,
}

impl Made {
    /// Whether `statement` is of a form known to be safe after what the
    /// migration made before it, recording what it makes.
    fn admits(&mut self, statement: &str) -> bool {
        let upper = statement.to_ascii_uppercase();
        let words: Vec<&str> = statement.split_whitespace().collect();
        let keywords: Vec<&str> = upper.split_whitespace().collect();
        let after = |keyword: &str| {
            keywords
                .iter()
                .position(|word| *word == keyword)
                .map(|at| name_at(&words, at + 1))
        };
        let on_made = after("ON").is_some_and(|table| self.relations.contains(&table));
        match keywords.as_slice() {
            ["CREATE", "TABLE" | "VIEW", ..] => {
                self.relations.insert(name_at(&words, 2));
                true
            }
            ["CREATE", "FUNCTION", ..] => {
                self.functions.insert(name_at(&words, 2));
                true
            }
            ["CREATE", "UNIQUE", "INDEX", ..] => on_made,
            ["CREATE", "POLICY", ..] => !keywords.contains(&"RESTRICTIVE") || on_made,
            ["CREATE", "TRIGGER", ..] => {
                after("FUNCTION").is_some_and(|function| self.functions.contains(&function))
            }
            ["ALTER", "TABLE", ..] => {
                self.relations.contains(&name_at(&words, 2))
                    || adds_a_safe_column(&keywords, statement)
            }
            ["ALTER", "FUNCTION", .., "OWNER", "TO", _] => {
                self.made_functions(&upper, statement, " OWNER ")
            }
            ["GRANT", "CREATE", "ON", "SCHEMA", schema, "TO", role] => {
                self.schema_grants
                    .insert(((*schema).to_owned(), (*role).to_owned()));
                true
            }
            ["CREATE", "INDEX", ..] | ["COMMENT", "ON", ..] | ["GRANT", ..] => true,
            ["REVOKE", "CREATE", "ON", "SCHEMA", schema, "FROM", role] => self
                .schema_grants
                .contains(&((*schema).to_owned(), (*role).to_owned())),
            ["REVOKE", .., "FROM", _] if keywords.contains(&"FUNCTION") => {
                self.made_functions(&upper, statement, " FROM ")
            }
            _ => upper.starts_with(DECLARATION),
        }
    }

    /// Whether every function `statement`, as `upper` in upper case, names
    /// between `FUNCTION` and `end` was made by the migration.
    fn made_functions(&self, upper: &str, statement: &str, end: &str) -> bool {
        let (Some(start), Some(end)) = (upper.find(" FUNCTION "), upper.rfind(end)) else {
            return false;
        };
        let named = functions_named(statement.get(start + " FUNCTION ".len()..end).unwrap_or(""));
        !named.is_empty()
            && named
                .iter()
                .all(|function| self.functions.contains(function))
    }
}

/// Whether `statement`, `ALTER TABLE` followed by a table and words whose
/// upper case `keywords` holds, adds one column, nullable or with a
/// default, and does nothing else.
fn adds_a_safe_column(keywords: &[&str], statement: &str) -> bool {
    let action = keywords.get(3..).unwrap_or_default();
    let not_null = action.windows(2).any(|pair| pair == ["NOT", "NULL"]);
    action.first() == Some(&"ADD")
        && !statement.contains(',')
        && !action.iter().any(|word| {
            [
                "CONSTRAINT",
                "UNIQUE",
                "PRIMARY",
                "REFERENCES",
                "CHECK",
                "EXCLUDE",
                "GENERATED",
            ]
            .contains(word)
        })
        && (!not_null || action.contains(&"DEFAULT"))
}

/// The name at `index` of `words`, in lower case, past `IF NOT EXISTS` and
/// a schema, and without a function's arguments.
fn name_at(words: &[&str], index: usize) -> String {
    let skipped = if words
        .get(index)
        .is_some_and(|word| word.eq_ignore_ascii_case("IF"))
    {
        index + 3
    } else {
        index
    };
    let name = words.get(skipped).copied().unwrap_or("");
    let name = name.split('(').next().unwrap_or(name);
    name.rsplit('.').next().unwrap_or(name).to_ascii_lowercase()
}

/// The names, in lower case, of the functions `listed` names, each followed
/// by its arguments and separated by commas.
fn functions_named(listed: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut depth: usize = 0;
    let mut name = String::new();
    for character in listed.chars() {
        match character {
            '(' => {
                if depth == 0 {
                    let found = name.trim();
                    names.push(
                        found
                            .rsplit('.')
                            .next()
                            .unwrap_or(found)
                            .to_ascii_lowercase(),
                    );
                    name.clear();
                }
                depth += 1;
            }
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => name.clear(),
            _ if depth == 0 => name.push(character),
            _ => {}
        }
    }
    names
}

/// The lines of the comment `sql` opens with.
fn opening_comment(sql: &str) -> impl Iterator<Item = &str> {
    sql.lines()
        .take_while(|line| line.starts_with("--") || line.trim().is_empty())
}

/// The statements of `sql`, without its comments, each with its words joined
/// by single spaces; a string, a quoted identifier, or a dollar-quoted body,
/// such as a function's, is kept whole, so that a `;` inside ends no
/// statement.
fn statements(sql: &str) -> Vec<String> {
    let mut statements = Vec::new();
    let mut statement = String::new();
    let mut rest = sql;
    while let Some(character) = rest.chars().next() {
        let kept = if rest.starts_with("--") {
            rest = &rest[rest.find('\n').unwrap_or(rest.len())..];
            statement.push(' ');
            continue;
        } else if rest.starts_with("/*") {
            rest = &rest[rest.find("*/").map_or(rest.len(), |end| end + 2)..];
            statement.push(' ');
            continue;
        } else if character == ';' {
            statements.push(std::mem::take(&mut statement));
            rest = &rest[1..];
            continue;
        } else if character == '\'' || character == '"' {
            // A quote inside is doubled, which reads as a string that ends
            // and another that begins.
            rest[1..].find(character).map_or(rest.len(), |end| end + 2)
        } else if let Some(quote) = dollar_quote(rest) {
            rest[quote.len()..]
                .find(quote)
                .map_or(rest.len(), |end| 2 * quote.len() + end)
        } else {
            character.len_utf8()
        };
        statement.push_str(&rest[..kept]);
        rest = &rest[kept..];
    }
    statements.push(statement);
    statements
        .into_iter()
        .map(|statement| statement.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|statement| !statement.is_empty())
        .collect()
}

/// The dollar quote `rest` begins with, such as `$$` or `$body$`, if it
/// begins with one (PostgreSQL, "Dollar-Quoted String Constants").
fn dollar_quote(rest: &str) -> Option<&str> {
    let tag = rest.strip_prefix('$')?;
    let end = tag.find('$')?;
    let name = &tag[..end];
    let named = name
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_');
    (name.is_empty() || named).then(|| &rest[..end + 2])
}
