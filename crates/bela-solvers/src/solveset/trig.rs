//! `_solve_trig`, `_solve_trig1` (rewriting in `exp`) and `_solve_trig2`
//! (rewriting in `tan` of the half angle).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyGcdContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use bela_sets::prelude::ConditionContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use super::FuncClass;
use crate::assume::Fact;
use crate::build::expand::Hints;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};
use crate::number::{Integer, Number};
use crate::rewrite::Target;
use crate::set_node::is_finiteset;
use crate::set_node::set_kind;
use crate::util::{atoms_where, has, is_func, is_symbol, is_trig_func, is_trig_or_hyp};

/// `_SolveTrig1Error`, or another error.
pub(crate) enum Trig1 {
    Fail,
    Err(Error),
}

impl From<Error> for Trig1 {
    fn from(e: Error) -> Self {
        Trig1::Err(e)
    }
}

/// The trigonometric or hyperbolic subexpressions with `symbol`, in
/// pre-order, with repeats.
fn preorder_trig(e: &Expr, symbol: &Expr, out: &mut Vec<Expr>) {
    if is_trig_or_hyp(e) && has(e, symbol) {
        out.push(e.clone());
    }
    for a in crate::order::sympy_args(e) {
        preorder_trig(&a, symbol, out);
    }
}

fn has_symbol(e: &Expr) -> bool {
    crate::util::has_where(e, is_symbol)
}

/// `expand_trig`'s hints.
fn trig_hints() -> Hints {
    Hints {
        deep: true,
        power_base: false,
        power_exp: false,
        mul: false,
        log: false,
        multinomial: false,
        basic: false,
        complex: false,
        trig: true,
        force: false,
        factor: false,
    }
}

