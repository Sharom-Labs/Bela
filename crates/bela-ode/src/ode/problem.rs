//! `SingleODEProblem` (`sympy/solvers/ode/single.py`): an ODE in one
//! function of one variable, with the derived forms the solvers match on
//! computed once.
#[allow(unused_imports)]
use crate::prelude::*;

use std::cell::OnceCell;

use super::deutils::{ode_order, preprocess};
use super::util::*;
use crate::expr::{Context, Expr};
use crate::hash::ExprSet;
use crate::number::Integer;
use crate::{Error, Result};

/// `{i: coefficient of f(x).diff(x, i)}` for `i` in `0..=order`, with the
/// inhomogeneous part (the term free of `f`) at `-1`; as SymPy's dicts.
#[derive(Clone, Debug)]
pub struct LinearCoeffs {
    /// `r[i]` for `i` in `0..=order`.
    pub terms: Vec<Expr>,
    /// `r[-1]`.
    pub rhs: Expr,
}

impl LinearCoeffs {
    pub fn get(&self, i: i64) -> &Expr {
        if i < 0 {
            &self.rhs
        } else {
            &self.terms[i as usize]
        }
    }
}

pub struct OdeProblem {
    pub c: Context,
    pub eq: Expr,
    pub func: Expr,
    pub sym: Expr,
    pub prep: bool,
    /// The `xi` and `eta` parameters, when the caller passed them (even as
    /// `None`): `None` when absent, `Some(None)` when given as `None`.
    pub xi: Option<Option<Expr>>,
    pub eta: Option<Option<Expr>>,
    order: OnceCell<usize>,
    preprocessed: OnceCell<Expr>,
    expanded: OnceCell<Expr>,
    high_order_free: OnceCell<Expr>,
}

impl OdeProblem {
    pub fn new(c: &Context, eq: &Expr, func: &Expr, sym: &Expr, prep: bool) -> OdeProblem {
        OdeProblem {
            c: c.clone(),
            eq: eq.clone(),
            func: func.clone(),
            sym: sym.clone(),
            prep,
            xi: None,
            eta: None,
            order: OnceCell::new(),
            preprocessed: OnceCell::new(),
            expanded: OnceCell::new(),
            high_order_free: OnceCell::new(),
        }
    }

    pub fn with_params(mut self, xi: Option<Expr>, eta: Option<Expr>) -> OdeProblem {
        self.xi = Some(xi);
        self.eta = Some(eta);
        self
    }

    pub fn with_order(mut self, order: usize) -> OdeProblem {
        self.order = OnceCell::from(order);
        self
    }

    pub fn order(&self) -> usize {
        *self.order.get_or_init(|| ode_order(&self.eq, &self.func))
    }

    /// `f(x).diff(x, n)`.
    pub fn df(&self, n: usize) -> Result<Expr> {
        diffn(&self.c, &self.func, &self.sym, n)
    }

    pub fn eq_preprocessed(&self) -> Result<Expr> {
        if let Some(e) = self.preprocessed.get() {
            return Ok(e.clone());
        }
        let e = if self.prep {
            let (e, f) = preprocess(&self.c, &self.eq, Some(&self.func))?;
            if f != self.func {
                return Err(Error::InvalidArgument(String::new()));
            }
            e
        } else {
            self.eq.clone()
        };
        Ok(self.preprocessed.get_or_init(|| e).clone())
    }

    pub fn eq_expanded(&self) -> Result<Expr> {
        if let Some(e) = self.expanded.get() {
            return Ok(e.clone());
        }
        let e = expand(&self.c, &self.eq_preprocessed()?)?;
        Ok(self.expanded.get_or_init(|| e).clone())
    }

