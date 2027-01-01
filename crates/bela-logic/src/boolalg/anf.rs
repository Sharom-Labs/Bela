//! The algebraic normal form (Zhegalkin polynomials) of
//! `sympy/logic/boolalg.py`: `to_anf` and the classes' `to_anf` methods,
//! `is_anf`, `distribute_xor_over_and`, `anf_coeffs` and `ANFform`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::combinations;
use crate::Result;
use crate::boolean_support::is_literal;
use crate::error::Error;
use crate::expr::{Compound, Expr, Node};
use crate::order::sympy_args;

fn kind(e: &Expr) -> Option<Compound> {
    match e.node() {
        Node::Compound(k, _) => Some(*k),
        _ => None,
    }
}

fn is_not(e: &Expr) -> bool {
    kind(e) == Some(Compound::Not)
}

fn is_symbol(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(_))
}

/// `is_anf(expr)`.
pub fn is_anf(e: &Expr) -> bool {
    if is_literal(e) && !is_not(e) {
        return true;
    }
    match kind(e) {
        Some(Compound::And) => e.args().iter().all(is_symbol),
        Some(Compound::Xor) => e.args().iter().all(|a| match kind(a) {
            Some(Compound::And) => a.args().iter().all(is_symbol),
            _ => is_literal(a) && !is_not(a),
        }),
        _ => false,
    }
}

/// `anf_coeffs(truthvalues)`: the coefficients mod 2 of the Zhegalkin
/// polynomial with these truth values.
pub fn anf_coeffs(truthvalues: &[u8]) -> Result<Vec<u8>> {
    let len = truthvalues.len();
    // n = len('{:b}'.format(len)) - 1
    let n = if len == 0 {
        0
    } else {
        (usize::BITS - 1 - len.leading_zeros()) as usize
    };
    if len != 1 << n {
        return Err(Error::InvalidArgument(format!(
            "The number of truth values must be a power of two, got {len}"
        )));
    }
    let mut coeffs: Vec<Vec<u8>> = truthvalues.iter().map(|&v| vec![v]).collect();
    for i in 0..n {
        let mut tmp = vec![];
        for j in 0..1usize << (n - i - 1) {
            let (a, b) = (&coeffs[2 * j], &coeffs[2 * j + 1]);
            let mut t = a.clone();
            t.extend(a.iter().zip(b).map(|(x, y)| x ^ y));
            tmp.push(t);
        }
        coeffs = tmp;
    }
    Ok(coeffs.swap_remove(0))
}

#[cfg(test)]
mod tests {
    use super::super::combinations;
    use super::anf_coeffs;

    #[test]
    fn coeffs() {
        crate::test_support::install_subsystems();
        assert_eq!(anf_coeffs(&[1, 0]).unwrap(), vec![1, 1]);
        assert_eq!(anf_coeffs(&[1, 1, 1, 0]).unwrap(), vec![1, 0, 0, 1]);
        assert_eq!(anf_coeffs(&[1, 1, 0, 1]).unwrap(), vec![1, 0, 1, 1]);
        assert!(anf_coeffs(&[1, 1, 0]).is_err());
    }

