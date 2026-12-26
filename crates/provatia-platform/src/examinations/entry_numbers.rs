//! The numbers of the entries of an examination, drawn at random so that the
//! order of a class list does not tell who holds which
//! (`specs/platform/entries` "Entry numbers").

use std::collections::HashSet;

use sqlx::PgConnection;

use super::entries;
use crate::api::problem::{ApiError, Code};
use crate::id::ExaminationId;

/// The last number an entry is given, and so the most entries a published
/// examination has.
const LAST: i32 = 999_999;

/// Numbers for `count` entries of `examination` without one, each number
/// that no other entry has as likely as any other; refuses when fewer are
/// left.
pub(super) async fn draw(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    count: usize,
) -> Result<Vec<i32>, ApiError> {
    let mut draw = Draw::new(LAST, count);
    while let Some(drawn) = draw.next() {
        let taken = entries::list_numbers(transaction, examination, &drawn).await?;
        draw.keep(&drawn, &taken);
    }
    draw.finish().ok_or_else(|| too_many_entries(examination))
}

/// A draw of numbers of which some may be taken. None is drawn twice. After
/// each look that leaves too few, twice as many are drawn, so that the last
/// ones left are found within a few looks.
struct Draw {
    /// The numbers not drawn yet.
    undrawn: Vec<i32>,
    /// The numbers drawn that nobody has.
    free: Vec<i32>,
    /// How many are asked for.
    count: usize,
    /// How many are drawn next.
    drawn_next: usize,
}

impl Draw {
    /// A draw of `count` numbers from 1 to `last`.
    fn new(last: i32, count: usize) -> Self {
        Self {
            undrawn: (1..=last).collect(),
            free: Vec::with_capacity(count),
            count,
            drawn_next: count,
        }
    }

    /// The numbers to look up next, or `None` once enough are free or none
    /// is left to draw.
    fn next(&mut self) -> Option<Vec<i32>> {
        if self.free.len() >= self.count || self.undrawn.is_empty() {
            return None;
        }
        let drawn = (0..self.drawn_next.min(self.undrawn.len()))
            .map(|_| self.undrawn.swap_remove(random_below(self.undrawn.len())))
            .collect();
        self.drawn_next *= 2;
        Some(drawn)
    }

    /// Keeps those of `drawn` that are not `taken`.
    fn keep(&mut self, drawn: &[i32], taken: &HashSet<i32>) {
        self.free
            .extend(drawn.iter().filter(|number| !taken.contains(number)));
    }

    /// The numbers asked for, or `None` when fewer were free.
    fn finish(mut self) -> Option<Vec<i32>> {
        if self.free.len() < self.count {
            return None;
        }
        self.free.truncate(self.count);
        Some(self.free)
    }
}

/// A number from 0 up to but not `bound`, each as likely.
///
/// # Panics
///
/// Panics if the operating system cannot supply random bytes, or if `bound`
/// is 0 or does not fit 32 bits.
fn random_below(bound: usize) -> usize {
    let bound = u32::try_from(bound).expect("no more than there are numbers");
    // Above the last whole multiple of the bound a draw is made again, so
    // that no number is likelier than another.
    let end = u32::MAX - u32::MAX % bound;
    loop {
        let mut random = [0; 4];
        getrandom::fill(&mut random).expect("the operating system supplies random bytes");
        let drawn = u32::from_le_bytes(random);
        if drawn < end {
            return usize::try_from(drawn % bound).expect("an index");
        }
    }
}

/// The refusal of entries of `examination` beyond its last number.
fn too_many_entries(examination: ExaminationId) -> ApiError {
    ApiError::new(
        Code::TooManyEntries,
        format!("the examination {examination} would have more than {LAST} entries"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a draw of `count` numbers up to `last` gives where `held` are
    /// taken, sorted, and how often it looked up which are.
    fn drawn(last: i32, count: usize, held: &HashSet<i32>) -> (Option<Vec<i32>>, usize) {
        let mut draw = Draw::new(last, count);
        let mut lookups = 0;
        while let Some(drawn) = draw.next() {
            lookups += 1;
            draw.keep(&drawn, held);
        }
        let numbers = draw.finish().map(|mut numbers| {
            numbers.sort_unstable();
            numbers
        });
        (numbers, lookups)
    }

    /// platform/entries#Last numbers of an examination
    #[test]
    fn the_last_numbers_are_found_within_a_few_lookups_and_none_beyond_them() {
        let mut held: HashSet<i32> = (1..=1000).collect();
        held.remove(&17);
        held.remove(&998);
        let (one, two, three) = (
            drawn(1000, 1, &held),
            drawn(1000, 2, &held),
            drawn(1000, 3, &held),
        );
        assert!([Some(vec![17]), Some(vec![998])].contains(&one.0));
        assert_eq!(two.0, Some(vec![17, 998]));
        assert_eq!(three.0, None);
        assert!([one.1, two.1, three.1].iter().all(|lookups| *lookups <= 10));
    }

    #[test]
    fn the_numbers_drawn_are_from_1_to_the_last_and_no_two_the_same() {
        let none = HashSet::new();
        assert_eq!(drawn(200, 200, &none), (Some((1..=200).collect()), 1));
        assert_eq!(drawn(200, 201, &none).0, None);
    }
}
