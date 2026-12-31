//! What has to run with a test to repeat it, for `--retry`: what opened the program, in an earlier project or in its own, and what closes it.

use std::collections::BTreeSet;
use std::time::SystemTime;

/// A test of the run, by its position in it.
pub struct Failed {
    pub at: usize,
    pub name: String,
    /// What has to run again to repeat it, in order: what opens the program, itself, and what closes it.
    pub again: BTreeSet<usize>,
}

/// How a test that failed has gone when it was repeated.
#[derive(Debug, PartialEq)]
pub enum Verdict {
    Stable,
    Unstable,
    /// It did not get to run: what goes before it stopped the run.
    Unknown,
}

impl Failed {
    /// By what failed in the repetition, and what ran in it.
    pub fn verdict(&self, failed: &[Failed], ran: &BTreeSet<usize>) -> Verdict {
        match () {
            () if failed.iter().any(|f| f.at == self.at) => Verdict::Stable,
            () if ran.contains(&self.at) => Verdict::Unstable,
            () => Verdict::Unknown,
        }
    }
}

/// The program that is used: its process, and when it was opened.
pub type Open = Option<(u32, SystemTime)>;

#[derive(Default)]
pub struct Again {
    pub failed: Vec<Failed>,
    /// The last project that began by opening the program, whole.
    project: BTreeSet<usize>,
    /// The test of the project in progress that opened the program when there was none.
    own: Option<usize>,
    /// Where the project in progress begins, and whether its first test opens the program.
    first: usize,
    begins: bool,
    /// The tests of this project, by when they began. One that repeats is there several times.
    begun: Vec<(SystemTime, usize)>,
    /// The last test, when it went right and there was a program.
    left: Option<usize>,
    /// Those that failed with the program that `own` opened, by their place in `failed`.
    waiting: Vec<usize>,
}

impl Again {
    pub fn project(&mut self, first: usize) {
        (self.first, self.begins, self.own, self.left) = (first, false, None, None);
        self.begun.clear();
        self.waiting.clear();
    }

    /// A test begins, with the program that is open.
    pub fn begin(&mut self, at: usize, now: SystemTime, open: Open) {
        // One that took its time to close.
        self.closed(open);
        self.begun.push((now, at));
    }

    /// The program that the last test left open is not there, and that test went right: it closes it, and what comes next is without it.
    fn closed(&mut self, open: Open) {
        if let Some(at) = self.left.filter(|_| open.is_none()) {
            for f in self.waiting.drain(..) {
                self.failed[f].again.insert(at);
            }
            (self.own, self.left) = (None, None);
            self.project.clear();
        }
    }

    /// A test ends. Its name is only for one with errors.
    pub fn end(&mut self, at: usize, before: Open, open: Open, wrong: Option<String>) {
        if let Some((_, born)) = open.filter(|o| before.is_none_or(|b| b.0 != o.0)) {
            // Not always the one that finds it: it may have been opened by an earlier one, or by nobody of this project.
            let by = self.begun.iter().rev().find(|b| b.0 <= born).map(|b| b.1);
            if before.is_none() || self.own.is_none() && self.project.is_empty() {
                self.own = by;
            }
            self.begins |= by == Some(self.first);
        }
        let right = wrong.is_none();
        if let Some(name) = wrong.filter(|_| self.failed.iter().all(|f| f.at != at)) {
            let mut again = self.own.map_or_else(|| self.project.clone(), |own| [own].into());
            again.insert(at);
            if self.own.is_some() {
                self.waiting.push(self.failed.len());
            }
            self.failed.push(Failed { at, name, again });
        }
        // One that goes wrong and leaves no program did not close it: it broke it, and the next ones may need it.
        self.left = if right { open.or(before).map(|_| at) } else { None };
        self.closed(open);
    }

