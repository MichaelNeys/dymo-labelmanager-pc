use std::time::{Duration, Instant};

/// Undo and redo for whole states.
#[derive(Clone)]
pub struct History<T> {
    undo: Vec<T>,
    redo: Vec<T>,
    current: T,
    /// When typing last changed the current state.
    typed: Option<Instant>,
}

impl<T: Clone> History<T> {
    pub fn new(current: T) -> Self {
        History { undo: Vec::new(), redo: Vec::new(), current, typed: None }
    }

    pub fn current(&self) -> &T {
        &self.current
    }

    /// Changes made by typing without a pause become one step.
    pub fn record(&mut self, state: T, typing: bool) {
        let before = std::mem::replace(&mut self.current, state);
        if !typing || self.typed.is_none_or(|at| at.elapsed() > Duration::from_secs(1)) {
            self.undo.push(before);
        }
        self.redo.clear();
        self.typed = typing.then(Instant::now);
    }

    pub fn undo(&mut self) -> Option<T> {
        let state = self.undo.pop()?;
        self.redo.push(std::mem::replace(&mut self.current, state));
        self.typed = None;
        Some(self.current.clone())
    }

    pub fn redo(&mut self) -> Option<T> {
        let state = self.redo.pop()?;
        self.undo.push(std::mem::replace(&mut self.current, state));
        self.typed = None;
        Some(self.current.clone())
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undoes_and_redoes() {
        let mut h = History::new("");
        h.record("a", true);
        h.record("ab", true);
        h.record("ab bold", false);
        assert_eq!(h.undo(), Some("ab"));
        assert_eq!(h.undo(), Some(""), "typing is one step");
        assert_eq!(h.undo(), None);
        assert_eq!(h.redo(), Some("ab"));
        assert_eq!(h.redo(), Some("ab bold"));
        assert_eq!(h.redo(), None);
        h.undo();
        h.record("abc", true);
        assert!(!h.can_redo(), "a new change ends redo");
        assert_eq!(h.undo(), Some("ab"));
    }
}