    /// The equation divided by the power of `f(x)` in the coefficient of
    /// its highest derivative, or else expanded.
    pub fn eq_high_order_free(&self) -> Result<Expr> {
        if let Some(e) = self.high_order_free.get() {
            return Ok(e.clone());
        }
        let c = &self.c;
        let a = wild(c, "a", std::slice::from_ref(&self.func))?;
        let c1 = wild(c, "c1", std::slice::from_ref(&self.sym))?;
        let mut reduced = None;
        if is_add(&self.eq) {
            let deriv_coef = coeff(c, &self.eq, &self.df(self.order())?);
            if !deriv_coef.is_one() && !deriv_coef.is_zero() {
                let pat = m2(c, &a, &pow(c, &self.func, &c1));
                if let Some(r) = mtch(c, &deriv_coef, &pat)? {
                    if let Some(k) = get(&r, &c1).filter(|k| !k.is_zero()) {
                        let den = pow(c, &self.func, &k);
                        reduced = Some(add(
                            c,
                            args(&self.eq).iter().map(|t| div(c, t, &den)).collect(),
                        ));
                    }
                }
            }
        }
        let e = match reduced {
            Some(e) => e,
            None => expand(c, &self.eq)?,
        };
        Ok(self.high_order_free.get_or_init(|| e).clone())
    }

    /// The symbols the numbered constants must avoid: the free symbols and
    /// the names of the applied functions.
    fn constant_exclusions(&self) -> ExprSet {
        constant_exclusions(&self.c, std::slice::from_ref(&self.eq))
    }

    /// `get_numbered_constants(num)`: `C1, C2, ...` not in the equation.
    pub fn numbered_constants(&self, num: usize) -> Vec<Expr> {
        numbered_symbols(&self.c, "C", 1, &self.constant_exclusions(), num)
    }

    pub fn is_autonomous(&self) -> Result<bool> {
        let u = dummy(&self.c, "u");
        let e = subs(&self.c, &self.eq, &self.func, &u)?;
        Ok(!has_free(&self.c, &e, &self.sym))
    }

    /// `get_linear_coefficients(eq, func, order)`.
    pub fn linear_coefficients(
        &self,
        eq: &Expr,
        func: &Expr,
        order: usize,
    ) -> Result<Option<LinearCoeffs>> {
        linear_coefficients(&self.c, eq, func, order)
    }
}

/// `get_linear_coefficients(eq, func, order)` of `SingleODEProblem`.
pub fn linear_coefficients(
    c: &Context,
    eq: &Expr,
    func: &Expr,
    order: usize,
) -> Result<Option<LinearCoeffs>> {
    let x = func
        .args()
        .first()
        .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
    let syms: Vec<Expr> = (0..=order)
        .map(|i| diffn(c, func, x, i))
        .collect::<Result<_>>()?;
    let symset: ExprSet = syms.iter().cloned().collect();
    let (rhs, lhs_terms) = match c.lin_eq_to_dict1(eq, &syms, &symset) {
        Ok(r) => r,
        Err(Error::InvalidArgument(m)) if m.trim_start().starts_with("nonlinear") => {
            return Ok(None);
        }
        Err(e) => return Err(e),
    };
    if has(&rhs, func) || lhs_terms.iter().any(|(_, v)| has(v, func)) {
        return Ok(None);
    }
    let terms = syms
        .iter()
        .map(|s| {
            lhs_terms
                .iter()
                .find(|(k, _)| k == s)
                .map_or_else(|| c.zero(), |(_, v)| v.clone())
        })
        .collect();
    Ok(Some(LinearCoeffs { terms, rhs }))
}

/// The free symbols of `eqs` and `Symbol(str(f.func))` for each applied
/// function in them (`iter_numbered_constants`' exclusions).
pub fn constant_exclusions(c: &Context, eqs: &[Expr]) -> ExprSet {
    let mut set = ExprSet::default();
    for e in eqs {
        set.extend(c.free_symbols(e));
        for f in atoms_where(e, is_function) {
            set.insert(c.symbol(&function_name(&f)));
        }
    }
    set
}

