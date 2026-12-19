//! The roots of each Cartan type, as SymPy's `type_*.py` list them:
//! `basic_root`, `simple_root`, `positive_roots` and `highest_root`.

use super::cartan_type::{CartanType, Series};
use super::error::{Error, Result};
use super::scalar::{Root, Scalar, set, zeros};

/// Basic-root signs and assignment order over native or retained containers.
/// The builder and indices remain live for user repetition/index protocols.
pub fn basic_root_by<R, E>(
    series: Series,
    build: impl FnOnce() -> std::result::Result<R, E>,
    mut assign: impl FnMut(&mut R, bool, i64) -> std::result::Result<(), E>,
) -> std::result::Result<R, E> {
    let mut root = build()?;
    let sign = if series == Series::E { -1 } else { 1 };
    assign(&mut root, true, sign)?;
    assign(&mut root, false, -sign)?;
    Ok(root)
}

impl CartanType {
    /// `basic_root(i, j)`: 1 at `i` and -1 at `j` (-1 at `i` and 1 at `j`
    /// for E), with Python's list indexing. G has no `basic_root` in SymPy;
    /// here it uses G's three coordinates.
    pub fn basic_root(&self, i: i64, j: i64) -> Result<Root> {
        let len = match self.series {
            Series::A => self.n as usize + 1,
            Series::E => 8,
            Series::G => 3,
            _ => self.n as usize,
        };
        basic_root_by(
            self.series,
            || Ok(zeros(len)),
            |root, first, sign| set(root, if first { i } else { j }, sign),
        )
    }

    /// `simple_root(i)`: the `i`th simple root, or `None` where SymPy's
    /// method falls through (F with `i` above 4).
    pub fn simple_root(&self, i: i64) -> Result<Option<Root>> {
        let n = self.n;
        let last = |v: i64, both: bool| -> Root {
            let mut root = zeros(n as usize);
            root[n as usize - 1] = Scalar::Int(v);
            if both {
                root[n as usize - 2] = Scalar::Int(v);
            }
            root
        };
        Ok(Some(match self.series {
            Series::A => self.basic_root(i - 1, i)?,
            Series::B | Series::C | Series::D if i < n => self.basic_root(i - 1, i)?,
            Series::B => last(1, false),
            Series::C => last(2, false),
            Series::D => last(1, true),
            Series::E => return self.simple_root_e(i).map(Some),
            Series::F => match i {
                _ if i < 3 => self.basic_root(i - 1, i)?,
                3 => vec![0.into(), 0.into(), 0.into(), 1.into()],
                4 => vec![Scalar::NEG_HALF; 4],
                _ => return Ok(None),
            },
            Series::G if i == 1 => vec![0.into(), 1.into(), (-1).into()],
            Series::G => vec![1.into(), (-2).into(), 1.into()],
        }))
    }

    fn simple_root_e(&self, i: i64) -> Result<Root> {
        match i {
            1 => {
                let mut root = vec![Scalar::Float(-0.5); 8];
                root[0] = Scalar::Float(0.5);
                root[7] = Scalar::Float(0.5);
                Ok(root)
            }
            2 => {
                let mut root = zeros(8);
                root[1] = Scalar::Int(1);
                root[0] = Scalar::Int(1);
                Ok(root)
            }
            _ => {
                if (i == 7 || i == 8) && self.n == 6 {
                    return Err(Error::value("E6 only has six simple roots!"));
                }
                if i == 8 && self.n == 7 {
                    return Err(Error::value("E7 only has seven simple roots!"));
                }
                self.basic_root(i - 3, i - 2)
            }
        }
    }

    /// Classical positive roots, built directly in a caller's data layout.
    /// Coefficients and enumeration stay here; adapters need no intermediate
    /// dense Scalar rows merely to transport the same integer coefficients.
    pub fn classical_positive_roots_with<R>(
        &self,
        mut zero: impl FnMut(usize) -> R,
        mut set: impl FnMut(&mut R, usize, i64),
    ) -> Option<Vec<R>> {
        if !matches!(self.series, Series::A | Series::B | Series::C | Series::D) {
            return None;
        }
        let n = self.n as usize;
        let width = n + usize::from(self.series == Series::A);
        let mut roots = Vec::new();
        for i in 0..n {
            for j in i + 1..width {
                let mut row = zero(width);
                set(&mut row, i, 1);
                set(&mut row, j, -1);
                roots.push(row);
                if self.series != Series::A {
                    let mut row = zero(width);
                    set(&mut row, i, 1);
                    set(&mut row, j, 1);
                    roots.push(row);
                }
            }
        }
        if matches!(self.series, Series::B | Series::C) {
            for i in 0..n {
                let mut row = zero(width);
                set(&mut row, i, if self.series == Series::C { 2 } else { 1 });
                roots.push(row);
            }
        }
        Some(roots)
    }