#[allow(dead_code)]
fn is_tan(e: &Expr) -> bool {
    is_func(e, Func::Tan)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolvesetTrigContextInternal {
    /// `_solve_trig(f, symbol, domain)`.
    fn solve_trig(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr>;
    /// The coefficients of `symbol` in the trigonometric arguments, as
    /// `(numerators, denominators)`; `Err(())` when an argument is not
    /// linear in `symbol`.
    fn trig_arg_coeffs(
        &self,
        args: &[Expr],
        symbol: &Expr,
    ) -> Result<std::result::Result<Vec<Expr>, ()>>;
    /// `_solve_trig1(f, symbol, domain)`.
    fn solve_trig1(
        &self,
        f: &Expr,
        symbol: &Expr,
        domain: &Expr,
    ) -> std::result::Result<Expr, Trig1>;
    /// `_solve_trig2(f, symbol, domain)`; `ValueError` when it gives up.
    fn solve_trig2(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr>;
    /// `degree(e)` of an expression in `y` (`-1` for SymPy's `-oo`).
    fn degree_of(&self, e: &Expr, y: &Expr) -> Result<i64>;
    /// `lcm(list)` of expressions.
    fn lcm_list(&self, v: &[Expr]) -> Result<Expr>;
    /// `gcd(list)` of expressions.
    fn gcd_list(&self, v: &[Expr]) -> Result<Expr>;
    /// `e.as_independent(*syms, as_Add=False)`.
    fn indep_mul_many(&self, e: &Expr, syms: &[Expr]) -> (Expr, Expr);
}

impl SolvesetTrigContextInternal for crate::Context {
    fn solve_trig(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr> {
        let mut found = vec![];
        preorder_trig(f, symbol, &mut found);
        let mut trig_expr: Option<Expr> = None;
        let mut count = 0;
        for e in found {
            match &trig_expr {
                None => {
                    trig_expr = Some(e);
                    count = 1;
                }
                Some(t) if *t == e => count += 1,
                Some(_) => {
                    count = 0;
                    break;
                }
            }
        }
        if count == 1 {
            let t = trig_expr.unwrap();
            let (x, sol) = self.invert_dom(f, &self.zero(), symbol, domain)?;
            if x == *symbol {
                let mut cond = self.boolean(true);
                let others = self.free_symbols(&t).into_iter().any(|s| s != *symbol);
                if others {
                    let (_, h) = self.indep_add(&t.args()[0], symbol);
                    let (m, _) = self.indep_mul(&h, symbol);
                    let (num, den) = self.as_numer_denom(&m);
                    let z = self.zero();
                    let a = self.relational(Compound::Unequality, &num, &z)?;
                    let b = self.relational(Compound::Unequality, &den, &z)?;
                    cond = self.and_or(true, vec![a, b])?;
                }
                return self.condition_set(symbol, &cond, &sol);
            }
            let eq = self.relational(Compound::Equality, f, &self.zero())?;
            return self.condition_set(symbol, &eq, domain);
        }
        if count > 0 {
            let t = trig_expr.unwrap();
            let y = self.dummy(Some("y"), &[], None)?;
            let f_cov = self.subs(f, &t, &y)?;
            // The domain is that of `symbol`, not of the function's values.
            let values = if self.is_real_domain(domain)? {
                self.reals()
            } else {
                self.complexes()
            };
            let sol_cov = self.solveset(&f_cov, &y, &values)?;
            if is_finiteset(&sol_cov) {
                let mut parts = vec![];
                for s in self.elements(&sol_cov).to_vec() {
                    parts.push(self.solve_trig(&self.sub(&t, &s)?, symbol, domain)?);
                }
                return self.set_union(parts, true);
            }
        }
        match self.solve_trig1(f, symbol, domain) {
            Ok(r) => Ok(r),
            Err(Trig1::Err(e)) => Err(e),
            Err(Trig1::Fail) => match self.solve_trig2(f, symbol, domain) {
                Ok(r) => Ok(r),
                Err(Error::InvalidArgument(_)) => Err(Error::NotImplemented(
                    "Solution to this kind of trigonometric equations is yet to be implemented"
                        .into(),
                )),
                Err(e) => Err(e),
            },
        }
    }
    fn trig_arg_coeffs(
        &self,
        args: &[Expr],
        symbol: &Expr,
    ) -> Result<std::result::Result<Vec<Expr>, ()>> {
        let mut coeffs = vec![];
        for ar in args {
            let p = match self.poly_new(ar, std::slice::from_ref(symbol), None) {
                Ok(p) => p,
                Err(Error::Polynomial(_)) => return Ok(Err(())),
                Err(e) => return Err(e),
            };
            match self.poly_degree(&p, 0) {
                Some(d) if d > 1 => return Ok(Err(())),
                Some(1) => coeffs.push(self.poly_all_coeffs(&p)?[0].clone()),
                _ => {}
            }
        }
        Ok(Ok(coeffs))
    }
    fn solve_trig1(
        &self,
        f: &Expr,
        symbol: &Expr,
        domain: &Expr,
    ) -> std::result::Result<Expr, Trig1> {
        let x = self.dummy(Some("x"), &[], None)?;
        let hyp = super::is_function_class_equation(self, FuncClass::Hyp, f, symbol);
        let real_inv = hyp && self.is_real_domain(domain)?;
        let cov = if hyp {
            self.func(Func::Exp, std::slice::from_ref(&x))?
        } else {
            let ix = self.mul([self.imaginary_unit(), x.clone()])?;
            self.func(Func::Exp, &[ix])?
        };
        let f = self.trigsimp(f, "matching", false)?;
        let f_original = f.clone();
        let trigs = atoms_where(&f, is_trig_or_hyp);
        let args: Vec<Expr> = trigs.iter().map(|e| e.args()[0].clone()).collect();
        // `sqrt(1 - cos(x)**2)` becomes `Abs(sin(x))`, which this method
        // doesn't know.
        let solvable = [FuncClass::Trig, FuncClass::Hyp]
            .into_iter()
            .any(|class| super::is_function_class_equation(self, class, &f, symbol));
        if !args.iter().any(|a| has(a, symbol)) || !solvable {
            return Ok(self.solveset(&f_original, symbol, domain)?);
        }
        let coeffs = match self.trig_arg_coeffs(&args, symbol)? {
            Ok(c) => c,
            Err(()) => return Err(Trig1::Fail),
        };
        let mut nums = vec![];
        let mut dens = vec![];
        for c in &coeffs {
            let (n, d) = self.fraction(c, false);
            nums.push(n);
            dens.push(d);
        }
        let l = self.lcm_list(&dens)?;
        let g = self.gcd_list(&nums)?;
        let mu = self.div(&l, &g)?;
        let f = self.subs(&f, symbol, &self.mul([mu.clone(), x.clone()])?)?;
        let f = self.rewrite(&f, Target::Exp)?;
        let f = self.together_(&f);
        let (g, h) = self.fraction(&f, false);
        let y = self.dummy(Some("y"), &[], None)?;
        let (g, h) = (self.expand_(&g), self.expand_(&h));
        let (g, h) = (self.subs(&g, &cov, &y)?, self.subs(&h, &cov, &y)?);
        if has(&g, &x) || has(&h, &x) {
            return Err(Trig1::Fail);
        }
        let sg = self.solveset_complex(&g, &y)?;
        let sh = self.solveset_complex(&h, &y)?;
        let solns = self.set_complement(&sg, &sh, true)?;
        match set_kind(&solns) {
            Some(Compound::ConditionSet) => Err(Trig1::Fail),
            Some(Compound::FiniteSet) => {
                if self.elements(&solns).iter().any(|s| self.is_rootof(s)) {
                    return Err(Trig1::Fail);
                }
                let cov = self.subs(&cov, &x, &self.div(symbol, &mu)?)?;
                let mut parts = vec![];
                for s in self.elements(&solns).to_vec() {
                    let r = if real_inv {
                        self.invert_real(&cov, &s, symbol)?
                    } else {
                        self.invert_complex(&cov, &s, symbol, &self.complexes())?
                    };
                    parts.push(r.1);
                }
                let result = self.set_union(parts, true)?;
                let cond = if has_symbol(&mu) {
                    let syms: Vec<Expr> = atoms_where(&mu, is_symbol);
                    let (munum, muden) = self.fraction(&mu, false);
                    let condnum = self.indep_mul_many(&munum, &syms).1;
                    let condden = self.indep_mul_many(&muden, &syms).1;
                    let z = self.zero();
                    let a = self.relational(Compound::Unequality, &condnum, &z)?;
                    let b = self.relational(Compound::Unequality, &condden, &z)?;
                    self.and_or(true, vec![a, b])?
                } else {
                    self.boolean(true)
                };
                if self.is_complexes(domain) {
                    Ok(self.condition_set(symbol, &cond, &result)?)
                } else {
                    let i = self.set_intersection(vec![result, domain.clone()], true)?;
                    Ok(self.condition_set(symbol, &cond, &i)?)
                }
            }
            Some(Compound::EmptySet) => Ok(self.empty_set()),
            _ => Err(Trig1::Fail),
        }
    }
    fn solve_trig2(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr> {
        let f = self.trigsimp(f, "matching", false)?;
        let f_original = f.clone();
        let unsolved = || -> Result<Expr> {
            let eq = self.relational(Compound::Equality, &f_original, &self.zero())?;
            self.condition_set(symbol, &eq, domain)
        };
        let trigs = atoms_where(
            &f,
            |e| matches!(e.node(), Node::Func(g, _) if is_trig_func(*g)),
        );
        if trigs.is_empty() {
            return unsolved();
        }
        let args: Vec<Expr> = trigs.iter().map(|e| e.args()[0].clone()).collect();
        let coeffs = match self.trig_arg_coeffs(&args, symbol)? {
            Ok(c) => c,
            Err(()) => {
                return Err(Error::InvalidArgument(
                    "give up, we cannot solve if this is not a polynomial in x".into(),
                ));
            }
        };
        let mut nums: Vec<Integer> = vec![];
        let mut dens: Vec<Integer> = vec![];
        for c in &coeffs {
            match c.as_number().and_then(Number::as_fraction) {
                Some((p, q)) => {
                    nums.push(p);
                    dens.push(q);
                }
                None => return unsolved(),
            }
        }
        let x = self.dummy(Some("x"), &[], None)?;
        let lcm = dens.iter().fold(Integer::from(1), |a, b| {
            let g = a.gcd(b);
            Integer::from_big(a.to_big() * b.to_big() / g.to_big())
        });
        let gcd = nums.iter().fold(Integer::from(0), |a, b| a.gcd(b));
        let mu = self.div(
            &self.mul([self.int(2), self.integer(lcm)])?,
            &self.integer(gcd),
        )?;
        let f = self.subs(&f, symbol, &self.mul([mu.clone(), x.clone()])?)?;
        let f = self.rewrite(&f, Target::Tan)?;
        let f = self.expand_with(&f, &trig_hints());
        let f = self.together_(&f);
        let (g, h) = self.fraction(&f, false);
        let y = self.dummy(Some("y"), &[], None)?;
        let (g, h) = (self.expand_(&g), self.expand_(&h));
        let tanx = self.func(Func::Tan, std::slice::from_ref(&x))?;
        let (g, h) = (self.subs(&g, &tanx, &y)?, self.subs(&h, &tanx, &y)?);
        if has(&g, &x) || has(&h, &x) {
            return unsolved();
        }
        // A common zero of both comes from the rewriting, for example where the
        // tangent of half an argument has a pole: the quotient decides there.
        let (g, h) = self.fraction(&self.cancel_(&self.div(&g, &h)?)?, false);
        // The tangent is real only at real points. Other values of it belong to
        // complex points, which this method doesn't find.
        let real = self.is_real_domain(domain)?;
        let values = if real { self.reals() } else { self.complexes() };
        let sg = self.solveset(&g, &y, &values)?;
        let sh = self.solveset(&h, &y, &values)?;
        let solns = self.set_complement(&sg, &sh, true)?;
        match set_kind(&solns) {
            // Without a value of the tangent, its pole can still solve it.
            Some(Compound::FiniteSet | Compound::EmptySet) => {
                if !real
                    && !self
                        .elements(&solns)
                        .iter()
                        .all(|s| crate::assume::facts(s).real() == Some(true))
                {
                    return unsolved();
                }
                let tan_s = self.func(Func::Tan, &[self.div(symbol, &mu)?])?;
                let mut parts = vec![];
                for s in self.elements(&solns).to_vec() {
                    parts.push(self.invert_real(&tan_s, &s, symbol)?.1);
                }
                let mut result = self.set_union(parts, true)?;
                if self.degree_of(&h, &y)? > self.degree_of(&g, &y)? {
                    // The equation holds at the poles of the tangent.
                    let n = self.dummy(Some("n"), &[(Fact::Integer, true)], None)?;
                    let turns = self.add([n.clone(), self.rational(1, 2)?])?;
                    let pole = self.expand(&self.mul([mu.clone(), self.pi(), turns])?)?;
                    let poles = self.img(&n, &pole, &self.set_singleton(Compound::Integers))?;
                    result = self.union2(&result, &poles)?;
                }
                self.set_intersection(vec![result, domain.clone()], true)
            }
            _ => unsolved(),
        }
    }
    fn degree_of(&self, e: &Expr, y: &Expr) -> Result<i64> {
        if !has(e, y) {
            return Ok(if e.is_zero() { -1 } else { 0 });
        }
        let p = self.poly_new(e, std::slice::from_ref(y), None)?;
        Ok(self.poly_degree(&p, 0).unwrap_or(-1))
    }
    fn lcm_list(&self, v: &[Expr]) -> Result<Expr> {
        let mut r = self.one();
        for e in v {
            r = self.poly_lcm(&r, e, &[])?;
        }
        Ok(r)
    }
    fn gcd_list(&self, v: &[Expr]) -> Result<Expr> {
        let mut r = self.zero();
        for e in v {
            r = self.poly_gcd(&r, e, &[])?;
        }
        Ok(r)
    }
    fn indep_mul_many(&self, e: &Expr, syms: &[Expr]) -> (Expr, Expr) {
        let factors = self.make_mul_args(e);
        let (dep, ind): (Vec<Expr>, Vec<Expr>) = factors
            .into_iter()
            .partition(|t| syms.iter().any(|s| has(t, s)));
        (self.mul_(ind), self.raw_mul(dep))
    }
}