/// `str(f.func)` of an applied function.
pub fn function_name(f: &Expr) -> String {
    match f.node() {
        crate::expr::Node::Func(g, _) => g.name().to_string(),
        crate::expr::Node::Apply(h, _) => h.name().to_string(),
        _ => sstr(f),
    }
}

/// Public numbered-constant result: one symbol only when num is exactly one.
#[derive(Debug, PartialEq, Eq)]
pub enum NumberedConstants {
    One(Expr),
    Many(Vec<Expr>),
}

/// The public helper's range and lazy numbered-symbol traversal. Index
/// rendering and addition retain the caller's scalar protocol; no narrowing
/// of signed counts or indices is needed.
pub fn numbered_constants<S, E>(
    c: &Context,
    eqs: &[Expr],
    prefix: &str,
    num: &Integer,
    start: S,
    mut render: impl FnMut(&S) -> std::result::Result<String, E>,
    mut add: impl FnMut(&S, &Integer) -> std::result::Result<S, E>,
) -> std::result::Result<NumberedConstants, E> {
    let excluded = constant_exclusions(c, eqs);
    let mut out = vec![];
    let mut emitted = Integer::ZERO;
    let mut index = start;
    while emitted < *num {
        let symbol = c.symbol(&format!("{prefix}{}", render(&index)?));
        if !excluded.contains(&symbol) {
            out.push(symbol);
            emitted = emitted.add(&Integer::ONE);
        }
        // numbered_symbols yields before advancing. The final next() must
        // not attempt an addition that the caller's index may not support.
        if emitted < *num {
            index = add(&index, &Integer::ONE)?;
        }
    }
    Ok(if num.is_one() {
        NumberedConstants::One(out.pop().expect("one requested constant"))
    } else {
        NumberedConstants::Many(out)
    })
}

/// `numbered_symbols(prefix, start=start, exclude=exclude)`, the first
/// `num`.
pub fn numbered_symbols(
    c: &Context,
    prefix: &str,
    start: usize,
    exclude: &ExprSet,
    num: usize,
) -> Vec<Expr> {
    let mut out = vec![];
    let mut i = start;
    while out.len() < num {
        let s = c.symbol(&format!("{prefix}{i}"));
        if !exclude.contains(&s) {
            out.push(s);
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod numbered_constant_tests {
    use super::*;

    #[test]
    fn negative_constant_counts_do_not_touch_the_start() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        for num in [
            Integer::from(-1),
            Integer::from_big("-1000000000000000000000000000000".parse().unwrap()),
            Integer::ZERO,
        ] {
            let result = numbered_constants(
                &c,
                &[],
                "C",
                &num,
                (),
                |_| -> std::result::Result<String, ()> { panic!("rendered unused start") },
                |_, _| -> std::result::Result<(), ()> { panic!("advanced unused start") },
            )
            .unwrap();
            assert_eq!(result, NumberedConstants::Many(vec![]));
        }
    }

    #[test]
    fn constant_indices_are_unbounded_and_advance_only_when_needed() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let start = Integer::from_big("1000000000000000000000000000000".parse().unwrap());
        let result = numbered_constants(
            &c,
            &[],
            "C",
            &Integer::from(2),
            start,
            |index| Ok::<_, ()>(index.to_string()),
            |index, step| Ok(index.add(step)),
        )
        .unwrap();
        assert_eq!(
            result,
            NumberedConstants::Many(vec![
                c.symbol("C1000000000000000000000000000000"),
                c.symbol("C1000000000000000000000000000001"),
            ])
        );
        let result = numbered_constants(
            &c,
            &[],
            "C",
            &Integer::ONE,
            "a",
            |index| Ok::<_, ()>(index.to_string()),
            |_, _| panic!("advanced after the final yield"),
        )
        .unwrap();
        assert_eq!(result, NumberedConstants::One(c.symbol("Ca")));
    }
}
