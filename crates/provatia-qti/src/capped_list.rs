//! A list of problems that keeps the first ones and counts the rest.

use std::fmt;

/// The first `limit` items pushed, and the number of the others. Its memory
/// does not grow with the problems of a hostile document or package.
///
/// ```
/// use provatia_qti::CappedList;
///
/// let mut problems = CappedList::new(2);
/// for line in 1..=5 {
///     problems.push(format!("line {line} is too long"));
/// }
/// assert_eq!(problems.kept(), ["line 1 is too long", "line 2 is too long"]);
/// assert_eq!(problems.omitted(), 3);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CappedList<T> {
    kept: Vec<T>,
    omitted: usize,
    limit: usize,
}

impl<T> CappedList<T> {
    /// An empty list that keeps at most `limit` items.
    #[must_use]
    pub fn new(limit: usize) -> Self {
        Self {
            kept: Vec::new(),
            omitted: 0,
            limit,
        }
    }

    /// Keeps `item`, or counts it once the list holds `limit` items.
    pub fn push(&mut self, item: T) {
        if self.kept.len() < self.limit {
            self.kept.push(item);
        } else {
            self.omitted += 1;
        }
    }

    /// Counts `count` more items as omitted, items a caller dropped rather
    /// than pushed.
    pub(crate) fn add_omitted(&mut self, count: usize) {
        self.omitted += count;
    }

    /// Adds every item of `other`, those it kept and those it counted.
    ///
    /// ```
    /// use provatia_qti::CappedList;
    ///
    /// let mut document = CappedList::new(1);
    /// document.push("1:1: first");
    /// document.push("2:1: second");
    /// let mut package = CappedList::new(10);
    /// package.append(document);
    /// assert_eq!((package.kept(), package.omitted()), (&["1:1: first"][..], 1));
    /// ```
    pub fn append(&mut self, other: CappedList<T>) {
        for item in other.kept {
            self.push(item);
        }
        self.omitted += other.omitted;
    }

    /// The list with `f` applied to each item kept, counting the same
    /// others.
    ///
    /// ```
    /// use provatia_qti::CappedList;
    ///
    /// let mut lines = CappedList::new(1);
    /// lines.push(4);
    /// lines.push(9);
    /// let problems = lines.map(|line| format!("line {line} is too long"));
    /// assert_eq!(problems.kept(), ["line 4 is too long"]);
    /// assert_eq!(problems.omitted(), 1);
    /// ```
    #[must_use]
    pub fn map<U>(self, f: impl FnMut(T) -> U) -> CappedList<U> {
        CappedList {
            kept: self.kept.into_iter().map(f).collect(),
            omitted: self.omitted,
            limit: self.limit,
        }
    }

    /// The items kept, in the order pushed unless sorted since.
    #[must_use]
    pub fn kept(&self) -> &[T] {
        &self.kept
    }

    /// The number of items pushed beyond the limit.
    #[must_use]
    pub fn omitted(&self) -> usize {
        self.omitted
    }

    /// Whether no item has been pushed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.kept.is_empty() && self.omitted == 0
    }

    /// Sorts the items kept by `key`, keeping the order of equal ones.
    pub(crate) fn sort_by_key<K: Ord>(&mut self, key: impl FnMut(&T) -> K) {
        self.kept.sort_by_key(key);
    }

    /// Writes the items kept, one per line, then a line counting the others
    /// as `noun`s, a noun whose plural adds `s`.
    ///
    /// ```
    /// use std::fmt;
    /// use provatia_qti::CappedList;
    ///
    /// struct Problems(CappedList<&'static str>);
    ///
    /// impl fmt::Display for Problems {
    ///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    ///         self.0.write(f, "problem")
    ///     }
    /// }
    ///
    /// let mut problems = CappedList::new(1);
    /// problems.push("a.xml is missing");
    /// problems.push("b.xml is missing");
    /// problems.push("c.xml is missing");
    /// assert_eq!(Problems(problems).to_string(), "a.xml is missing\n2 more problems were found");
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the error of `f`.
    pub fn write(&self, f: &mut fmt::Formatter<'_>, noun: &str) -> fmt::Result
    where
        T: fmt::Display,
    {
        for (index, item) in self.kept.iter().enumerate() {
            if index > 0 {
                f.write_str("\n")?;
            }
            write!(f, "{item}")?;
        }
        match self.omitted {
            0 => Ok(()),
            1 => write!(f, "\n1 more {noun} was found"),
            omitted => write!(f, "\n{omitted} more {noun}s were found"),
        }
    }
}

impl<T> IntoIterator for CappedList<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    /// The items kept.
    fn into_iter(self) -> Self::IntoIter {
        self.kept.into_iter()
    }
}
