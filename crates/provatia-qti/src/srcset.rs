//! The image candidates of a `srcset` attribute, split as the HTML Living
//! Standard's algorithm "parse a srcset attribute" (section 4.8.4.3.10)
//! splits them: each candidate is a URL, which holds no ASCII whitespace,
//! followed by its descriptors, and a comma ends a candidate except inside
//! the parentheses of a descriptor or at the end of a URL.

use std::ops::Range;

/// The URL of each image candidate of `srcset`, in order.
pub(crate) fn urls(srcset: &str) -> impl Iterator<Item = &str> {
    url_ranges(srcset).filter_map(|range| srcset.get(range))
}

/// `srcset` with the URL of each image candidate replaced by what `rewrite`
/// returns for it, and the rest kept as written.
pub(crate) fn rewrite(srcset: &str, rewrite: &mut impl FnMut(&str) -> String) -> String {
    let mut rewritten = String::with_capacity(srcset.len());
    let mut kept = 0;
    for range in url_ranges(srcset) {
        if let (Some(between), Some(url)) =
            (srcset.get(kept..range.start), srcset.get(range.clone()))
        {
            rewritten.push_str(between);
            rewritten.push_str(&rewrite(url));
            kept = range.end;
        }
    }
    rewritten.push_str(srcset.get(kept..).unwrap_or_default());
    rewritten
}

/// The byte range of the URL of each image candidate of `srcset`, in order:
/// the splitting loop of the algorithm. A candidate whose descriptors the
/// algorithm then finds wrong, and drops, counts all the same, since its URL
/// is written in the content.
fn url_ranges(srcset: &str) -> impl Iterator<Item = Range<usize>> {
    let mut position = 0;
    std::iter::from_fn(move || {
        let rest = srcset.get(position..)?;
        let candidate = rest.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ',');
        if candidate.is_empty() {
            return None;
        }
        let start = position + rest.len() - candidate.len();
        let url_length = candidate
            .find(|c: char| c.is_ascii_whitespace())
            .unwrap_or(candidate.len());
        let written = candidate.get(..url_length)?;
        // A URL that ends with commas ends its candidate, without the commas
        // and with no descriptors.
        let url = written.trim_end_matches(',');
        position = start + url_length;
        if url.len() == written.len() {
            position += descriptors_length(candidate.get(url_length..)?);
        }
        Some(start..start + url.len())
    })
}

/// The length in bytes of the descriptors that begin `rest`, up to and
/// including the comma that ends their candidate, as the algorithm's
/// descriptor tokenizer reads them: a comma inside parentheses ends nothing.
fn descriptors_length(rest: &str) -> usize {
    let mut in_parentheses = false;
    for (at, character) in rest.char_indices() {
        match character {
            '(' => in_parentheses = true,
            ')' => in_parentheses = false,
            ',' if !in_parentheses => return at + 1,
            _ => {}
        }
    }
    rest.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_candidate_gives_its_url_without_its_descriptors() {
        let srcset = "images/mars-640.png 640w, images/mars-1280.png 1280w";
        assert_eq!(
            urls(srcset).collect::<Vec<_>>(),
            ["images/mars-640.png", "images/mars-1280.png"]
        );
    }

    #[test]
    fn a_comma_inside_a_url_or_parentheses_ends_no_candidate() {
        let srcset = "a,b.png 1x (c, d), e.png,, f.png 2x (g), h.png,";
        assert_eq!(
            urls(srcset).collect::<Vec<_>>(),
            ["a,b.png", "e.png", "f.png", "h.png"]
        );
    }

    #[test]
    fn rewriting_keeps_the_descriptors_and_separators_as_written() {
        let srcset = " mars.png 1x,\n  mars@2x.png  2x ";
        let rewritten = rewrite(srcset, &mut |url| format!("/assets/{url}"));
        assert_eq!(
            rewritten,
            " /assets/mars.png 1x,\n  /assets/mars@2x.png  2x "
        );
    }

    #[test]
    fn an_empty_srcset_has_no_candidate() {
        assert_eq!(urls(" , ").count(), 0);
        assert_eq!(rewrite(" , ", &mut |url| url.to_uppercase()), " , ");
    }
}
