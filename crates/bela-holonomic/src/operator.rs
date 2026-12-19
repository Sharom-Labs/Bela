//! Differential and recurrence operators: noncommutative polynomials in
//! `Dx` (`Dx*a = a*Dx + a'`) or `Sn` (`Sn*a(n) = a(n + 1)*Sn`) with
//! coefficients in the base ring (`DifferentialOperator`,
//! `RecurrenceOperator`).

use std::sync::Arc;

use bela_core::Expr;

use crate::Result;
use crate::poly::{Base, Dup, add_lists};

/// An operator algebra: the base ring, the generator symbol, and whether
/// the generator shifts (`Sn`) or differentiates (`Dx`).
#[derive(Clone, Debug)]
pub struct Alg {
    pub base: Base,
    pub gen_symbol: Expr,
    pub shift: bool,
}

impl PartialEq for Alg {
    fn eq(&self, o: &Alg) -> bool {
        self.base.ring == o.base.ring && self.gen_symbol == o.gen_symbol
    }
}

impl Alg {
    /// `str(R)`.
    pub fn name(&self) -> String {
        let kind = if self.shift {
            "Recurrence"
        } else {
            "Differential"
        };
        format!(
            "Univariate {kind} Operator Algebra in intermediate {} over the base ring {}",
            bela_core::display::to_str(&self.gen_symbol),
            self.base.ring.name()
        )
    }
}

/// An operator: its coefficients, lowest power of the generator first.
#[derive(Clone, Debug)]
pub struct Op {
    pub coeffs: Vec<Dup>,
    pub alg: Arc<Alg>,
}

impl PartialEq for Op {
    fn eq(&self, o: &Op) -> bool {
        self.coeffs == o.coeffs && *self.alg == *o.alg
    }
}

impl Op {
    pub fn new(coeffs: Vec<Dup>, alg: &Arc<Alg>) -> Op {
        Op {
            coeffs,
            alg: alg.clone(),
        }
    }

    pub fn base(&self) -> &Base {
        &self.alg.base
    }

    /// The highest power of the generator.
    pub fn order(&self) -> usize {
        self.coeffs.len().saturating_sub(1)
    }

    /// The generator: `[0, 1]`.
    pub fn generator(alg: &Arc<Alg>) -> Op {
        Op::new(vec![alg.base.zero(), alg.base.one()], alg)
    }

    /// `self * other` for the coefficients of `other`.
    pub fn mul(&self, other: &[Dup]) -> Op {
        let b = self.base();
        let scale = |c: &Dup, l: &[Dup]| -> Vec<Dup> { l.iter().map(|i| b.mul(i, c)).collect() };
        let mut other = other.to_vec();
        let mut sol = scale(&self.coeffs[0], &other);
        for c in &self.coeffs[1..] {
            // `Dx^i * b` (or `Sn^i * b`) from `Dx^(i-1) * b`.
            if self.alg.shift {
                let mut s = vec![b.zero()];
                s.extend(other.iter().map(|i| b.shift1(i)));
                other = s;
            } else {
                let mut s1 = vec![b.zero()];
                s1.extend(other.iter().cloned());
                let s2: Vec<Dup> = other.iter().map(|i| b.diff(i)).collect();
                other = add_lists(&s1, &s2, |p, q| b.add(p, q));
            }
            sol = add_lists(&sol, &scale(c, &other), |p, q| b.add(p, q));
        }
        Op::new(sol, &self.alg)
    }

    /// `other * self` for a base ring element `other`.
    pub fn rmul(&self, other: &Dup) -> Op {
        let b = self.base();
        Op::new(
            self.coeffs.iter().map(|j| b.mul(other, j)).collect(),
            &self.alg,
        )
    }

    pub fn add(&self, other: &Op) -> Op {
        let b = self.base();
        Op::new(
            add_lists(&self.coeffs, &other.coeffs, |p, q| b.add(p, q)),
            &self.alg,
        )
    }

    /// `self + other` for a base ring element `other`.
    pub fn add_scalar(&self, other: &Dup) -> Op {
        let mut c = self.coeffs.clone();
        c[0] = self.base().add(&c[0], other);
        Op::new(c, &self.alg)
    }

    pub fn neg(&self) -> Op {
        let b = self.base();
        self.rmul(&b.neg(&b.one()))
    }

    /// `self**n` by repeated squaring.
    pub fn pow(&self, n: u64) -> Op {
        if n == 1 {
            return self.clone();
        }
        let b = self.base();
        let mut result = Op::new(vec![b.one()], &self.alg);
        if n == 0 {
            return result;
        }
        if self.coeffs == Op::generator(&self.alg).coeffs {
            let mut sol = vec![b.zero(); n as usize];
            sol.push(b.one());
            return Op::new(sol, &self.alg);
        }
        let mut x = self.clone();
        let mut n = n;
        loop {
            if n % 2 == 1 {
                result = result.mul(&x.coeffs);
            }
            n >>= 1;
            if n == 0 {
                break;
            }
            x = x.mul(&x.coeffs);
        }
        result
    }

    /// `str(self)`.
    pub fn to_str(&self) -> String {
        let b = self.base();
        let g = bela_core::display::to_str(&self.alg.gen_symbol);
        let mut s = String::new();
        for (i, j) in self.coeffs.iter().enumerate() {
            if j.is_empty() {
                continue;
            }
            let j = bela_core::display::to_str(&b.to_sympy(j));
            if i == 0 {
                s += &format!("({j})");
                continue;
            }
            if !s.is_empty() {
                s += " + ";
            }
            let star = if self.alg.shift { "" } else { "*" };
            if i == 1 {
                s += &format!("({j}){star}{g}");
                continue;
            }
            s += &format!("({j}){star}{g}**{i}");
        }
        s
    }

    /// `is_singular(x0)`: `x0` is a root of the leading coefficient.
    pub fn is_singular(&self, x0: &Expr) -> Result<bool> {
        let b = self.base();
        let last = b.to_sympy(self.coeffs.last().expect("an operator"));
        let roots = crate::util::roots(&last, &b.x, None)?;
        Ok(roots.iter().any(|(r, _)| r == x0))
    }
}
