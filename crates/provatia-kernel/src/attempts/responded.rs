//! Which items of an attempt hold a response the candidate gave, which are
//! closed without one, the labels of the choices chosen in those that have
//! labels, and how many questions are answered of those that stand for
//! several, kept in the attempt's record, so that a view of one item
//! names them without reading the item sessions of the others.

/// A set of plan indexes, stored a bit for each: the index `i` is the bit
/// `i % 8`, the lowest being 0, of the byte `i / 8`. An index past the last
/// byte is not in it.
#[derive(Debug, Clone, Default, PartialEq, Eq, sqlx::Type)]
#[sqlx(transparent)]
pub(super) struct ItemSet(Vec<u8>);

impl ItemSet {
    /// Whether the item at `index` is in the set.
    pub(super) fn contains(&self, index: usize) -> bool {
        self.0
            .get(index / 8)
            .is_some_and(|byte| byte & (1 << (index % 8)) != 0)
    }

    /// Puts the item at `index` in the set when `held` says so, and takes
    /// it out otherwise.
    pub(super) fn set(&mut self, index: usize, held: bool) {
        let (byte, bit) = (index / 8, 1 << (index % 8));
        if !held {
            if let Some(byte) = self.0.get_mut(byte) {
                *byte &= !bit;
            }
            return;
        }
        if self.0.len() <= byte {
            self.0.resize(byte + 1, 0);
        }
        self.0[byte] |= bit;
    }

    /// Makes room for `count` items at `at`, none of them in the set: each
    /// item from there on moves up by as many.
    pub(super) fn insert(&mut self, at: usize, count: usize) {
        let held = std::mem::take(self);
        for index in (0..held.0.len() * 8).filter(|index| held.contains(*index)) {
            self.set(if index < at { index } else { index + count }, true);
        }
    }
}

/// The labels of the choices the candidate chose in each item of the plan
/// that has labels (`ItemSession::chosen_labels`), stored as an array whose
/// element `i`, of the plan index `i`, holds them joined by a space, a label
/// holding none, and is NULL for an item without labels or with none
/// chosen. An index past the last element has none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct ChosenLabels(Vec<Option<String>>);

impl From<Vec<Option<String>>> for ChosenLabels {
    fn from(stored: Vec<Option<String>>) -> Self {
        Self(stored)
    }
}

impl ChosenLabels {
    /// The labels as the record stores them.
    pub(super) fn stored(&self) -> &[Option<String>] {
        &self.0
    }

    /// The labels chosen in the item at `index`, if any.
    pub(super) fn get(&self, index: usize) -> Option<Vec<String>> {
        self.0
            .get(index)?
            .as_deref()
            .map(|labels| labels.split(' ').map(str::to_owned).collect())
    }

    /// Holds `labels` as those chosen in the item at `index`, or none.
    pub(super) fn set(&mut self, index: usize, labels: Option<Vec<String>>) {
        let labels = labels
            .filter(|labels| !labels.is_empty())
            .map(|labels| labels.join(" "));
        if labels.is_none() && index >= self.0.len() {
            return;
        }
        if self.0.len() <= index {
            self.0.resize(index + 1, None);
        }
        self.0[index] = labels;
        while self.0.last().is_some_and(Option::is_none) {
            self.0.pop();
        }
    }

    /// Makes room for `count` items at `at`, none with labels: each item
    /// from there on moves up by as many.
    pub(super) fn insert(&mut self, at: usize, count: usize) {
        if at < self.0.len() {
            self.0.splice(at..at, std::iter::repeat_n(None, count));
        }
    }
}

/// How many questions are answered of each item of the plan that stands for
/// several (`ItemSession::questions_answered`), at its plan index, 0 for any
/// other. An index past the last element has none.
#[derive(Debug, Clone, Default, PartialEq, Eq, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
pub(super) struct QuestionsAnswered(Vec<i16>);

impl QuestionsAnswered {
    /// The numbers as the record stores them.
    pub(super) fn stored(&self) -> &[i16] {
        &self.0
    }

    /// How many are answered of the item at `index`.
    pub(super) fn get(&self, index: usize) -> usize {
        self.0
            .get(index)
            .map_or(0, |answered| usize::try_from(*answered).unwrap_or(0))
    }

    /// Holds `answered`, of at most 999 questions, for the item at `index`.
    pub(super) fn set(&mut self, index: usize, answered: usize) {
        if self.0.len() <= index {
            if answered == 0 {
                return;
            }
            self.0.resize(index + 1, 0);
        }
        self.0[index] = i16::try_from(answered).unwrap_or(i16::MAX);
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }

    /// Makes room for `count` items at `at`, none with a question answered:
    /// each item from there on moves up by as many.
    pub(super) fn insert(&mut self, at: usize, count: usize) {
        if at < self.0.len() {
            self.0.splice(at..at, std::iter::repeat_n(0, count));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_inserted_before_move_up_and_those_set_to_none_are_not_held() {
        let mut chosen = ChosenLabels::default();
        chosen.set(1, Some(vec!["B".to_owned()]));
        chosen.set(4, Some(vec!["A".to_owned(), "C".to_owned()]));
        chosen.set(9, Some(vec![]));
        chosen.insert(2, 3);
        chosen.set(1, None);
        let held: Vec<(usize, Vec<String>)> = (0..12)
            .filter_map(|index| Some((index, chosen.get(index)?)))
            .collect();
        assert_eq!(held, [(7, vec!["A".to_owned(), "C".to_owned()])]);
        chosen.set(7, None);
        assert_eq!(chosen, ChosenLabels::default());
    }

    #[test]
    fn questions_answered_before_an_insertion_move_up_and_those_of_none_are_not_held() {
        let mut answered = QuestionsAnswered::default();
        answered.set(1, 3);
        answered.set(4, 10);
        answered.set(9, 0);
        answered.insert(2, 3);
        assert_eq!([1, 4, 7, 9].map(|index| answered.get(index)), [3, 0, 10, 0]);
        answered.set(7, 0);
        assert_eq!(answered.0, [0, 3]);
    }

    #[test]
    fn items_inserted_move_the_later_ones_up_and_are_not_in_the_set() {
        let mut responded = ItemSet::default();
        for index in [0, 5, 6, 9] {
            responded.set(index, true);
        }
        responded.insert(6, 3);
        let held: Vec<usize> = (0..100).filter(|i| responded.contains(*i)).collect();
        assert_eq!(held, [0, 5, 9, 12]);
    }

    #[test]
    fn a_set_holds_the_indexes_put_in_it_and_not_taken_out() {
        let mut responded = ItemSet::default();
        for index in [0, 7, 8, 299] {
            responded.set(index, true);
        }
        responded.set(7, false);
        responded.set(1_000, false);
        let held: Vec<usize> = (0..2_000).filter(|i| responded.contains(*i)).collect();
        assert_eq!(held, [0, 8, 299]);
        assert_eq!(responded.0.len(), 38, "a bit for each of 300 items");
    }
}