    #[test]
    fn combos() {
        crate::test_support::install_subsystems();
        assert_eq!(combinations(3, 2), vec![vec![0, 1], vec![0, 2], vec![1, 2]]);
        assert_eq!(combinations(2, 2), vec![vec![0, 1]]);
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BoolalgAnfContext {
    /// `to_anf(expr, deep)`.
    fn to_anf(&self, e: &Expr, deep: bool) -> Result<Expr>;
    /// `distribute_xor_over_and(expr)`.
    fn distribute_xor_over_and(&self, e: &Expr) -> Result<Expr>;
    /// `ANFform(variables, truthvalues)`.
    fn anf_form(&self, variables: &[Expr], truthvalues: &[u8]) -> Result<Expr>;
}

impl BoolalgAnfContext for crate::Context {
    fn to_anf(&self, e: &Expr, deep: bool) -> Result<Expr> {
        if is_anf(e)
            || (crate::build::logic::is_boolean(e)
                && !crate::boolean_support::is_boolean_function(e))
        {
            return Ok(e.clone());
        }
        self.anf_method(e, deep)
    }
    fn distribute_xor_over_and(&self, e: &Expr) -> Result<Expr> {
        match kind(e) {
            Some(Compound::And) => {
                let args = sympy_args(e);
                let Some(i) = args.iter().position(|a| kind(a) == Some(Compound::Xor)) else {
                    return Ok(e.clone());
                };
                let conj = args[i].clone();
                let rest_args = args
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, a)| a.clone())
                    .collect();
                let rest = self.and_or(true, rest_args)?;
                let mut terms = vec![];
                for c in sympy_args(&conj) {
                    let t = self.and_or(true, vec![c, rest.clone()])?;
                    terms.push(self.distribute_xor_over_and(&t)?);
                }
                self.xor_opt(terms, false)
            }
            Some(Compound::Xor) => {
                let mut terms = vec![];
                for x in sympy_args(e) {
                    terms.push(self.distribute_xor_over_and(&x)?);
                }
                self.xor_opt(terms, false)
            }
            _ => Ok(e.clone()),
        }
    }
    fn anf_form(&self, variables: &[Expr], truthvalues: &[u8]) -> Result<Expr> {
        let n = variables.len();
        if Some(truthvalues.len()) != 1usize.checked_shl(n as u32) {
            return Err(Error::InvalidArgument(format!(
                "The number of truth values must be equal to 2^{n}, got {}",
                truthvalues.len()
            )));
        }
        let coeffs = anf_coeffs(truthvalues)?;
        let mut terms = vec![];
        for (i, &c) in coeffs.iter().enumerate() {
            if c != 1 {
                continue;
            }
            // The i-th tuple of product((0, 1), repeat=n): the bits of i.
            let vs: Vec<Expr> = (0..n)
                .filter(|j| (i >> (n - 1 - j)) & 1 == 1)
                .map(|j| variables[j].clone())
                .collect();
            terms.push(if vs.is_empty() {
                self.boolean(true)
            } else {
                self.and_or(true, vs)?
            });
        }
        self.xor_opt(terms, false)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait BoolalgAnfContextInternal {
    /// `expr.to_anf(deep)`, the method of `expr`'s class.
    fn anf_method(&self, e: &Expr, deep: bool) -> Result<Expr>;
    /// `cls._to_anf(*args, deep=deep)`.
    fn anf_args(&self, k: Compound, args: Vec<Expr>, deep: bool) -> Result<Expr>;
}

impl BoolalgAnfContextInternal for crate::Context {
    fn anf_method(&self, e: &Expr, deep: bool) -> Result<Expr> {
        if !crate::boolean_support::is_boolean_function(e) {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'to_anf'",
                crate::order::class_name(e)
            )));
        }
        let k = kind(e).expect("BooleanFunction has a compound kind");
        let args = sympy_args(e);
        match k {
            Compound::And => {
                if !deep {
                    return Ok(e.clone());
                }
                let r = self.anf_args(Compound::And, args, deep)?;
                self.distribute_xor_over_and(&r)
            }
            Compound::Or => {
                let n = args.len();
                let mut terms = vec![];
                for j in 1..=n {
                    for combo in combinations(n, j) {
                        let a =
                            self.and_or(true, combo.iter().map(|&i| args[i].clone()).collect())?;
                        terms.push(if deep { self.to_anf(&a, deep)? } else { a });
                    }
                }
                self.xor_opt(terms, false)
            }
            Compound::Not => self.anf_args(
                Compound::Xor,
                vec![self.boolean(true), args[0].clone()],
                deep,
            ),
            Compound::Implies => {
                let ab = self.and_or(true, args.clone())?;
                self.anf_args(
                    Compound::Xor,
                    vec![self.boolean(true), args[0].clone(), ab],
                    deep,
                )
            }
            Compound::Equivalent => {
                let a = self.and_or(true, args.clone())?;
                let mut nots = vec![];
                for x in &args {
                    nots.push(self.to_anf(&self.not(x)?, false)?);
                }
                let b = self.distribute_xor_over_and(&self.and_or(true, nots)?)?;
                self.anf_args(Compound::Xor, vec![a, b], deep)
            }
            Compound::Xor | Compound::ITE | Compound::Nand | Compound::Nor | Compound::Xnor => {
                self.anf_args(k, args, deep)
            }
            _ => Ok(e.clone()),
        }
    }
    fn anf_args(&self, k: Compound, args: Vec<Expr>, deep: bool) -> Result<Expr> {
        let mut new = Vec::with_capacity(args.len());
        for a in args {
            // Another Boolean, like `x**2 < 1`, is an atom of the form.
            let inner = crate::boolean_support::is_boolean_function(&a)
                || !crate::build::logic::is_boolean(&a);
            new.push(if deep && inner && (!is_literal(&a) || is_not(&a)) {
                self.anf_method(&a, deep)?
            } else {
                a
            });
        }
        match k {
            Compound::Xor => self.xor_opt(new, false),
            k => self.logic_rebuild(k, new),
        }
    }
}
