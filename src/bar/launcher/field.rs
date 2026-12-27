//! The launcher's text: a caret, a selection, whole words.

use std::ops::Range;

const LONGEST: usize = 200;

#[derive(Default)]
pub(super) struct Field {
    text: String,
    // Byte offsets, always between two characters.
    pub caret: usize,
    anchor: usize,
}

impl Field {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn selection(&self) -> Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    pub fn selected(&self) -> &str {
        &self.text[self.selection()]
    }

    pub fn insert(&mut self, s: &str) {
        let at = self.selection();
        let room = LONGEST.saturating_sub(self.text.chars().count() - self.selected().chars().count());
        let plain: String = s.trim_matches(['\r', '\n']).chars().map(|c| if c.is_control() { ' ' } else { c }).take(room).collect();
        self.text.replace_range(at.clone(), &plain);
        self.go(at.start + plain.len(), false);
    }

    // The selection, else what is on that side of the caret. False when there was nothing.
    pub fn erase(&mut self, forward: bool, word: bool) -> bool {
        if self.selection().is_empty() {
            self.caret = self.next(forward, word);
        }
        let cut = self.selection();
        if cut.is_empty() {
            return false;
        }
        self.text.replace_range(cut.clone(), "");
        self.go(cut.start, false);
        true
    }

    pub fn go(&mut self, to: usize, select: bool) {
        self.caret = to;
        if !select {
            self.anchor = to;
        }
    }

    pub fn select_all(&mut self) {
        (self.anchor, self.caret) = (0, self.text.len());
    }

    // The next stop that way: a character, or a word's edge.
    pub fn next(&self, forward: bool, word: bool) -> usize {
        let (before, after) = self.text.split_at(self.caret);
        let solid = |c: char| c.is_alphanumeric();
        match (forward, word) {
            (true, false) => self.caret + after.chars().next().map_or(0, char::len_utf8),
            (false, false) => self.caret - before.chars().next_back().map_or(0, char::len_utf8),
            (true, true) => self.text.len() - after.trim_start_matches(solid).trim_start_matches(|c| !solid(c)).len(),
            (false, true) => before.trim_end_matches(|c| !solid(c)).trim_end_matches(solid).len(),
        }
    }

    // The offsets between characters.
    pub fn stops(&self) -> impl Iterator<Item = usize> + '_ {
        self.text.char_indices().map(|(i, _)| i).chain([self.text.len()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_moving_and_erasing() {
        let mut f = Field::default();
        f.insert("été à Paris");
        f.go(f.next(false, true), false);
        assert_eq!(&f.text()[f.caret..], "Paris");
        assert!(f.erase(false, false) && f.text() == "été àParis");
        assert!(f.erase(false, true) && f.text() == "été Paris");
        f.go(0, false);
        f.go(f.next(true, false), true);
        assert_eq!(f.selected(), "é");
        f.insert("Ét");
        assert_eq!(f.text(), "Étté Paris");
        f.select_all();
        assert!(f.erase(true, false) && f.text().is_empty() && !f.erase(false, false));
        f.insert(&"a\n".repeat(500));
        assert_eq!(f.text().chars().count(), LONGEST);
    }
}
