//! The answers of a question whose text marks places: gaps to fill, and
//! words to mark.

use std::collections::HashSet;

use provatia_api::{Members, RequestError, member};
use provatia_qti::Identifier;
use serde_json::Value;

use super::answers::{
    Uses, apart, number, one_of, option, points_for, points_for_several, right_ones, typed_answer,
};
use super::scope::Scope;
use crate::questions::bank::BankWord;
use crate::questions::gaps::{BankGap, Filled, Gaps, ListGap, MAX_DASHES, TypedGap};
use crate::questions::limits::{MAX_ANSWERS, MAX_PLACES, MAX_WORDS, MAX_WORDS_TO_MARK};
use crate::questions::texts::{Mark, Text};
use crate::questions::words::Words;

/// The elements that hold no gap themselves.
const NO_GAP_IN: [&str; 6] = ["blockquote", "details", "figure", "rt", "ruby", "summary"];

provatia_api::named_values! {
    /// How a candidate fills the gaps of a text.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum FilledBy("a way to fill gaps", "How a candidate fills the gaps of a text.") {
        /// From a list in each gap.
        List = "from_list",
        /// From one bank of words.
        Bank = "from_bank",
        /// By typing.
        Typing = "typed",
    }
}

/// The gaps of `text`, unless that is at fault, and what fills them.
pub(super) fn gaps<E: From<RequestError>>(
    members: &mut Members<E>,
    text: Option<&Text>,
    scope: &mut Scope,
) -> Option<Gaps> {
    let filled = members.required("filled", member::enumerated::<FilledBy>);
    let add = match filled {
        Some(FilledBy::Bank) => Scope::choice,
        _ => Scope::variable,
    };
    let marked = text.and_then(|text| marked(members, text, MAX_PLACES, scope, add, gap_fault));
    let mut named = HashSet::new();
    let mut id = |gap: &mut Members<E>| {
        gap.required("id", |value| {
            let id = member::parsed::<Identifier>(value)?;
            if marked.as_ref().is_some_and(|marked| !marked.contains(&id)) {
                return Err("must be the id of a span of the text".to_owned());
            }
            if !named.insert(id.clone()) {
                return Err("must not be that of a gap before it".to_owned());
            }
            Ok(id)
        })
    };
    let gaps = 1..=MAX_PLACES;
    let filled = match filled {
        Some(FilledBy::List) => members
            .required_each("gaps", gaps, |gap| {
                let id = id(gap);
                let mut identifiers = HashSet::new();
                let mut line = apart("a choice before it");
                let choices = gap.required_each("choices", 2..=MAX_ANSWERS, |choice| {
                    option(choice, &mut identifiers, &mut line, scope)
                });
                let right = gap.required("right", |value| {
                    one_of(value, choices.is_some(), &identifiers)
                });
                Some(ListGap {
                    id: id?,
                    choices: choices?,
                    right: right?,
                })
            })
            .map(|gaps| Filled::FromList { gaps }),
        Some(FilledBy::Bank) => {
            refuse_media_after_a_mark(members, text);
            // A word and a gap name each other in one response.
            let mut identifiers = marked.iter().flatten().cloned().collect();
            let bank = bank(members, &mut identifiers, scope);
            let mut uses = uses(bank.as_ref());
            let gaps = members.required_each("gaps", gaps, |gap| {
                let id = id(gap);
                let right = right_word(gap, bank.as_ref(), &mut uses);
                Some(BankGap {
                    id: id?,
                    right: right?,
                })
            });
            gaps.zip(bank)
                .map(|(gaps, bank)| Filled::FromBank { gaps, bank })
        }
        Some(FilledBy::Typing) => {
            let dashes = members.optional("dashes", member::boolean);
            let dashes = dashes.unwrap_or_default();
            members
                .required_each("gaps", gaps, |gap| {
                    let id = id(gap);
                    let accepted = typed_answer(gap);
                    let width = if dashes {
                        gap.required("width", width_of_dashes)
                    } else {
                        gap.optional("width", number)
                    };
                    Some(TypedGap {
                        id: id?,
                        accepted: accepted?,
                        width,
                    })
                })
                .map(|gaps| Filled::Typed { gaps, dashes })
        }
        None => {
            members.disregard_unread();
            None
        }
    };
    let points_for = points_for(members);
    let filled = filled?;
    for unnamed in marked.iter().flatten().filter(|id| !named.contains(*id)) {
        members.fault("gaps", &format!("must state the gap {unnamed} of the text"));
    }
    Some(Gaps { filled, points_for })
}

/// The width of a gap that shows a dash for each character of it.
fn width_of_dashes(value: &Value) -> Result<u32, String> {
    member::integer_within(value, 1..=MAX_DASHES.cast_signed()).map(i32::unsigned_abs)
}