    /// `positive_roots()`, in SymPy's order (its dict's keys are 1, 2, ...).
    pub fn positive_roots(&self) -> Vec<Root> {
        if let Some(roots) =
            self.classical_positive_roots_with(zeros, |row, i, v| row[i] = Scalar::Int(v))
        {
            return roots;
        }
        let n = self.n as usize;
        let unit = |i: usize, v: i64| {
            let mut root = zeros(n);
            root[i] = Scalar::Int(v);
            root
        };
        match self.series {
            Series::A | Series::B | Series::C | Series::D => unreachable!("classical roots"),
            Series::F => {
                let mut roots = self.pairs(0..n - 1, |i| i + 1..n);
                match self.series {
                    Series::B | Series::F => roots.extend((0..n).map(|i| unit(i, 1))),
                    Series::C => roots.extend((0..n).map(|i| unit(i, 2))),
                    _ => {}
                }
                if self.series == Series::F {
                    roots.extend(f4_half_roots());
                }
                roots
            }
            Series::E => self.positive_roots_e(),
            Series::G => [
                [0, 1, -1],
                [1, -2, 1],
                [1, -1, 0],
                [1, 0, 1],
                [1, 1, -2],
                [2, -1, -1],
            ]
            .iter()
            .map(|r| r.iter().map(|&v| Scalar::Int(v)).collect())
            .collect(),
        }
    }

    /// `basic_root(i, j)` for indices known to be in range, and with the
    /// `j`th (`i`th for E) entry flipped to 1 when `plus`.
    fn pair(&self, i: usize, j: usize, plus: bool) -> Root {
        let mut root = self.basic_root(i as i64, j as i64).expect("in range");
        if plus {
            let k = if self.series == Series::E { i } else { j };
            root[k] = Scalar::Int(1);
        }
        root
    }

    /// The roots `e_i - e_j` and `e_i + e_j` (SymPy's double loop).
    fn pairs<J: Iterator<Item = usize>>(
        &self,
        is: std::ops::Range<usize>,
        js: impl Fn(usize) -> J,
    ) -> Vec<Root> {
        let mut roots = Vec::new();
        for i in is {
            for j in js(i) {
                roots.push(self.pair(i, j, false));
                roots.push(self.pair(i, j, true));
            }
        }
        roots
    }

    fn positive_roots_e(&self) -> Vec<Root> {
        let n = self.n as usize;
        let top = if n == 8 { n } else { n - 1 };
        let mut roots = self.pairs(0..top, |i| i + 1..top);
        if n == 7 {
            roots.push(
                [0, 0, 0, 0, 0, 1, 1, 0]
                    .iter()
                    .map(|&v| Scalar::Int(v))
                    .collect(),
            );
        }
        // SymPy flips coordinates of one running vector and never flips
        // them back, so later roots keep the earlier sign changes.
        let (h, nh) = (Scalar::HALF, Scalar::NEG_HALF);
        let mut root = vec![h, h, h, h, h, nh, nh, h];
        let bits = n - 1;
        for word in 0..1u32 << bits {
            let digits: Vec<u32> = (0..bits).map(|k| (word >> (bits - 1 - k)) & 1).collect();
            if digits.iter().sum::<u32>() % 2 != 0 {
                continue;
            }
            for (k, &d) in digits.iter().enumerate() {
                if d == 1 {
                    root[k] = if k < 5 { nh } else { h };
                }
            }
            roots.push(root.clone());
        }
        roots
    }

    /// `highest_root()` (only TypeA has it in SymPy).
    pub fn highest_root(&self) -> Result<Root> {
        self.basic_root(0, self.n)
    }
}

/// The half-integral positive roots of F4, in SymPy's order.
fn f4_half_roots() -> Vec<Root> {
    let (h, nh) = (Scalar::HALF, Scalar::NEG_HALF);
    let mut roots = vec![vec![h; 4]];
    for i in 1..4 {
        let mut root = vec![h; 4];
        root[i] = nh;
        roots.push(root);
    }
    roots.extend([
        vec![h, h, nh, nh],
        vec![h, nh, h, nh],
        vec![h, nh, nh, h],
        vec![h, nh, nh, nh],
    ]);
    roots
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ints(r: &[i64]) -> Root {
        r.iter().map(|&v| Scalar::Int(v)).collect()
    }

    #[test]
    fn classical() {
        let a = CartanType::new(Series::A, 3).unwrap();
        assert_eq!(a.simple_root(1).unwrap(), Some(ints(&[1, -1, 0, 0])));
        assert_eq!(a.positive_roots().len(), 6);
        assert_eq!(a.highest_root().unwrap(), ints(&[1, 0, 0, -1]));
        let c = CartanType::new(Series::C, 4).unwrap();
        assert_eq!(c.simple_root(4).unwrap(), Some(ints(&[0, 0, 0, 2])));
        assert_eq!(c.positive_roots()[12], ints(&[2, 0, 0, 0]));
        assert!(a.simple_root(5).is_err());
    }

    #[test]
    fn exceptional() {
        for (n, count) in [(6, 36), (7, 63), (8, 120)] {
            let e = CartanType::new(Series::E, n).unwrap();
            assert_eq!(e.positive_roots().len(), count);
        }
        let e6 = CartanType::new(Series::E, 6).unwrap();
        assert_eq!(e6.positive_roots()[7], ints(&[1, 0, 0, 0, 1, 0, 0, 0]));
        assert_eq!(
            e6.simple_root(6).unwrap(),
            Some(ints(&[0, 0, 0, -1, 1, 0, 0, 0]))
        );
        assert!(e6.simple_root(7).is_err());
        let f = CartanType::new(Series::F, 4).unwrap();
        assert_eq!(f.positive_roots().len(), 24);
        assert_eq!(f.simple_root(5).unwrap(), None);
    }
}
