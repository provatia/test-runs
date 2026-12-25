//! Comma-separated values in the format of RFC 4180, section 2: a field
//! enclosed in double quotes holds commas, line breaks, and double quotes,
//! each written twice. A field holds any text, where the RFC's grammar
//! names printable US-ASCII, and LF alone separates records as CRLF does.
//!
//! The `csv` crate writes them. They are read here, since that crate, at
//! 1.4, reads without a fault each record the format refuses: an unclosed
//! double quote takes the rest of the file into one field, so that a last
//! row `2027-0001,"Budi` is a candidate named `Budi`, and `"c"d` is `cd`;
//! an import names such a record (`specs/platform/candidates` "Import is
//! atomic and bounded"). The test
//! `the_csv_crate_reads_without_a_fault_what_the_format_refuses` fails once
//! the crate refuses them.

use thiserror::Error;

/// The media type of comma-separated values (RFC 7111, section 5): in
/// UTF-8, with a first line that names the columns.
pub(crate) const MEDIA_TYPE: &str = "text/csv; charset=utf-8; header=present";

/// A record of comma-separated values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// Its first fields, in order, as many as [`Records::new`] was asked to
    /// keep.
    pub fields: Vec<String>,
    /// How many fields it has.
    pub(crate) field_count: usize,
}

/// The records of a text, in order, each read when it is asked for. A line
/// break at the end of the text ends the last record. A record against the
/// format ends the iteration with its fault, since where the next record
/// starts is unknown.
///
/// # Examples
///
/// ```
/// use provatia_platform::csv::{Record, Records};
///
/// let mut records = Records::new("a,\"b, \"\"c\"\"\"\r\n1,2,3\n", 2);
/// assert_eq!(
///     records.next(),
///     Some(Ok(Record { fields: vec!["a".into(), "b, \"c\"".into()], field_count: 2 }))
/// );
/// assert_eq!(
///     records.next(),
///     Some(Ok(Record { fields: vec!["1".into(), "2".into()], field_count: 3 }))
/// );
/// assert_eq!(records.next(), None);
/// ```
#[derive(Debug)]
pub struct Records<'a> {
    rest: &'a str,
    max_fields: usize,
}

impl<'a> Records<'a> {
    /// The records of `text`, each with its first `max_fields` fields: a
    /// further field is checked and counted, and not kept.
    #[must_use]
    pub const fn new(text: &'a str, max_fields: usize) -> Self {
        Self {
            rest: text,
            max_fields,
        }
    }

    /// The record the text not yet read starts with, and the text after it.
    fn record(&self) -> Result<(Record, &'a str), CsvError> {
        let mut record = Record {
            fields: Vec::new(),
            field_count: 0,
        };
        let mut rest = self.rest;
        loop {
            let (field, after) = field(rest)?;
            if record.field_count < self.max_fields {
                record.fields.push(field);
            }
            record.field_count += 1;
            let Some(next) = after.strip_prefix(',') else {
                return Ok((record, line_break(after).unwrap_or(after)));
            };
            rest = next;
        }
    }
}

impl Iterator for Records<'_> {
    type Item = Result<Record, CsvError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.rest.is_empty() {
            return None;
        }
        let read = self.record();
        self.rest = read.as_ref().map_or("", |(_, rest)| rest);
        Some(read.map(|(record, _)| record))
    }
}

/// `records` as comma-separated values, each record ended by a line break,
/// as section 2 of the RFC writes one, and a field enclosed in double
/// quotes when it holds a comma, a double quote, or a line break.
///
/// # Examples
///
/// ```
/// let written = provatia_platform::csv::write([["reference", "name"], ["1", "b, \"c\""]]);
/// assert_eq!(written, "reference,name\r\n1,\"b, \"\"c\"\"\"\r\n");
/// ```
///
/// # Panics
///
/// Panics if writing to memory fails, or text written is not UTF-8, which
/// neither does.
pub(crate) fn write(
    records: impl IntoIterator<Item = impl IntoIterator<Item = impl AsRef<str>>>,
) -> String {
    const WRITTEN: &str = "records are written to memory";
    let mut writer = csv::WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .flexible(true)
        .from_writer(Vec::new());
    for record in records {
        for field in record {
            writer.write_field(field.as_ref()).expect(WRITTEN);
        }
        writer.write_record(None::<&str>).expect(WRITTEN);
    }
    String::from_utf8(writer.into_inner().expect(WRITTEN)).expect("text is written as UTF-8")
}

/// A record that is not comma-separated values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CsvError {
    /// Its opening double quote has no closing one.
    #[error("a field's opening double quote has no closing one")]
    UnclosedQuote,
    /// It holds a double quote or a carriage return, and is not enclosed in
    /// double quotes.
    #[error(
        "a field holding a double quote or a carriage return is not enclosed in double \
                 quotes"
    )]
    Unquoted,
    /// Text follows its closing double quote.
    #[error("text follows the closing double quote of a field")]
    TextAfterQuote,
}

