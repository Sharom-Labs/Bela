//! SymPy's `Cycle`: a dict from points to their images, missing points
//! fixed, with keys in insertion order (as the Python dict SymPy's class
//! is). Composition `c(*other)` applies `c` first, then the cycle `other`.

use crate::{Error, Result};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cycle {
    /// `(key, value)` in insertion order.
    pub entries: Vec<(usize, usize)>,
}

impl Cycle {
    pub fn get(&self, k: usize) -> usize {
        self.entries.iter().find(|e| e.0 == k).map_or(k, |e| e.1)
    }

    pub fn set(&mut self, k: usize, v: usize) {
        match self.entries.iter_mut().find(|e| e.0 == k) {
            Some(e) => e.1 = v,
            None => self.entries.push((k, v)),
        }
    }

    /// `Cycle(*args)` for a sequence of points.
    pub fn from_points(args: &[i64]) -> Result<Cycle> {
        if args.iter().any(|&i| i < 0) {
            return Err(Error::value(
                "negative integers are not allowed in a cycle.",
            ));
        }
        let pts: Vec<usize> = args.iter().map(|&i| i as usize).collect();
        let mut seen = std::collections::HashSet::new();
        if !pts.iter().all(|p| seen.insert(*p)) {
            return Err(Error::value("All elements must be unique in a cycle."));
        }
        let mut c = Cycle::default();
        let n = pts.len();
        for i in 0..n {
            c.set(pts[i], pts[(i + 1) % n]);
        }
        Ok(c)
    }

    /// `self(*other)`: this cycle, then the cycle `other`.
    pub fn then(&self, other: &[i64]) -> Result<Cycle> {
        let mut rv = Cycle::from_points(other)?;
        let vals: Vec<usize> = self.entries.iter().map(|e| rv.get(e.1)).collect();
        for (e, v) in self.entries.iter().zip(vals) {
            rv.set(e.0, v);
        }
        Ok(rv)
    }

    /// `size`: one more than the largest key (0 when empty).
    pub fn size(&self) -> usize {
        self.entries.iter().map(|e| e.0 + 1).max().unwrap_or(0)
    }

    /// `list(size)`.
    pub fn list(&self, size: Option<i64>) -> Result<Vec<usize>> {
        if self.entries.is_empty() && size.is_none() {
            return Err(Error::value("must give size for empty Cycle"));
        }
        let size = match size {
            Some(s) => {
                let big = self
                    .entries
                    .iter()
                    .filter(|e| e.0 != e.1)
                    .map(|e| e.0 as i64)
                    .max()
                    .unwrap_or(-1);
                s.max(big + 1).max(0) as usize
            }
            None => self.size(),
        };
        super::forms::check_size(i64::try_from(size).unwrap_or(i64::MAX))?;
        Ok((0..size).map(|i| self.get(i)).collect())
    }

    /// The cycle of a permutation's cyclic form.
    pub fn from_cyclic_form(cycles: &[Vec<usize>]) -> Cycle {
        let mut c = Cycle::default();
        for cyc in cycles {
            let n = cyc.len();
            for i in 0..n {
                c.set(cyc[i], cyc[(i + 1) % n]);
            }
        }
        c
    }

    /// `repr` (with `Cycle` stripped when `!with_name`) and `str`.
    pub fn repr(&self, str_form: bool) -> String {
        if self.entries.is_empty() {
            return if str_form {
                "()".into()
            } else {
                "Cycle()".into()
            };
        }
        let size = self.size();
        let af = (0..size).map(|i| self.get(i)).collect::<Vec<_>>();
        let cycles = super::forms::cyclic_form(&af);
        let mut s = cycles_repr(&cycles);
        let big = size - 1;
        if !cycles.iter().flatten().any(|&i| i == big) {
            s.push_str(&format!("({big})"));
        }
        if str_form {
            s.replace(',', "")
        } else {
            format!("Cycle{s}")
        }
    }
}

/// `''.join(str(tuple(c)) for c in cycles)`.
pub fn cycles_repr(cycles: &[Vec<usize>]) -> String {
    cycles
        .iter()
        .map(|c| {
            if c.len() == 1 {
                format!("({},)", c[0])
            } else {
                let items: Vec<String> = c.iter().map(|x| x.to_string()).collect();
                format!("({})", items.join(", "))
            }
        })
        .collect()
}
