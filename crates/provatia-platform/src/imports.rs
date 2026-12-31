//! What every import of a file of comma-separated values does with it: its
//! first record names the columns, each other is a row, and a file with a
//! fault is refused whole, naming every faulty row (`specs/platform/candidates`
//! "Import is atomic and bounded").

use axum::body::Body;
use axum::http::HeaderMap;
use provatia_api::text::as_seen;
use provatia_api::{InvalidField, RequestError, parameter, read_document, require_media_type};
use thiserror::Error;

use crate::api::problem::{ApiError, Code, ProblemEntry};
use crate::csv::Records;

/// The rows a file holds at most, the first record, which names the
/// columns, not counted.
pub(crate) const MAX_ROWS: usize = 10_000;

/// The media type of comma-separated values.
const CSV: &str = "text/csv";

/// What is wrong with a row.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct RowFault {
    /// The number of the row, counted from 1 after the record that names
    /// the columns.
    pub(crate) row: usize,
    /// The column at fault, or `None` for the row as a whole.
    pub(crate) column: Option<&'static str>,
    /// What is wrong.
    pub(crate) detail: String,
}

/// A file that cannot be imported.
#[derive(Debug, PartialEq, Eq, Error)]
pub(crate) enum ImportError {
    /// Its first record does not name the columns, which this holds as the
    /// record is written.
    #[error("the first line of the file must be {0}")]
    Columns(String),
    /// It holds more than [`MAX_ROWS`] rows.
    #[error("the file holds more than {} rows", MAX_ROWS)]
    TooManyRows,
    /// Rows of it are invalid.
    #[error(
        "rows of the file are invalid; errors names each by its number, counted from 1 \
                 after the line that names the columns"
    )]
    Rows(Vec<RowFault>),
}

