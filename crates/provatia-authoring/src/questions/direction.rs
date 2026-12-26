//! The direction a language is written in.

use provatia_qti::Language;

/// The scripts that `scriptMetadata.txt` of CLDR 48 gives as written from
/// right to left, but for those it marks `EXCLUSION`, and Nastaliq, by the
/// subtag that names each.
const RIGHT_TO_LEFT_SCRIPTS: [&str; 9] = [
    "adlm", "arab", "aran", "hebr", "mand", "nkoo", "rohg", "syrc", "thaa",
];

/// The languages of which CLDR 48 has a locale and whose likely script, by
/// its `likelySubtags.xml`, is one of those, and Western Punjabi, `pnb`. The
/// tag of any other names its script, as `khw-Arab` does; without one, a
/// document states no direction, and a player infers what it can. The test
/// `content/direction.test.ts` of `packages/player-components` holds these
/// tables to what the player infers.
const RIGHT_TO_LEFT_LANGUAGES: [&str; 24] = [
    "apc", "ar", "bal", "bgn", "bqi", "ckb", "dv", "fa", "he", "ks", "lrc", "mzn", "nqo", "pnb",
    "ps", "rhg", "sd", "sdh", "skr", "syr", "trw", "ug", "ur", "yi",
];

/// Whether `language` is written from right to left: by its script where its
/// tag names one, and otherwise by the script it is mostly written in.
pub(super) fn is_right_to_left(language: &Language) -> bool {
    let tag = language.as_str().to_ascii_lowercase();
    let mut subtags = tag.split('-');
    let primary = subtags.next().unwrap_or_default();
    // RFC 5646, section 2.2.3: a script is the one subtag of four letters.
    // A private use subtag, after a single character, names none.
    let script = subtags
        .take_while(|subtag| subtag.len() > 1)
        .find(|subtag| subtag.len() == 4 && subtag.bytes().all(|byte| byte.is_ascii_alphabetic()));
    match script {
        Some(script) => RIGHT_TO_LEFT_SCRIPTS.contains(&script),
        None => RIGHT_TO_LEFT_LANGUAGES.contains(&primary),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_runs_from_right_to_left_by_the_script_it_names_or_is_mostly_written_in() {
        for (tag, right_to_left) in [
            ("ar", true),
            ("AR-eg", true),
            ("he-IL", true),
            ("ar-Latn", false),
            ("uz-Arab-AF", true),
            ("skr", true),
            ("id", false),
            ("en-x-arab", false),
        ] {
            let language = tag.parse().expect("a language tag");
            assert_eq!(is_right_to_left(&language), right_to_left, "{tag}");
        }
    }
}