    /// The project ends, and `next` is where the following one begins.
    pub fn finish(&mut self, next: usize, open: Open) {
        self.closed(open);
        if self.begins && (open.is_some() || self.own.is_some()) {
            self.project = (self.first..next).collect();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Tests of a project: at which second the program that is open after each one was opened, and whether it goes wrong. The test `n` begins at the second `n * 10`.
    fn project(a: &mut Again, first: usize, mut open: Option<u64>, tests: &[(Option<u64>, bool)]) -> Option<u64> {
        let at = |s: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(1000 + s);
        let of = |o: Option<u64>| o.map(|s| (s as u32, at(s)));
        a.project(first);
        for (i, (after, wrong)) in tests.iter().enumerate() {
            a.begin(first + i, at((first + i) as u64 * 10), of(open));
            a.end(first + i, of(open), of(*after), wrong.then(String::new));
            open = *after;
        }
        a.finish(first + tests.len(), of(open));
        open
    }

    fn said(a: &Again) -> Vec<(usize, Vec<usize>)> {
        a.failed.iter().map(|f| (f.at, f.again.iter().copied().collect())).collect()
    }

    #[test]
    fn a_project_that_opens_and_closes_its_program_is_repeated_with_both() {
        let mut a = Again::default();
        // The 1 opens it, the 2 and the 3 fail and the 4 closes it; the 5 does not need it.
        project(&mut a, 0, None, &[(None, false), (Some(11), false), (Some(11), true), (Some(11), true), (None, false), (None, true)]);
        assert_eq!(said(&a), [(2, vec![1, 2, 4]), (3, vec![1, 3, 4]), (5, vec![5])]);
        // The next one does the same, without anything of this one.
        project(&mut a, 6, None, &[(Some(61), true), (Some(61), true), (None, false)]);
        assert_eq!(said(&a)[3..], [(6, vec![6, 8]), (7, vec![6, 7, 8])]);
    }

    /// One that does not get to run is not one that goes right.
    #[test]
    fn what_is_not_repeated_is_not_unstable() {
        let failed = |at| Failed { at, name: String::new(), again: BTreeSet::new() };
        assert_eq!(failed(3).verdict(&[failed(1), failed(3)], &[1, 3].into()), Verdict::Stable);
        assert_eq!(failed(3).verdict(&[failed(1)], &[1, 3].into()), Verdict::Unstable);
        assert_eq!(failed(3).verdict(&[failed(1)], &[1].into()), Verdict::Unknown);
    }

    #[test]
    fn a_program_of_an_earlier_project_needs_all_of_it() {
        let mut a = Again::default();
        let open = project(&mut a, 0, None, &[(Some(1), false), (Some(1), false)]);
        // A test that opens it again does not take its place.
        project(&mut a, 2, open, &[(Some(1), true), (Some(31), false), (Some(31), true)]);
        assert_eq!(said(&a), [(2, vec![0, 1, 2]), (4, vec![0, 1, 4])]);
    }

    #[test]
    fn a_program_that_breaks_is_opened_for_the_next_ones() {
        let mut a = Again::default();
        project(&mut a, 0, None, &[(Some(1), false), (None, true), (None, true)]);
        assert_eq!(said(&a), [(1, vec![0, 1]), (2, vec![0, 2])]);
        // Also for those of the next project.
        project(&mut a, 3, None, &[(None, true)]);
        assert_eq!(said(&a)[2..], [(3, vec![0, 1, 2, 3])]);
    }

    #[test]
    fn who_opened_the_program_is_known_by_when_it_was_opened() {
        // The test 1 finds the one that the 0 has opened, without having used it.
        let mut a = Again::default();
        project(&mut a, 0, None, &[(None, false), (Some(5), false), (Some(5), true)]);
        assert_eq!(said(&a), [(2, vec![0, 2])]);
        // One that was there before the run is not opened by anybody.
        let mut a = Again::default();
        let open = project(&mut a, 1, None, &[(Some(2), false), (Some(2), true)]);
        project(&mut a, 3, open, &[(Some(2), true)]);
        assert_eq!(said(&a), [(2, vec![2]), (3, vec![3])]);
    }
}
