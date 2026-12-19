//! Mathematica identifier rules from CPython's XID sets, not alphabetic/numeric
//! approximations. Tables are frozen offline, never enumerated during import.
use super::identifier_data::*;

#[derive(Clone, Copy, Debug, Default)]
pub enum IdentifierVersion {
    Unicode14,
    Unicode15,
    Unicode15_1,
    #[default]
    Unicode16,
    Unicode17,
}

fn member(c: char, boundaries: &[u32]) -> bool {
    boundaries.partition_point(|b| *b <= c as u32) % 2 == 1
}

impl IdentifierVersion {
    fn boundaries(self, initial: bool) -> (&'static [u32], &'static [u32]) {
        match (self, initial) {
            (Self::Unicode14, true) => (BASE_START, DELTA_14_START),
            (Self::Unicode14, false) => (BASE_CONTINUE, DELTA_14_CONTINUE),
            (Self::Unicode15, true) => (BASE_START, DELTA_15_START),
            (Self::Unicode15, false) => (BASE_CONTINUE, DELTA_15_CONTINUE),
            (Self::Unicode15_1, true) => (BASE_START, DELTA_15_1_START),
            (Self::Unicode15_1, false) => (BASE_CONTINUE, DELTA_15_1_CONTINUE),
            (Self::Unicode17, true) => (BASE_START, DELTA_17_START),
            (Self::Unicode17, false) => (BASE_CONTINUE, DELTA_17_CONTINUE),
            (Self::Unicode16, true) => (BASE_START, &[]),
            (Self::Unicode16, false) => (BASE_CONTINUE, &[]),
        }
    }

    pub fn allows(self, c: char, initial: bool) -> bool {
        if c.is_ascii() {
            return c.is_ascii_alphabetic()
                || c == '$'
                || (!initial && (c.is_ascii_digit() || c == '`'));
        }
        let (base, delta) = self.boundaries(initial);
        member(c, base) ^ member(c, delta)
    }

    pub fn prefix_len(self, s: &[char]) -> usize {
        if s.first().is_some_and(|c| self.allows(*c, true)) {
            1 + s[1..]
                .iter()
                .take_while(|c| self.allows(**c, false))
                .count()
        } else {
            0
        }
    }

    pub fn is_literal(self, s: &str) -> bool {
        let mut chars = s.chars();
        chars.next().is_some_and(|c| self.allows(c, true)) && chars.all(|c| self.allows(c, false))
    }

    /// Python re-compatible character classes, built from range boundaries
    /// directly instead of scanning the 1.1 million Unicode code points.
    pub fn literal_pattern(self) -> String {
        use std::fmt::Write;
        fn escape(out: &mut String, cp: u32) {
            if cp <= 0xffff {
                write!(out, "\\u{cp:04x}").unwrap();
            } else {
                write!(out, "\\U{cp:08x}").unwrap();
            }
        }
        let mut out = String::new();
        for initial in [true, false] {
            let (base, delta) = self.boundaries(initial);
            let mut points = base.iter().chain(delta).copied().collect::<Vec<_>>();
            points.sort_unstable();
            // Identical transitions cancel when applying the XOR delta.
            let points = points
                .chunk_by(|a, b| a == b)
                .filter(|g| g.len() % 2 == 1)
                .map(|g| g[0])
                .collect::<Vec<_>>();
            out.push('[');
            for range in points.chunks_exact(2) {
                escape(&mut out, range[0]);
                if range[1] > range[0] + 1 {
                    out.push('-');
                    escape(&mut out, range[1] - 1);
                }
            }
            out.push(']');
        }
        out.push('*');
        out
    }
}

#[cfg(test)]
#[path = "identifiers/tests.rs"]
mod tests;
