//! Selecting rows with mouse and keyboard, the way Explorer does.

use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub rows: BTreeSet<usize>,
    /// The row arrow keys move from.
    pub cursor: Option<usize>,
    /// The fixed end of a range.
    anchor: Option<usize>,
}

impl Selection {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn contains(&self, row: usize) -> bool {
        self.rows.contains(&row)
    }

    pub fn only(&mut self, row: usize) {
        self.rows = BTreeSet::from([row]);
        self.cursor = Some(row);
        self.anchor = Some(row);
    }

    pub fn toggle(&mut self, row: usize) {
        if !self.rows.remove(&row) {
            self.rows.insert(row);
        }
        self.cursor = Some(row);
        self.anchor = Some(row);
    }

    /// Everything between the anchor and `row`. `can` tells which rows may be
    /// selected at all.
    pub fn extend_to(&mut self, row: usize, can: impl Fn(usize) -> bool) {
        let anchor = *self.anchor.get_or_insert(self.cursor.unwrap_or(row));
        self.rows = (anchor.min(row)..=anchor.max(row))
            .filter(|&r| can(r))
            .collect();
        self.cursor = Some(row);
    }

    pub fn all(&mut self, count: usize, can: impl Fn(usize) -> bool) {
        self.rows = (0..count).filter(|&r| can(r)).collect();
        self.cursor = self.cursor.or(self.rows.first().copied());
        self.anchor = self.cursor;
    }

    /// Where the cursor lands `by` rows away. The first press picks a row
    /// without moving.
    pub fn step(&self, by: isize, count: usize) -> Option<usize> {
        let last = count.checked_sub(1)?;
        Some(match self.cursor {
            Some(row) => row.saturating_add_signed(by).min(last),
            None => 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(s: &Selection) -> Vec<usize> {
        s.rows.iter().copied().collect()
    }

    #[test]
    fn like_explorer() {
        let mut s = Selection::default();
        s.only(3);
        s.toggle(5);
        assert_eq!(rows(&s), [3, 5]);
        s.toggle(3);
        assert_eq!(rows(&s), [5]);
        s.only(2);
        s.extend_to(4, |_| true);
        assert_eq!(rows(&s), [2, 3, 4]);
        // The range turns around the same anchor.
        s.extend_to(1, |_| true);
        assert_eq!(rows(&s), [1, 2]);
        s.all(4, |r| r != 3);
        assert_eq!(rows(&s), [0, 1, 2]);
        s.clear();
        assert_eq!(s, Selection::default());
    }

    #[test]
    fn keyboard_steps_stay_inside() {
        let mut s = Selection::default();
        assert_eq!(s.step(1, 0), None);
        assert_eq!(s.step(1, 3), Some(0));
        s.only(0);
        assert_eq!(s.step(-1, 3), Some(0));
        assert_eq!(s.step(1, 3), Some(1));
        assert_eq!(s.step(99, 3), Some(2));
    }
}
