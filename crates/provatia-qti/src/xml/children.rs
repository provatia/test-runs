//! The child elements of an element, matched against its content model.

use std::iter;

use super::Element;

/// The child elements of an element whose content is elements only, matched
/// against its content model. Each field in turn takes the children that are
/// its own, wherever they stand, and [`Children::misplaced`] gives those out
/// of place, so that one of them hides neither itself nor the others.
///
/// ```
/// use provatia_qti::xml::{self, Children};
///
/// let planet = xml::parse("<planet><moon/><moon/><name/></planet>")?;
/// let mut children = Children::of(&planet);
/// for (field, count) in [("name", 1), ("moon", 2)] {
///     let taken = children.take(|child| child.name.is(None, field).then_some(child));
///     assert_eq!(taken.count(), count);
/// }
/// let misplaced = children.misplaced();
/// assert_eq!(misplaced.len(), 1);
/// assert_eq!(misplaced[0].name.local, "name");
/// # Ok::<(), provatia_qti::DocumentError>(())
/// ```
#[derive(Debug)]
pub struct Children<'e> {
    pub(crate) parent: &'e Element,
    /// Each child, with the number of the field that took it.
    pub(crate) elements: Vec<(&'e Element, Option<usize>)>,
    /// The number of fields that took theirs.
    fields: usize,
}

impl<'e> Children<'e> {
    /// The child elements of `parent`, which no field has taken yet.
    #[must_use]
    pub fn of(parent: &'e Element) -> Self {
        Self {
            parent,
            elements: parent.elements().map(|child| (child, None)).collect(),
            fields: 0,
        }
    }

    /// The element whose children these are.
    #[must_use]
    pub fn parent(&self) -> &'e Element {
        self.parent
    }

    /// The children of one field: what `read` makes of each child that no
    /// field has taken, if it makes something of it. A child is read, and
    /// taken, when the iterator comes to it.
    pub fn take<T>(
        &mut self,
        mut read: impl FnMut(&'e Element) -> Option<T>,
    ) -> impl Iterator<Item = T> {
        self.fields += 1;
        let field = self.fields;
        self.elements
            .iter_mut()
            .filter(|(_, taken)| taken.is_none())
            .filter_map(move |(child, taken)| {
                let read = read(child)?;
                *taken = Some(field);
                Some(read)
            })
    }

    /// The children out of place, in the order of the document: each that no
    /// field took, and the fewest without which the others stand in the order
    /// of the fields.
    #[must_use]
    pub fn misplaced(mut self) -> Vec<&'e Element> {
        let mut misplaced = Vec::new();
        self.elements.retain(|(child, field)| {
            if field.is_none() {
                misplaced.push(*child);
            }
            field.is_some()
        });
        misplaced.extend(out_of_order(&self.elements));
        misplaced.sort_by_key(|child| child.position);
        misplaced
    }
}

/// Those of `children`, each with its place, that stand out of order: the
/// fewest without which the others are in order, and the later of two that
/// have each other's place.
pub(crate) fn out_of_order<T, P: Ord>(children: &[(T, P)]) -> Vec<&T> {
    if children.is_sorted_by_key(|(_, place)| place) {
        return Vec::new();
    }
    // The longest row of children in order, from the last child to the
    // first: `rows` holds, for each length, the child of the latest place
    // that begins a row of it, and `next` what follows each child in its row.
    let mut rows: Vec<usize> = Vec::new();
    let mut next = vec![None; children.len()];
    for (index, (_, place)) in children.iter().enumerate().rev() {
        let length = rows.partition_point(|&first| children[first].1 >= *place);
        next[index] = length.checked_sub(1).map(|shorter| rows[shorter]);
        match rows.get_mut(length) {
            Some(first) => *first = index,
            None => rows.push(index),
        }
    }
    let mut in_order = vec![false; children.len()];
    for index in iter::successors(rows.last().copied(), |&index| next[index]) {
        in_order[index] = true;
    }
    let placed = children.iter().zip(in_order);
    placed
        .filter_map(|((child, _), in_order)| (!in_order).then_some(child))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml;

    #[test]
    fn as_few_children_as_can_be_are_out_of_order() {
        for length in 0..=6 {
            for row in 0..3_usize.pow(length) {
                let children: Vec<_> = (0..length)
                    .map(|child| (child, row / 3_usize.pow(child) % 3))
                    .collect();
                let is_in_order = |out: &dyn Fn(u32) -> bool| {
                    let others = children.iter().filter(|(child, _)| !out(*child));
                    others.is_sorted_by_key(|(_, place)| place)
                };
                let found = out_of_order(&children);
                assert!(
                    is_in_order(&|child| found.contains(&&child)),
                    "{children:?}"
                );
                let fewest = (0..1_u32 << length)
                    .filter(|set| is_in_order(&|child| set >> child & 1 == 1))
                    .map(u32::count_ones)
                    .min();
                assert_eq!(
                    Some(found.len()),
                    fewest.map(|it| it as usize),
                    "{children:?}"
                );
            }
        }
        assert_eq!(out_of_order(&[("a", 2), ("b", 1), ("c", 3)]), [&"b"]);
    }

    #[test]
    fn each_field_looks_once_at_each_child_no_other_has_taken() {
        let looks = |pairs: usize| {
            let text = format!("<a>{}</a>", "<c/><b/>".repeat(pairs));
            let parent = xml::parse(&text).expect("the document is well-formed");
            let mut children = Children::of(&parent);
            let mut looks = 0;
            for name in ["b", "c"] {
                let taken = children.take(|child| {
                    looks += 1;
                    (child.name.local == name).then_some(())
                });
                assert_eq!(taken.count(), pairs);
            }
            looks
        };
        assert_eq!((looks(100), looks(200)), (300, 600));
    }
}