/// What `row` makes of each row of the file `text`, in order, given its
/// number, its fields, one for each of `columns`, and what takes each fault
/// it finds, a column with what is wrong there. A byte order mark before
/// the first record, which a spreadsheet program may write, is passed over.
///
/// # Errors
///
/// Refuses a file without the columns, of more than [`MAX_ROWS`] rows, of
/// which it reads no further than the first past the bound, or with an
/// invalid row, naming every fault of every row up to the first that is not
/// comma-separated values.
pub(crate) fn read<T, const COLUMNS: usize>(
    text: &str,
    columns: [&'static str; COLUMNS],
    mut row: impl FnMut(usize, [String; COLUMNS], &mut dyn FnMut(&'static str, String)) -> Option<T>,
) -> Result<Vec<T>, ImportError> {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut records = Records::new(text, COLUMNS);
    let named = records.next().is_some_and(|named| {
        named.is_ok_and(|named| named.field_count == COLUMNS && named.fields == columns)
    });
    if !named {
        return Err(ImportError::Columns(columns.join(",")));
    }
    let mut read = Vec::new();
    let mut faults = Vec::new();
    for (number, record) in (1..).zip(records) {
        if number > MAX_ROWS {
            return Err(ImportError::TooManyRows);
        }
        let whole = |detail| RowFault {
            row: number,
            column: None,
            detail,
        };
        let record = match record {
            Ok(record) => record,
            Err(error) => {
                faults.push(whole(error.to_string()));
                continue;
            }
        };
        let field_count = record.field_count;
        let fields = <[String; COLUMNS]>::try_from(record.fields)
            .ok()
            .filter(|_| field_count == COLUMNS);
        let Some(fields) = fields else {
            faults.push(whole(format!(
                "has {field_count} fields, and must have {COLUMNS}"
            )));
            continue;
        };
        read.extend(row(number, fields, &mut |column, detail| {
            faults.push(RowFault {
                row: number,
                column: Some(column),
                detail,
            });
        }));
    }
    if faults.is_empty() {
        Ok(read)
    } else {
        Err(ImportError::Rows(faults))
    }
}

/// The names a field holds between semicolons, each [`as_seen`], without an
/// empty one.
pub(crate) fn names(field: &str) -> impl Iterator<Item = String> {
    field
        .split(';')
        .map(as_seen)
        .filter(|name| !name.is_empty())
}

/// Whether each of `asked`, the parameters of a request by name, is `true`;
/// one omitted is not.
///
/// # Errors
///
/// Refuses each that is neither `true` nor `false`.
pub(crate) fn flags<const FLAGS: usize>(
    asked: [(&str, Option<&str>); FLAGS],
) -> Result<[bool; FLAGS], RequestError> {
    let read =
        asked.map(|(name, asked)| asked.map_or(Ok(false), |asked| parameter::boolean(name, asked)));
    let refused: Vec<InvalidField> = read
        .iter()
        .filter_map(|read| read.as_ref().err().cloned())
        .collect();
    if refused.is_empty() {
        Ok(read.map(|read| read == Ok(true)))
    } else {
        Err(RequestError::Invalid(refused))
    }
}

/// What `read` makes of the file a request sends as `body`.
///
/// # Errors
///
/// Refuses a file that is not `text/csv` or UTF-8, that is too long or
/// cannot be received, and one that `read` refuses.
pub(crate) async fn receive<T: Send + 'static>(
    headers: &HeaderMap,
    body: Body,
    read: impl FnOnce(&str) -> Result<T, ImportError> + Send + 'static,
) -> Result<T, ApiError> {
    require_media_type(headers, CSV, "a file to import is sent as text/csv")?;
    let file = read_document(body).await?;
    tokio::task::spawn_blocking(move || {
        let text = std::str::from_utf8(&file).map_err(|error| {
            ApiError::new(
                Code::MalformedRequest,
                format!("the file is not UTF-8: {error}"),
            )
        })?;
        read(text).map_err(ApiError::from)
    })
    .await
    .map_err(RequestError::Interrupted)?
}

impl From<ImportError> for ApiError {
    fn from(error: ImportError) -> Self {
        let detail = error.to_string();
        match error {
            ImportError::Columns(_) => Self::new(Code::InvalidRequest, detail),
            ImportError::TooManyRows => Self::new(Code::TooManyRows, detail),
            ImportError::Rows(faults) => Self::new(Code::InvalidRequest, detail)
                .with_errors(faults.into_iter().map(ProblemEntry::from)),
        }
    }
}

impl From<RowFault> for ProblemEntry {
    fn from(fault: RowFault) -> Self {
        Self::Row {
            row: fault.row,
            column_name: fault.column,
            detail: fault.detail,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first field of each row of `text`, which must not be empty.
    fn firsts(text: &str) -> Result<Vec<String>, ImportError> {
        read(text, ["name", "group"], |_, [name, _], fault| {
            if name.is_empty() {
                fault("name", "is empty".to_owned());
            }
            Some(name)
        })
    }

    #[test]
    fn a_row_against_the_format_is_named_after_the_faults_of_the_rows_before_it() {
        let faults = match firsts("name,group\n,\nAni,,\n\"Budi,\n,\n") {
            Err(ImportError::Rows(faults)) => faults,
            read => panic!("the rows are refused: {read:?}"),
        };
        let places: Vec<_> = faults
            .into_iter()
            .map(|fault| (fault.row, fault.column))
            .collect();
        assert_eq!(places, [(1, Some("name")), (2, None), (3, None)]);
    }

    #[test]
    fn a_file_without_the_columns_or_of_too_many_rows_is_refused() {
        for text in [
            "",
            "Budi Santoso,\n",
            "group,name\n",
            "name,group,\n",
            "\"name",
        ] {
            assert_eq!(
                firsts(text),
                Err(ImportError::Columns("name,group".to_owned())),
                "{text:?}"
            );
        }
        let rows = |count| "\u{FEFF}name,group\r\n".to_owned() + &"Ani,\r\n".repeat(count);
        assert_eq!(firsts(&rows(MAX_ROWS)).map(|rows| rows.len()), Ok(MAX_ROWS));
        assert_eq!(
            firsts(&(rows(MAX_ROWS) + "\"unclosed")),
            Err(ImportError::TooManyRows),
            "the file is read no further than its first row past the bound"
        );
    }
}
