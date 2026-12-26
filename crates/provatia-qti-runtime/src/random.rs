//! The random source of a session: `SplitMix64`, seeded by the caller.
//!
//! The choices a session makes when it is created, the order of shuffled
//! choices and the values template processing draws, come from the seed. The
//! state they stop in is saved with the session, and a random expression of
//! response processing draws from it, in each attempt otherwise, so that a
//! session restored or evaluated again draws as it did. The generator is
//! defined here, not taken from a library, so that the same seed gives the
//! same draws in every release.

use std::cell::Cell;

/// A `SplitMix64` generator. Its state is a cell, so that an expression
/// evaluated with shared access to a session's variables can draw.
#[derive(Debug)]
pub(crate) struct Random {
    state: Cell<u64>,
}

impl Random {
    /// A generator at `state`: a seed, or the state of another generator, to
    /// draw on from where it stopped.
    pub(crate) fn new(state: u64) -> Self {
        Self {
            state: Cell::new(state),
        }
    }

    /// The generator's state, from which [`Random::new`] draws on.
    pub(crate) fn state(&self) -> u64 {
        self.state.get()
    }

    pub(crate) fn next_u64(&self) -> u64 {
        let state = self.state.get().wrapping_add(0x9e37_79b9_7f4a_7c15);
        self.state.set(state);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number drawn uniformly from `0..=max`, without the bias of a plain
    /// remainder.
    pub(crate) fn at_most(&self, max: u64) -> u64 {
        let Some(bound) = max.checked_add(1) else {
            return self.next_u64();
        };
        let zone = u64::MAX - u64::MAX % bound;
        loop {
            let draw = self.next_u64();
            if draw < zone {
                return draw % bound;
            }
        }
    }

    /// Shuffles `items`, leaving each item for which `fixed` holds at its
    /// position.
    pub(crate) fn shuffle_unfixed<T>(&self, items: &mut [T], fixed: impl Fn(&T) -> bool) {
        let movable: Vec<usize> = (0..items.len())
            .filter(|index| !fixed(&items[*index]))
            .collect();
        for last in (1..movable.len()).rev() {
            // No more than `last`, so the conversion does not fail.
            let other = usize::try_from(self.at_most(last as u64)).unwrap_or(last);
            items.swap(movable[last], movable[other]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_draws() {
        let draws = |seed| {
            let random = Random::new(seed);
            (0..4).map(|_| random.next_u64()).collect::<Vec<_>>()
        };
        assert_eq!(draws(7), draws(7));
        assert_ne!(draws(7), draws(8));
        assert_eq!(Random::new(0).next_u64(), 0xe220_a839_7b1d_cdaf);
    }

    #[test]
    fn a_number_drawn_up_to_a_maximum_never_exceeds_it() {
        let random = Random::new(5);
        for max in [0, 1, 6, u64::MAX - 1] {
            for _ in 0..100 {
                assert!(random.at_most(max) <= max, "{max}");
            }
        }
        assert_eq!(Random::new(0).at_most(u64::MAX), 0xe220_a839_7b1d_cdaf);
    }

    #[test]
    fn fixed_items_keep_their_positions() {
        for seed in 0..50 {
            let mut items = ["A", "B", "C", "D", "E"];
            Random::new(seed).shuffle_unfixed(&mut items, |item| *item == "B" || *item == "E");
            assert_eq!((items[1], items[4]), ("B", "E"), "seed {seed}");
            let mut sorted = items;
            sorted.sort_unstable();
            assert_eq!(sorted, ["A", "B", "C", "D", "E"]);
        }
    }
}