/// The field `text` starts with, and the text after it, which is empty or
/// starts with a comma or a line break.
fn field(text: &str) -> Result<(String, &str), CsvError> {
    let Some(mut rest) = text.strip_prefix('"') else {
        let end = text.find([',', '"', '\r', '\n']).unwrap_or(text.len());
        let (field, after) = text.split_at(end);
        return if ends_field(after) {
            Ok((field.to_owned(), after))
        } else {
            Err(CsvError::Unquoted)
        };
    };
    let mut field = String::new();
    loop {
        let (held, after) = rest.split_once('"').ok_or(CsvError::UnclosedQuote)?;
        field.push_str(held);
        match after.strip_prefix('"') {
            Some(next) => {
                field.push('"');
                rest = next;
            }
            None if ends_field(after) => return Ok((field, after)),
            None => return Err(CsvError::TextAfterQuote),
        }
    }
}

/// Whether a field ends where `after` follows it.
fn ends_field(after: &str) -> bool {
    after.is_empty() || after.starts_with(',') || line_break(after).is_some()
}

/// The text after the line break `text` starts with, if it does.
fn line_break(text: &str) -> Option<&str> {
    text.strip_prefix("\r\n")
        .or_else(|| text.strip_prefix('\n'))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fields of each record of `text`, every one kept, or the first
    /// fault.
    fn fields(text: &str) -> Result<Vec<Vec<String>>, CsvError> {
        Records::new(text, usize::MAX)
            .map(|record| record.map(|record| record.fields))
            .collect()
    }

    #[test]
    fn a_quoted_field_holds_commas_line_breaks_and_doubled_quotes() {
        let text = "reference,name\r\n2027-0042,\"Santoso, Budi\"\r\n\"2027-0043\",\"Dewi\r\n\"\"Citra\"\"\"\r\n";
        assert_eq!(
            fields(text).expect("comma-separated values"),
            [
                ["reference", "name"],
                ["2027-0042", "Santoso, Budi"],
                ["2027-0043", "Dewi\r\n\"Citra\""],
            ]
        );
    }

    #[test]
    fn written_records_are_read_back() {
        let records = [
            ["2027-0042", "Santoso, Budi", ""],
            ["2027-0043", "Dewi\r\n\"Citra\"", "line\nbreak"],
        ];
        assert_eq!(
            fields(&write(records)).expect("comma-separated values"),
            records
        );
    }

    #[test]
    fn empty_fields_and_a_last_record_without_a_line_break_are_read() {
        assert_eq!(
            fields("a,,\nb,\"\",c"),
            Ok(vec![
                vec!["a".to_owned(), String::new(), String::new()],
                vec!["b".to_owned(), String::new(), "c".to_owned()],
            ])
        );
        assert_eq!(fields(""), Ok(Vec::new()));
    }

    /// The reason the module gives for reading records itself.
    #[test]
    fn the_csv_crate_reads_without_a_fault_what_the_format_refuses() {
        for (text, read) in [
            ("a\n\"b,c\n", vec![vec!["a"], vec!["b,c\n"]]),
            ("2027-0001,\"Budi", vec![vec!["2027-0001", "Budi"]]),
            ("\"c\"d\n", vec![vec!["cd"]]),
            ("a,5\" disk\n", vec![vec!["a", "5\" disk"]]),
            ("a\rb\n", vec![vec!["a"], vec!["b"]]),
        ] {
            let records: Vec<Vec<String>> = ::csv::ReaderBuilder::new()
                .has_headers(false)
                .flexible(true)
                .from_reader(text.as_bytes())
                .records()
                .map(|record| {
                    record
                        .expect("no fault")
                        .iter()
                        .map(str::to_owned)
                        .collect()
                })
                .collect();
            assert_eq!(records, read, "{text:?}");
            assert!(fields(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn a_record_against_the_format_follows_those_before_it_and_is_the_last() {
        for (text, before, failure) in [
            ("a\n\"b,c\n", 1, CsvError::UnclosedQuote),
            ("a\nb\n\"c\"d\ne\n", 2, CsvError::TextAfterQuote),
            ("a,5\" disk\n", 0, CsvError::Unquoted),
            ("a\rb\n", 0, CsvError::Unquoted),
        ] {
            let mut records = Records::new(text, 1);
            assert!(records.by_ref().take(before).all(|record| record.is_ok()));
            assert_eq!(records.next(), Some(Err(failure)), "{text:?}");
            assert_eq!(records.next(), None, "{text:?}");
        }
    }
}
