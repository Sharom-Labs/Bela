//! The Pauli algebra (`sympy/physics/paulialgebra.py`): `Pauli(i, label)`
//! is a noncommutative hermitian symbol named `label` + `i` of a `Symbol`
//! subclass; products of two with the same label and integer powers
//! evaluate. Ported from SymPy 1.14 (BSD-3-Clause).
use crate::expr::Special;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Expr, Node, Number, Result};

/// The index and label of a Pauli symbol (`sigma3` is `(3, "sigma")`).
pub fn pauli_parts(e: &Expr) -> Option<(i64, String)> {
    let Node::Symbol(s) = e.node() else {
        return None;
    };
    s.subclass()?;
    let name = s.name();
    let digit = name.chars().last()?.to_digit(10)?;
    Some((i64::from(digit), name[..name.len() - 1].to_string()))
}

/// `epsilon(i, j, k)`, the Levi-Civita symbol on 1, 2, 3.
fn epsilon(i: i64, j: i64, k: i64) -> i64 {
    match (i, j, k) {
        (1, 2, 3) | (2, 3, 1) | (3, 1, 2) => 1,
        (1, 3, 2) | (3, 2, 1) | (2, 1, 3) => -1,
        _ => 0,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PauliContext {
    /// `a * b` for two Pauli symbols: `delta(j, k) + I*sum(epsilon(j, k,
    /// l)*Pauli(l))` for the same label, else `None` (an ordinary product).
    fn pauli_mul(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
    /// `Pauli._eval_power(e)`: `b**(e % 2)` for a positive integer `e`.
    fn pauli_power(&self, b: &Expr, e: &Expr) -> Option<Expr>;
    /// `evaluate_pauli_product(arg)`.
    fn evaluate_pauli_product(&self, arg: &Expr) -> Result<Expr>;
}

impl PauliContext for crate::Context {
    fn pauli_mul(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        let (Some((j, jlab)), Some((k, klab))) = (pauli_parts(a), pauli_parts(b)) else {
            return Ok(None);
        };
        if jlab != klab {
            return Ok(None);
        }
        let i = self.special(Special::ImaginaryUnit);
        let mut terms = vec![self.int(i64::from(j == k))];
        for l in 1..=3 {
            let Some(p) = self.pauli_like(a, l, &jlab)? else {
                return Ok(None);
            };
            terms.push(self.mul([i.clone(), self.int(epsilon(j, k, l)), p])?);
        }
        let mut sum = terms[0].clone();
        for t in &terms[1..] {
            sum = self.add([sum, t.clone()])?;
        }
        Ok(Some(sum))
    }
    fn pauli_power(&self, b: &Expr, e: &Expr) -> Option<Expr> {
        match e.as_number() {
            Some(Number::Integer(n)) if !n.is_zero() && !n.is_negative() => {
                if n.is_even() {
                    Some(self.one())
                } else {
                    Some(b.clone())
                }
            }
            _ => None,
        }
    }
    fn evaluate_pauli_product(&self, arg: &Expr) -> Result<Expr> {
        use crate::quantum::{QRole, is};
        let is_pauli = |e: &Expr| pauli_parts(e).is_some();
        let odd = |x: &Expr| crate::assume::ask(x, crate::assume::Fact::Odd) == Some(true);
        if let Node::Pow([b, x]) = arg.node()
            && is_pauli(b)
        {
            return Ok(if odd(x) { b.clone() } else { self.one() });
        }
        if let Node::Add(_) = arg.node() {
            let parts = crate::order::sympy_args(arg)
                .iter()
                .map(|p| self.evaluate_pauli_product(p))
                .collect::<Result<Vec<_>>>()?;
            return self.add(parts);
        }
        let tensor = |t: &Expr| -> Result<Expr> {
            let parts = t
                .args()
                .iter()
                .map(|p| self.evaluate_pauli_product(p))
                .collect::<Result<Vec<_>>>()?;
            self.q_role_new(QRole::TensorProduct, parts)
        };
        if is(arg, QRole::TensorProduct) {
            return tensor(arg);
        }
        if !matches!(arg.node(), Node::Mul(_)) {
            return Ok(arg.clone());
        }
        let mut start;
        let mut end = arg.clone();
        loop {
            start = end.clone();
            // `start.as_coeff_mul()`
            let (coeff, factors) = match start.node() {
                Node::Mul(_) => {
                    let a = crate::order::sympy_args(&start);
                    if a[0].as_number().is_some() {
                        (a[0].clone(), a[1..].to_vec())
                    } else {
                        (self.one(), a)
                    }
                }
                _ => (self.one(), vec![start.clone()]),
            };
            let mut sigma = self.one();
            let mut com = self.one();
            let mut keeper = self.one();
            for el in &factors {
                if is_pauli(el) {
                    sigma = self.pauli_py_mul(&sigma, el)?;
                } else if !crate::assume::commutes(el) {
                    match el.node() {
                        Node::Pow([b, x]) if is_pauli(b) => {
                            if odd(x) {
                                sigma = self.pauli_py_mul(&sigma, b)?;
                            }
                        }
                        _ if is(el, QRole::TensorProduct) => {
                            let k = self.pauli_py_mul(&keeper, &sigma)?;
                            keeper = self.pauli_py_mul(&k, &tensor(el)?)?;
                            sigma = self.one();
                        }
                        _ => {
                            let k = self.pauli_py_mul(&keeper, &sigma)?;
                            keeper = self.pauli_py_mul(&k, el)?;
                            sigma = self.one();
                        }
                    }
                } else {
                    com = self.mul([com, el.clone()])?;
                }
            }
            let e1 = self.pauli_py_mul(&coeff, &keeper)?;
            let e2 = self.pauli_py_mul(&e1, &sigma)?;
            end = self.pauli_py_mul(&e2, &com)?;
            if end == *arg || start == end {
                break;
            }
        }
        Ok(end)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PauliContextInternal {
    /// `Pauli(i, label)` of the class of `like`.
    fn pauli_like(&self, like: &Expr, i: i64, label: &str) -> Result<Option<Expr>>;
    /// `a * b` as Python's `*` evaluates it: two Pauli symbols multiply
    /// out (`Pauli.__mul__`).
    fn pauli_py_mul(&self, a: &Expr, b: &Expr) -> Result<Expr>;
}

impl PauliContextInternal for crate::Context {
    fn pauli_like(&self, like: &Expr, i: i64, label: &str) -> Result<Option<Expr>> {
        let Node::Symbol(s) = like.node() else {
            return Ok(None);
        };
        let Some(class) = s.subclass() else {
            return Ok(None);
        };
        self.symbol_subclass(&format!("{label}{i}"), s.given(), class)
            .map(Some)
    }
    fn pauli_py_mul(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        if pauli_parts(a).is_some()
            && pauli_parts(b).is_some()
            && let Some(p) = self.pauli_mul(a, b)?
        {
            return Ok(p);
        }
        self.mul([a.clone(), b.clone()])
    }
}
