//! The Cartan types: SymPy's `CartanType` constructor, the rank checks of
//! `TypeA(n)`, ..., `TypeG(n)` and the numbers each type knows about itself.

use super::error::{Error, Result};
use super::scalar::Scalar;

/// The series of a simple Lie algebra: A, B, C, D or the exceptional
/// E, F, G.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Series {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
}

impl Series {
    /// The series named by `letter` (SymPy compares it with `"A"`, ...).
    pub fn from_letter(letter: &str) -> Option<Series> {
        Some(match letter {
            "A" => Series::A,
            "B" => Series::B,
            "C" => Series::C,
            "D" => Series::D,
            "E" => Series::E,
            "F" => Series::F,
            "G" => Series::G,
            _ => return None,
        })
    }

    pub fn letter(self) -> &'static str {
        match self {
            Series::A => "A",
            Series::B => "B",
            Series::C => "C",
            Series::D => "D",
            Series::E => "E",
            Series::F => "F",
            Series::G => "G",
        }
    }
}

/// A Cartan type: a series and a rank that `TypeX(n)` accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CartanType {
    pub series: Series,
    pub n: i64,
}

impl CartanType {
    /// SymPy's `CartanType_generator` once the letter and the rank are
    /// parsed: `None` for an unknown letter or an exceptional type of
    /// another rank (E5, F3, ...), as SymPy falls through to `None`.
    pub fn generate(letter: &str, n: i64) -> Result<Option<CartanType>> {
        if n < 0 {
            return Err(Error::value("Lie algebra rank cannot be negative"));
        }
        let Some(series) = Series::from_letter(letter) else {
            return Ok(None);
        };
        let accepted = match series {
            Series::E => (6..=8).contains(&n),
            Series::F => n == 4,
            Series::G => n == 2,
            _ => true,
        };
        if !accepted {
            return Ok(None);
        }
        CartanType::new(series, n).map(Some)
    }

    /// `TypeX(n)`, with its rank check.
    pub fn new(series: Series, n: i64) -> Result<CartanType> {
        let bad = match series {
            Series::A if n < 1 => "n cannot be less than 1",
            Series::B if n < 2 => "n cannot be less than 2",
            Series::C | Series::D if n < 3 => "n cannot be less than 3",
            Series::E if !(6..=8).contains(&n) => "Invalid value of n",
            Series::F if n != 4 => "n should be 4",
            Series::G if n != 2 => "n should be 2",
            _ => return Ok(CartanType { series, n }),
        };
        Err(Error::value(bad))
    }

    /// `rank()`.
    pub fn rank(&self) -> i64 {
        self.n
    }

    /// `dimension()`: the dimension of the space the roots live in.
    pub fn dimension(&self) -> i64 {
        match self.series {
            Series::A => self.n + 1,
            Series::B | Series::C | Series::D => self.n,
            Series::E => 8,
            Series::F => 4,
            Series::G => 3,
        }
    }

    /// `roots()`: the number of roots.
    pub fn roots(&self) -> i64 {
        let n = self.n;
        match self.series {
            Series::A => n * (n + 1),
            Series::B | Series::C => 2 * n * n,
            Series::D => 2 * n * (n - 1),
            Series::E => match n {
                6 => 72,
                7 => 126,
                _ => 240,
            },
            Series::F => 48,
            Series::G => 12,
        }
    }

    /// `basis()`: SymPy's "number of independent generators", a float for
    /// B and D, where SymPy divides with `/`.
    pub fn basis(&self) -> Scalar {
        let n = self.n;
        match self.series {
            Series::A => Scalar::Int(n * n - 1),
            Series::B => Scalar::Float((n * n - n) as f64 / 2.0),
            Series::C => Scalar::Int(n * (2 * n + 1)),
            Series::D => Scalar::Float((n * (n - 1)) as f64 / 2.0),
            Series::E => Scalar::Int(match n {
                6 => 78,
                7 => 133,
                _ => 248,
            }),
            Series::F => Scalar::Int(52),
            Series::G => Scalar::Int(14),
        }
    }

    /// `lie_algebra()`, which only the classical types have.
    pub fn lie_algebra(&self) -> Option<String> {
        let n = self.n;
        Some(match self.series {
            Series::A => format!("su({})", n + 1),
            Series::B | Series::D => format!("so({})", 2 * n),
            Series::C => format!("sp({})", 2 * n),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generator() {
        assert_eq!(
            CartanType::generate("A", 3),
            Ok(Some(CartanType {
                series: Series::A,
                n: 3
            }))
        );
        assert_eq!(CartanType::generate("E", 5), Ok(None));
        assert_eq!(CartanType::generate("Q", 3), Ok(None));
        assert_eq!(
            CartanType::generate("B", 1),
            Err(Error::value("n cannot be less than 2"))
        );
        assert_eq!(
            CartanType::generate("A", -1),
            Err(Error::value("Lie algebra rank cannot be negative"))
        );
    }

    #[test]
    fn counts() {
        let c = CartanType::new(Series::C, 4).unwrap();
        assert_eq!(
            (c.roots(), c.basis(), c.dimension()),
            (32, Scalar::Int(36), 4)
        );
        let b = CartanType::new(Series::B, 3).unwrap();
        assert_eq!(b.basis(), Scalar::Float(3.0));
        assert_eq!(b.lie_algebra().as_deref(), Some("so(6)"));
    }
}