/// Which of the words that `text` marks, unless it is at fault, are right.
pub(super) fn words<E: From<RequestError>>(
    members: &mut Members<E>,
    text: Option<&Text>,
    scope: &mut Scope,
) -> Option<Words> {
    refuse_media_after_a_mark(members, text);
    let most = MAX_WORDS_TO_MARK;
    let marked =
        text.and_then(|text| marked(members, text, most, scope, Scope::choice, word_fault));
    let marked: Option<HashSet<_>> = marked.map(|marked| marked.into_iter().collect());
    let right = right_ones(members, most, marked.as_ref());
    let most = marked.as_ref().map(HashSet::len);
    let (points_for, choose) = points_for_several(members, most, right.as_ref());
    Some(Words {
        right: right?,
        points_for,
        choose: choose?,
    })
}

/// The `id` of each place that `text` marks, `most` at the most, which `add`
/// adds to `scope`, or `None` where one is at fault, by its name or as `fault`
/// says.
fn marked<E: From<RequestError>>(
    members: &mut Members<E>,
    text: &Text,
    most: usize,
    scope: &mut Scope,
    add: fn(&mut Scope, Identifier) -> Result<Identifier, String>,
    fault: impl Fn(&Mark<'_>) -> Option<String>,
) -> Option<Vec<Identifier>> {
    let marks = text.marks();
    if marks.is_empty() || marks.len() > most {
        let detail = format!("must mark 1 to {most} places, each by a span with an id");
        members.fault("text", &detail);
        return None;
    }
    let mut marked = Vec::with_capacity(marks.len());
    for mark in &marks {
        let id = mark.id.parse::<Identifier>();
        let id = id.map_err(|error| error.to_string());
        scope.release(mark.id);
        match id.and_then(|id| add(scope, id)) {
            Err(detail) => {
                members.fault(
                    "text",
                    &format!("the id \"{}\" of a span {detail}", mark.id),
                );
            }
            Ok(id) => marked.push(id),
        }
        if let Some(fault) = fault(mark) {
            members.fault("text", &fault);
            marked.clear();
        }
    }
    (marked.len() == marks.len()).then_some(marked)
}

/// Notes a sound or a video after the first place that `text` marks, where
/// QTI has one interaction hold the text from there on, which takes neither.
fn refuse_media_after_a_mark<E: From<RequestError>>(members: &mut Members<E>, text: Option<&Text>) {
    if text.is_some_and(Text::plays_after_a_mark) {
        members.fault(
            "text",
            "must hold each audio and video before the first gap or marked words",
        );
    }
}

/// Why `mark` is no gap.
fn gap_fault(mark: &Mark<'_>) -> Option<String> {
    let id = mark.id;
    if !mark.is_empty() || !mark.is_bare() {
        return Some(format!(
            "must mark the gap {id} by a span that is empty and has an id alone"
        ));
    }
    let holder = mark.holder.filter(|holder| NO_GAP_IN.contains(holder))?;
    Some(format!(
        "must hold the gap {id} in a paragraph, not in {holder} itself"
    ))
}

/// Why `mark` is no word to mark.
fn word_fault(mark: &Mark<'_>) -> Option<String> {
    let id = mark.id;
    if mark.is_silent() || !mark.is_bare() || mark.is_nested {
        return Some(format!(
            "must mark the words {id} by a span around them that has an id alone and stands in no other"
        ));
    }
    None
}

/// The words and pictures of a bank, whose `id`s are none of `identifiers`.
pub(super) fn bank<E: From<RequestError>>(
    members: &mut Members<E>,
    identifiers: &mut HashSet<Identifier>,
    scope: &mut Scope,
) -> Option<Vec<BankWord>> {
    let mut line = apart("a word before it, whose uses says how often it may be used");
    members.required_each("bank", 2..=MAX_WORDS, |entry| {
        let word = option(entry, identifiers, &mut line, scope);
        let uses = entry.optional("uses", number);
        Some(BankWord { word: word?, uses })
    })
}

/// How often each word of `bank` may be used.
pub(super) fn uses(bank: Option<&Vec<BankWord>>) -> Uses {
    Uses::of(bank.into_iter().flatten().filter_map(|word| {
        let uses = word.uses?;
        Some((&word.word.id, uses))
    }))
}

/// The word of `bank`, unless that is at fault, which belongs in the gap or
/// on the place `members`, and is used there.
pub(super) fn right_word<E: From<RequestError>>(
    members: &mut Members<E>,
    bank: Option<&Vec<BankWord>>,
    uses: &mut Uses,
) -> Option<Identifier> {
    let words = bank.into_iter().flatten();
    let words = words.map(|word| word.word.id.clone()).collect();
    members.required("right", |value| {
        let right = one_of(value, bank.is_some(), &words)?;
        uses.take(&right, "must be a word that may be used once more")?;
        Ok(right)
    })
}
