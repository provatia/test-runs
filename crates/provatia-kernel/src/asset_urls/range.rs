//! The byte ranges of an asset a request asks for with `Range` (RFC 9110,
//! section 14). One range of a `GET` is served; a request of another method,
//! for several ranges, an invalid one, or a unit other than `bytes` is
//! answered with the whole asset, as a server must or may ignore such a
//! `Range` (section 14.2), and so is a request with `If-Range`, since the
//! route sends no validator for it to match (section 13.1.5).

use std::ops::Range;

use axum::http::{HeaderMap, Method, header};

/// What of an asset a request asks for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Requested {
    /// The whole asset.
    Whole,
    /// The bytes of this range, which lies within the asset.
    Part(Range<u64>),
    /// A range that starts at or beyond the end of the asset.
    Unsatisfiable,
}

/// What of an asset of `size` bytes the request of `method` with `headers`
/// asks for.
pub(crate) fn requested(method: &Method, headers: &HeaderMap, size: u64) -> Requested {
    if *method != Method::GET || headers.contains_key(header::IF_RANGE) {
        return Requested::Whole;
    }
    let mut ranges = headers.get_all(header::RANGE).iter();
    let (Some(range), None) = (ranges.next(), ranges.next()) else {
        return Requested::Whole;
    };
    // A server may ignore a range of an asset with no bytes (section 14.2).
    match range.to_str().ok().and_then(parse) {
        Some(_) if size == 0 => Requested::Whole,
        Some(spec) => spec.within(size),
        None => Requested::Whole,
    }
}

/// A single byte range-spec (section 14.1.1).
#[derive(Debug, PartialEq, Eq)]
enum Spec {
    /// `first-pos "-" [ last-pos ]`, the last position inclusive.
    From { first: u64, last: Option<u64> },
    /// `"-" suffix-length`.
    Suffix(u64),
}

impl Spec {
    /// The range of an asset of `size` bytes, more than 0, this spec names
    /// (section 14.1.2).
    fn within(self, size: u64) -> Requested {
        match self {
            Self::From { first, .. } if first >= size => Requested::Unsatisfiable,
            Self::From { first, last } => {
                let end = last.map_or(size, |last| last.saturating_add(1).min(size));
                Requested::Part(first..end)
            }
            Self::Suffix(0) => Requested::Unsatisfiable,
            Self::Suffix(length) => Requested::Part(size.saturating_sub(length)..size),
        }
    }
}

/// The single range-spec of a `Range` value of the unit `bytes`; `None` for
/// another unit, several ranges, or an invalid one.
fn parse(value: &str) -> Option<Spec> {
    let (unit, set) = value.split_once('=')?;
    if !unit.trim().eq_ignore_ascii_case("bytes") {
        return None;
    }
    let (first, last) = set.trim().split_once('-')?;
    let position = |digits: &str| {
        (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| digits.parse::<u64>().ok())
            .flatten()
    };
    if first.is_empty() {
        return position(last).map(Spec::Suffix);
    }
    let first = position(first)?;
    let last = if last.is_empty() {
        None
    } else {
        Some(position(last).filter(|last| *last >= first)?)
    };
    Some(Spec::From { first, last })
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderMap, HeaderValue, Method, header};

    use super::Requested;

    /// What of an asset of `size` bytes a `GET` with `headers` asks for.
    fn requested(headers: &HeaderMap, size: u64) -> Requested {
        super::requested(&Method::GET, headers, size)
    }

    fn asking(range: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::RANGE,
            HeaderValue::from_str(range).expect("the range is a header value"),
        );
        headers
    }

    #[test]
    fn a_single_range_is_read_as_section_14_1_2_states() {
        let size = 10_000;
        assert_eq!(
            requested(&asking("bytes=0-499"), size),
            Requested::Part(0..500)
        );
        assert_eq!(
            requested(&asking("bytes=9500-"), size),
            Requested::Part(9500..10_000)
        );
        assert_eq!(
            requested(&asking("bytes=-500"), size),
            Requested::Part(9500..10_000)
        );
        assert_eq!(
            requested(&asking("bytes=500-99999"), size),
            Requested::Part(500..10_000)
        );
        assert_eq!(
            requested(&asking("bytes=-20000"), size),
            Requested::Part(0..10_000)
        );
        assert_eq!(
            requested(&asking("bytes=10000-"), size),
            Requested::Unsatisfiable
        );
        assert_eq!(
            requested(&asking("bytes=-0"), size),
            Requested::Unsatisfiable
        );
    }

    #[test]
    fn a_range_the_route_does_not_serve_is_ignored() {
        let size = 10_000;
        for ignored in [
            "bytes=0-0,-1",
            "bytes=500-400",
            "items=0-1",
            "bytes=x-1",
            "bytes=+1-2",
            "bytes=99999999999999999999-",
        ] {
            assert_eq!(
                requested(&asking(ignored), size),
                Requested::Whole,
                "{ignored}"
            );
        }
        assert_eq!(requested(&asking("bytes=0-1"), 0), Requested::Whole);
        let mut conditional = asking("bytes=0-1");
        conditional.insert(header::IF_RANGE, HeaderValue::from_static("\"tag\""));
        assert_eq!(requested(&conditional, size), Requested::Whole);
        assert_eq!(
            super::requested(&Method::HEAD, &asking("bytes=0-1"), size),
            Requested::Whole
        );
    }
}
