//! Which reading of the lists may go on the screen. A reading takes as long as the server
//! does, and a person goes on meanwhile: one that began before a project was made here does
//! not know it, and would take it away again.

/// The readings are numbered as they begin.
#[derive(Debug, Default)]
pub struct Reads {
    begun: u64,
    /// This one and all before it are not shown any more.
    old: u64,
}

impl Reads {
    pub fn number(&mut self) -> u64 {
        self.begun += 1;
        self.begun
    }

    /// Something was changed here: what was read before does not know it.
    pub fn changed(&mut self) {
        self.old = self.begun;
    }

    /// A reading arrived: may it be shown? One that a later one overtook may not either.
    pub fn take(&mut self, n: u64) -> bool {
        let new = n > self.old;
        self.old = self.old.max(n);
        new
    }

    /// No later one is on its way.
    pub fn is_last(&self, n: u64) -> bool {
        n == self.begun
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_from_before_a_change_or_overtaken_by_a_later_one_is_not_shown() {
        let mut r = Reads::default();
        let (a, b) = (r.number(), r.number());
        assert!(r.take(b) && r.is_last(b));
        assert!(!r.take(a), "a later one is on the screen");
        let c = r.number();
        r.changed();
        let d = r.number();
        assert!(!r.take(c) && !r.is_last(c), "from before the change, and another is on its way");
        assert!(r.take(d));
    }
}
