//! Evaluation of rule right-hand sides and conditions, and Rubi's utility
//! functions implemented natively on bela.
//!
//! Rubi's utilities are Mathematica programs written against Mathematica's
//! evaluator (automatic simplification, canonical order, `PossibleZeroQ`,
//! `Refine`). Interpreting them literally would need a Mathematica
//! emulator; instead each one used by a translated section is implemented
//! here against bela operations, keeping Rubi's documented contract.
//! Helper predicates that are pure boolean combinations of other utilities
//! (`IntLinearQ`) are interpreted from their translated definitions.
use bela_polytools::prelude::PartfracContext as _;
use bela_polytools::prelude::PolyApiArithmeticContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiDivisionContext as _;
use bela_polytools::prelude::PolyApiGcdContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
use bela_polytools::prelude::PolyRationalContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::assume::Fact;
use bela_core::raw::{FunctionRef, as_function_class};
use bela_core::{Context, Expr, Func, Node, Number, Special};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::{Fail, Rubi};
use bela_language::pattern::{Binds, Matcher};
use bela_language::term::Term;

#[derive(Clone, Debug)]
pub enum Val {
    E(Expr),
    B(bool),
    L(Vec<Val>),
}

pub use bela_language::functions::func_of;

pub struct Ev<'a> {
    pub rubi: &'a Rubi,
    pub c: &'a Context,
    pub names: &'a [String],
    pub binds: &'a Binds,
    pub locals: Vec<(String, Val)>,
    pub depth: usize,
}

fn eng(e: bela_core::Error) -> Fail {
    Fail::Engine(e)
}

impl Ev<'_> {
    pub fn expr(&mut self, t: &Term) -> Result<Expr, Fail> {
        match self.eval(t)? {
            Val::E(e) => Ok(e),
            Val::B(b) => Err(Fail::Unsupported(format!(
                "boolean {b} where expression expected"
            ))),
            Val::L(_) => Err(Fail::Unsupported("list where expression expected".into())),
        }
    }

    pub fn truth(&mut self, t: &Term) -> Result<bool, Fail> {
        match self.eval(t)? {
            Val::B(b) => Ok(b),
            Val::E(e) => Err(Fail::Unsupported(format!(
                "expression {e} where boolean expected"
            ))),
            Val::L(_) => Err(Fail::Unsupported("list where boolean expected".into())),
        }
    }

    fn lookup(&self, name: &str) -> Option<Val> {
        if let Some((_, v)) = self.locals.iter().rev().find(|(n, _)| n == name) {
            return Some(v.clone());
        }
        let i = self.names.iter().position(|n| n == name)?;
        self.binds[i].clone().map(Val::E)
    }

    pub fn eval(&mut self, t: &Term) -> Result<Val, Fail> {
        // A utility can recursively enter this legacy term adapter without
        // returning through Session::eval's stack guard. Keep the adapter's
        // frame on a grown segment, without changing integration fuel/depth.
        stacker::maybe_grow(256 * 1024, 4 * 1024 * 1024, || self.eval_inner(t))
    }

    #[inline(never)]
    fn eval_inner(&mut self, t: &Term) -> Result<Val, Fail> {
        let c = self.c;
        match t {
            Term::Num(s) => Ok(Val::E(number(c, s)?)),
            Term::NativeSymbol(e) => Ok(Val::E(c.import(e).map_err(eng)?)),
            Term::Str(_) => Err(Fail::Unsupported("string".into())),
            Term::Sym(s) => {
                if let Some(v) = self.lookup(s) {
                    return Ok(v);
                }
                Ok(match s.as_str() {
                    "True" => Val::B(true),
                    "False" => Val::B(false),
                    "E" => Val::E(c.special(Special::E)),
                    "Pi" => Val::E(c.special(Special::Pi)),
                    "I" => Val::E(c.special(Special::ImaginaryUnit)),
                    _ => Val::E(c.symbol(s)),
                })
            }
            Term::App(h, args) => {
                if let Some((order, function, arg)) = t.unary_derivative() {
                    let order = self.expr(order)?;
                    if !matches!(order.node(), Node::Number(Number::Integer(_))) {
                        return Err(Fail::Unsupported("noninteger derivative order".into()));
                    }
                    let function = self.expr(function)?;
                    let class = match as_function_class(&function) {
                        Some(f) => f.clone(),
                        None => {
                            let Node::Symbol(name) = function.node() else {
                                return Err(Fail::Unsupported("derivative function head".into()));
                            };
                            FunctionRef::Head(
                                bela_core::function::FunctionHead::undefined(name.name(), &[])
                                    .map_err(eng)?,
                            )
                        }
                    };
                    let arg = self.expr(arg)?;
                    let x = if matches!(arg.node(), Node::Symbol(_)) {
                        arg.clone()
                    } else {
                        c.dummy(Some("rubiDerivative"), &[], None).map_err(eng)?
                    };
                    let applied = class.apply(c, std::slice::from_ref(&x)).map_err(eng)?;
                    let d = c
                        .derivative(&applied, &[(x.clone(), order)], true)
                        .map_err(eng)?;
                    return c.subs(&d, &x, &arg).map(Val::E).map_err(eng);
                }
                if let Some(Val::E(f)) = h.sym().and_then(|name| self.lookup(name))
                    && let Some(class) = as_function_class(&f)
                {
                    let args = self.exprs(args)?;
                    return class.apply(c, &args).map(Val::E).map_err(eng);
                }
                let head = t
                    .head()
                    .ok_or_else(|| Fail::Unsupported(format!("head of {t}")))?;
                self.apply(head, args)
            }
        }
    }

    pub(crate) fn exprs(&mut self, args: &[Term]) -> Result<Vec<Expr>, Fail> {
        args.iter().map(|a| self.expr(a)).collect()
    }

    fn apply(&mut self, head: &str, args: &[Term]) -> Result<Val, Fail> {
        let c = self.c;
        let e = |r: bela_core::Result<Expr>| r.map(Val::E).map_err(eng);
        match head {
            "SinIntegral" | "CosIntegral" | "SinhIntegral" | "CoshIntegral" if args.len() == 1 => {
                // Private Rubi RHS constructor spellings for existing native
                // functions, not new frontend operations or dispatch names.
                let function = match head {
                    "SinIntegral" => Func::Si,
                    "CosIntegral" => Func::Ci,
                    "SinhIntegral" => Func::Shi,
                    _ => Func::Chi,
                };
                let argument = self.expr(&args[0])?;
                e(c.func(function, &[argument]))
            }
            name if crate::trig::is_inert_head(name) && args.len() == 1 => {
                let arg = self.expr(&args[0])?;
                crate::trig::inert(c, name, &arg).map(Val::E)
            }
            "TrigQ" if args.len() == 1 => {
                let u = self.expr(&args[0])?;
                Ok(Val::B(crate::trig::trig_q(&u)))
            }
            "InertTrigQ" if (1..=3).contains(&args.len()) => {
                let values = self.exprs(args)?;
                Ok(Val::B(crate::trig::inert_trig_q(&values)))
            }
            "InertReciprocalQ" if args.len() == 2 => {
                let f = self.expr(&args[0])?;
                let g = self.expr(&args[1])?;
                Ok(Val::B(crate::trig::inert_reciprocal_q(&f, &g)))
            }
            "FunctionOfTrigOfLinearQ" if args.len() == 2 => {
                let u = self.expr(&args[0])?;
                let x = self.expr(&args[1])?;
                crate::trig::same_linear_argument(c, &u, &x).map(Val::B)
            }
            "DeactivateTrig" if args.len() == 2 => {
                let u = self.expr(&args[0])?;
                let x = self.expr(&args[1])?;
                crate::trig::deactivate(c, &u, &x).map(Val::E)
            }
            "ActivateTrig" if args.len() == 1 => {
                let arg = self.expr(&args[0])?;
                crate::trig::activate(c, &arg).map(Val::E)
            }
            "Plus" => {
                let xs = self.exprs(args)?;
                e(c.add(xs))
            }
            "Times" => {
                let xs = self.exprs(args)?;
                e(c.mul(xs))
            }
            "Power" => {
                let xs = self.exprs(args)?;
                e(c.pow(&xs[0], &xs[1]))
            }
            "Rational" if args.len() == 2 => {
                let a = self.exprs(args)?;
                e(c.div(&a[0], &a[1]))
            }
            "Sqrt" => {
                let a = self.expr(&args[0])?;
                e(c.pow(&a, &c.rational(1, 2).map_err(eng)?))
            }
            "Complex" => {
                let xs = self.exprs(args)?;
                let im = c
                    .mul(vec![xs[1].clone(), c.special(Special::ImaginaryUnit)])
                    .map_err(eng)?;
                e(c.add(vec![xs[0].clone(), im]))
            }
            "List" => Ok(Val::L(
                args.iter()
                    .map(|a| self.eval(a))
                    .collect::<Result<_, _>>()?,
            )),
            "And" => {
                for a in args {
                    if !self.truth(a)? {
                        return Ok(Val::B(false));
                    }
                }
                Ok(Val::B(true))
            }
            "Or" => {
                for a in args {
                    if self.truth(a)? {
                        return Ok(Val::B(true));
                    }
                }
                Ok(Val::B(false))
            }
            "Not" => Ok(Val::B(!self.truth(&args[0])?)),
            "Condition" => {
                if self.truth(&args[1])? {
                    self.eval(&args[0])
                } else {
                    Err(Fail::NoMatch)
                }
            }
            "With" | "Module" | "Block" => {
                let n = self.locals.len();
                for v in args[0].args() {
                    if v.is("Set") {
                        let name = v.args()[0].sym().unwrap_or_default().to_string();
                        let val = self.eval(&v.args()[1])?;
                        self.locals.push((name, val));
                    } else if let Some(name) = v.sym() {
                        // An uninitialized Module local is a fresh symbol.
                        let d = c.dummy(Some(name), &[], None).map_err(eng)?;
                        self.locals.push((name.to_string(), Val::E(d)));
                    }
                }
                let r = self.eval(&args[1]);
                self.locals.truncate(n);
                r
            }
            "Identity" => self.eval(&args[0]),
            "CompoundExpression" => {
                let mut last = Val::B(true);
                for a in args {
                    last = self.eval(a)?;
                }
                Ok(last)
            }
            "Set" => {
                let name = args[0]
                    .sym()
                    .ok_or_else(|| Fail::Unsupported("Set target".into()))?
                    .to_string();
                let v = self.eval(&args[1])?;
                match self.locals.iter_mut().rev().find(|(n, _)| *n == name) {
                    Some(slot) => slot.1 = v.clone(),
                    None => self.locals.push((name, v.clone())),
                }
                Ok(v)
            }
            "Sum" => {
                // Finite unit-step iteration also permits rational endpoints.
                // Rubi's even/odd polynomial split uses bounds such as n/2.
                if args.len() != 2 || !args[1].is("List") || args[1].args().len() != 3 {
                    return Err(Fail::Unsupported("Sum iterator shape".into()));
                }
                let spec = &args[1];
                let name = spec.args()[0]
                    .sym()
                    .ok_or_else(|| Fail::Unsupported("Sum iterator symbol".into()))?
                    .to_owned();
                let lo = rat_of(&self.expr(&spec.args()[1])?);
                let hi = rat_of(&self.expr(&spec.args()[2])?);
                let (Some(lo), Some(hi)) = (lo, hi) else {
                    return Err(Fail::Unsupported("symbolic Sum bounds".into()));
                };
                if hi < lo {
                    return e(Ok(c.integer(0)));
                }
                let count = ((hi - &lo).floor().to_integer() + BigInt::one())
                    .to_usize()
                    .filter(|n| *n <= 4096)
                    .ok_or_else(|| Fail::Unsupported("Sum iteration budget".into()))?;
                let mut terms = Vec::with_capacity(count);
                for i in 0..count {
                    let index = &lo + BigRational::from_integer(BigInt::from(i));
                    self.locals
                        .push((name.clone(), Val::E(rat_expr(c, &index)?)));
                    let term = self.expr(&args[0]);
                    self.locals.pop();
                    terms.push(term?);
                }
                e(c.add(terms))
            }
            "AtomQ" => Ok(Val::B(match self.eval(&args[0])? {
                Val::E(x) => x.args().is_empty(),
                Val::B(_) => true,
                Val::L(_) => false,
            })),
            "SplitProduct" if args[0].sym() == Some("SumBaseQ") => {
                let u = self.expr(&args[1])?;
                let fs: Vec<Expr> = match u.node() {
                    Node::Mul(a) => a.to_vec(),
                    _ => vec![u.clone()],
                };
                let sum_base = |f: &Expr| match f.node() {
                    Node::Add(_) => true,
                    Node::Pow([b, _]) => matches!(b.node(), Node::Add(_)),
                    _ => false,
                };
                let (yes, no): (Vec<Expr>, Vec<Expr>) = fs.into_iter().partition(sum_base);
                if yes.is_empty() {
                    return Ok(Val::B(false));
                }
                Ok(Val::L(vec![
                    Val::E(c.mul(yes).map_err(eng)?),
                    Val::E(c.mul(no).map_err(eng)?),
                ]))
            }
            "If" => {
                if self.truth(&args[0])? {
                    self.eval(&args[1])
                } else if args.len() > 2 {
                    self.eval(&args[2])
                } else {
                    Ok(Val::E(c.integer(0)))
                }
            }
            "Unintegrable" | "CannotIntegrate" => {
                Err(Fail::NoRule(format!("Unintegrable[{}]", args[0])))
            }
            "Star" => {
                let u = self.expr(&args[0])?;
                let v = self.expr(&args[1])?;
                Ok(Val::E(star(c, &u, &v)?))
            }
            _ => self.utility(head, args),
        }
    }

    /// An argument that Rubi looks at in its simplest form.
    fn simplified(&mut self, t: &Term) -> Result<Expr, Fail> {
        let e = self.expr(t)?;
        Ok(crate::radicals::reduced(self.c, &e).unwrap_or(e))
    }

    fn utility(&mut self, head: &str, args: &[Term]) -> Result<Val, Fail> {
        let c = self.c;
        let b = Val::B;
        let ex = Val::E;
        match head {
            "FreeQ" => {
                let x = self.expr(&args[1])?;
                let ok = match self.eval(&args[0])? {
                    Val::L(items) => items
                        .iter()
                        .all(|v| matches!(v, Val::E(e) if free_of(e, &x))),
                    Val::E(e) => free_of(&e, &x),
                    Val::B(_) => true,
                };
                Ok(b(ok))
            }
            "EqQ" | "NeQ" => {
                if args.len() != 2 {
                    return Err(Fail::Unsupported(format!(
                        "{head} expects two arguments, got {}",
                        args.len()
                    )));
                }
                let xs = self.exprs(args)?;
                let difference = c.add(vec![xs[0].clone(), neg(c, &xs[1])?]).map_err(eng)?;
                let z = is_zero(c, &difference)?;
                if !z && head == "NeQ" {
                    crate::assumed::note(&difference);
                }
                Ok(b(z == (head == "EqQ")))
            }
            "GtQ" | "LtQ" | "GeQ" | "LeQ" => {
                let xs = self.exprs(args)?;
                let mut ok = true;
                for w in xs.windows(2) {
                    let (Some(p), Some(q)) = (real(c, &w[0]), real(c, &w[1])) else {
                        let fact = match head {
                            "GtQ" => Fact::ExtendedPositive,
                            "LtQ" => Fact::ExtendedNegative,
                            "GeQ" => Fact::ExtendedNonnegative,
                            _ => Fact::ExtendedNonpositive,
                        };
                        if crate::signs::hold(c, &w[0], &w[1], fact) {
                            continue;
                        }
                        return Ok(b(false));
                    };
                    ok &= match head {
                        "GtQ" => p > q,
                        "LtQ" => p < q,
                        "GeQ" => p >= q,
                        _ => p <= q,
                    };
                }
                Ok(b(ok))
            }
            "IntegerQ" => {
                let v = self.expr(&args[0])?;
                Ok(b(int_of(&v).is_some()))
            }
            "IntegersQ" => {
                let xs = self.exprs(args)?;
                Ok(b(xs.iter().all(|v| int_of(v).is_some())))
            }
            "RationalQ" => {
                let xs = self.exprs(args)?;
                Ok(b(xs.iter().all(|v| rat_of(v).is_some())))
            }
            "FractionQ" => {
                let xs = self.exprs(args)?;
                Ok(b(xs
                    .iter()
                    .all(|v| rat_of(v).is_some_and(|r| !r.is_integer()))))
            }
            "IGtQ" | "ILtQ" | "IGeQ" | "ILeQ" => {
                let xs = self.exprs(args)?;
                let (Some(m), Some(n)) = (int_of(&xs[0]), rat_of(&xs[1])) else {
                    return Ok(b(false));
                };
                let m = BigRational::from_integer(m);
                Ok(b(match head {
                    "IGtQ" => m > n,
                    "ILtQ" => m < n,
                    "IGeQ" => m >= n,
                    _ => m <= n,
                }))
            }
            "PosQ" => {
                let v = self.simplified(&args[0])?;
                Ok(b(pos_q(c, &v)))
            }
            "NegQ" => {
                let v = self.simplified(&args[0])?;
                Ok(b(!is_zero(c, &v)? && !pos_q(c, &v)))
            }
            "SimplerQ" => {
                let xs = self.exprs(args)?;
                Ok(b(simpler_q(c, &xs[0], &xs[1])))
            }
            "SumSimplerQ" => {
                let xs = self.exprs(args)?;
                let (u, v) = (&xs[0], &xs[1]);
                if let (Some(p), Some(q)) = (rat_of(u), rat_of(v)) {
                    // Rubi's exact rational contract (IntegrationUtilityFunctions.m).
                    // In particular -1 + 1 is NOT simpler for recurrence purposes:
                    // accepting it selects formulas with an m+1 zero denominator.
                    return Ok(b(if q.is_zero() {
                        false
                    } else if q.is_positive() {
                        p < BigRational::from_integer((-1).into())
                    } else {
                        p >= -q
                    }));
                }
                let s = c.add(vec![u.clone(), v.clone()]).map_err(eng)?;
                Ok(b(!is_zero(c, v)? && simpler_q(c, &s, u)))
            }
            "LinearQ" => {
                // Rubi explicitly applies PolyQ[#,x,1] to each list item.
                let x = self.expr(&args[1])?;
                let linear = |v: &Val| matches!(v, Val::E(e) if poly_degree(e, &x) == Some(1));
                let value = self.eval(&args[0])?;
                Ok(b(match &value {
                    Val::L(items) => items.iter().all(linear),
                    other => linear(other),
                }))
            }
            "LinearMatchQ" if args.len() == 2 => {
                let x = self.expr(&args[1])?;
                if !matches!(x.node(), Node::Symbol(_)) {
                    return Err(Fail::Unsupported(
                        "LinearMatchQ variable must be a symbol".into(),
                    ));
                }
                fn accepts(v: &Val, x: &Expr) -> bool {
                    match v {
                        Val::L(items) => items.iter().all(|v| accepts(v, x)),
                        Val::E(e) => linear_match_q(e, x),
                        _ => false,
                    }
                }
                Ok(b(accepts(&self.eval(&args[0])?, &x)))
            }
            "PolynomialDivide" if matches!(args.len(), 3 | 4) => {
                let xs = self.exprs(args)?;
                let x = xs.last().unwrap();
                if !matches!(x.node(), Node::Symbol(_)) {
                    return Err(Fail::Unsupported(
                        "PolynomialDivide variable must be a symbol".into(),
                    ));
                }
                let (u, v) = if xs.len() == 4 {
                    if matches!(xs[2].node(), Node::Symbol(_))
                        && xs[2] != *x
                        && (!free_of(&xs[0], x) || !free_of(&xs[1], x))
                    {
                        return Err(Fail::Unsupported(
                            "PolynomialDivide substitution variable capture".into(),
                        ));
                    }
                    (
                        substitute_power_generator(c, &xs[2], &xs[0], x)?,
                        substitute_power_generator(c, &xs[2], &xs[1], x)?,
                    )
                } else {
                    (xs[0].clone(), xs[1].clone())
                };
                let result = polynomial_divide(c, &u, &v, x)?;
                Ok(ex(if xs.len() == 4 {
                    subst(c, &result, x, &xs[2])?
                } else {
                    result
                }))
            }
            "PolynomialQuotient" | "PolynomialRemainder" if args.len() == 3 => {
                let xs = self.exprs(args)?;
                if head == "PolynomialRemainder"
                    && let Some(remainder) =
                        crate::polynomial::simple_remainder(c, &xs[0], &xs[1], &xs[2])?
                {
                    return Ok(ex(remainder));
                }
                let generators = std::slice::from_ref(&xs[2]);
                // Clear parameter-only denominators before coefficient-domain
                // inference. Together does not cancel or guess identities.
                // For u=U/a, v=V/b (a,b free of x), Q=(b/a) quo(U,V)
                // and R=rem(U,V)/a, exactly over the coefficient field.
                let clear = |u: &Expr| -> Result<(Expr, Expr), Fail> {
                    if poly_degree(u, &xs[2]).is_none() {
                        return Ok((u.clone(), c.integer(1)));
                    }
                    let together = c.together(u).map_err(eng)?;
                    let (n, d) = c.numer_denom(&together).map_err(eng)?;
                    if !free_of(&d, &xs[2]) {
                        return Err(Fail::Unsupported(
                            "polynomial coefficient denominator depends on variable".into(),
                        ));
                    }
                    Ok((n, d))
                };
                let (dividend, dividend_scale) = clear(&xs[0])?;
                let (divisor, divisor_scale) = clear(&xs[1])?;
                let denominator = c.poly_new(&divisor, generators, None).map_err(eng)?;
                let Ok(numerator) = c.poly_new(&dividend, generators, None) else {
                    return Ok(ex(rational_polynomial_division(
                        c,
                        &xs[0],
                        &xs[1],
                        &xs[2],
                        head == "PolynomialQuotient",
                    )?));
                };
                let result = if head == "PolynomialQuotient" {
                    c.poly_quo(&numerator, &denominator)
                } else {
                    c.poly_rem(&numerator, &denominator)
                }
                .map_err(eng)?;
                let result = c.poly_as_expr(&result);
                let result = if head == "PolynomialQuotient" {
                    c.mul(vec![result, divisor_scale]).map_err(eng)?
                } else {
                    result
                };
                Ok(ex(c.div(&result, &dividend_scale).map_err(eng)?))
            }
            "PolyQ" => {
                let xs = self.exprs(args)?;
                let d = rubi_poly_degree(c, &xs[0], &xs[1])?;
                Ok(b(match xs.get(2) {
                    None => d.is_some(),
                    Some(n) => {
                        !xs[0].is_zero()
                            && d.is_some()
                            && d.map(BigInt::from) == int_of(n)
                            && (matches!(xs[1].node(), Node::Symbol(_))
                                || !coefficient(c, &xs[0], &xs[1], d.unwrap_or(0))?.is_zero())
                    }
                }))
            }
            "MonomialQ" => {
                let xs = self.exprs(args)?;
                Ok(b(monomial_q(&xs[0], &xs[1])))
            }
            "QuadraticQ" if args.len() == 2 => {
                fn check(c: &Context, u: &Val, x: &Expr) -> Result<bool, Fail> {
                    match u {
                        Val::L(items) => {
                            for item in items {
                                if !check(c, item, x)? {
                                    return Ok(false);
                                }
                            }
                            Ok(true)
                        }
                        Val::E(u) => {
                            let u = c.expand(u).map_err(eng)?;
                            Ok(poly_degree(&u, x) == Some(2)
                                && !(coefficient(c, &u, x, 0)?.is_zero()
                                    && coefficient(c, &u, x, 1)?.is_zero()))
                        }
                        Val::B(_) => Ok(false),
                    }
                }
                let value = self.eval(&args[0])?;
                let x = self.expr(&args[1])?;
                if !matches!(x.node(), Node::Symbol(_)) {
                    return Err(Fail::Unsupported("QuadraticQ variable".into()));
                }
                Ok(b(check(c, &value, &x)?))
            }
            "BinomialQ" if (2..=3).contains(&args.len()) => {
                let value = self.eval(&args[0])?;
                let x = self.expr(&args[1])?;
                let degree = args.get(2).map(|t| self.expr(t)).transpose()?;
                fn all(
                    c: &Context,
                    value: &Val,
                    x: &Expr,
                    degree: Option<&Expr>,
                ) -> Result<bool, Fail> {
                    match value {
                        Val::L(items) => {
                            for item in items {
                                if !all(c, item, x, degree)? {
                                    return Ok(false);
                                }
                            }
                            Ok(true)
                        }
                        Val::E(u) => Ok(binomial_parts(c, u, x)?
                            .is_some_and(|p| degree.is_none_or(|n| p[2] == *n))),
                        _ => Ok(false),
                    }
                }
                Ok(b(all(c, &value, &x, degree.as_ref())?))
            }
            "BinomialParts" | "BinomialDegree" if args.len() == 2 => {
                let xs = self.exprs(args)?;
                match binomial_parts(c, &xs[0], &xs[1])? {
                    Some(parts) if head == "BinomialParts" => {
                        Ok(Val::L(parts.into_iter().map(Val::E).collect()))
                    }
                    Some(parts) => Ok(ex(parts[2].clone())),
                    None if head == "BinomialParts" => Ok(b(false)),
                    None => Err(Fail::Unsupported("BinomialDegree of non-binomial".into())),
                }
            }
            "FreeFactors" | "NonfreeFactors" if args.len() == 2 => {
                let xs = self.exprs(args)?;
                let factors = match xs[0].node() {
                    Node::Mul(factors) => factors.as_ref(),
                    _ => std::slice::from_ref(&xs[0]),
                };
                Ok(ex(c
                    .mul(
                        factors
                            .iter()
                            .filter(|factor| free_of(factor, &xs[1]) == (head == "FreeFactors"))
                            .cloned(),
                    )
                    .map_err(eng)?))
            }
            "DerivativeDividesRationalStage" if args.len() == 3 => {
                let xs = self.exprs(args)?;
                match crate::polynomial::derivative_divides(&xs[0], &xs[1], &xs[2]) {
                    Some(quotient) => Ok(ex(rat_expr(c, &quotient)?)),
                    None => Ok(b(false)),
                }
            }
            "RationalFunctionQ" if args.len() == 2 => {
                let value = self.eval(&args[0])?;
                let x = self.expr(&args[1])?;
                fn independent(value: &Val, x: &Expr) -> bool {
                    match value {
                        Val::E(u) => free_of(u, x),
                        Val::L(items) => items.iter().all(|v| independent(v, x)),
                        Val::B(_) => true,
                    }
                }
                Ok(b(match &value {
                    Val::E(u) => rational_in(u, &x),
                    _ => independent(&value, &x),
                }))
            }
            "TrinomialQ" if args.len() == 2 => {
                let value = self.eval(&args[0])?;
                let x = self.expr(&args[1])?;
                fn all(c: &Context, value: &Val, x: &Expr) -> Result<bool, Fail> {
                    match value {
                        Val::L(items) => {
                            for item in items {
                                if !all(c, item, x)? {
                                    return Ok(false);
                                }
                            }
                            Ok(true)
                        }
                        Val::E(u) => trinomial_q(c, u, x),
                        _ => Ok(false),
                    }
                }
                Ok(b(all(c, &value, &x)?))
            }
            "TrinomialParts" | "TrinomialDegree" if args.len() == 2 => {
                let xs = self.exprs(args)?;
                match trinomial_parts(c, &xs[0], &xs[1])? {
                    Some(parts) if head == "TrinomialParts" => {
                        Ok(Val::L(parts.into_iter().map(Val::E).collect()))
                    }
                    Some(parts) => Ok(ex(parts[3].clone())),
                    None if head == "TrinomialParts" => Ok(b(false)),
                    None => Err(Fail::Unsupported("TrinomialDegree of non-trinomial".into())),
                }
            }
            "PolyGCD" if args.len() == 3 => {
                let xs = self.exprs(args)?;
                for u in &xs[..2] {
                    if poly_degree(u, &xs[2]).is_none_or(|d| d > 4096) {
                        return Err(Fail::Unsupported("PolyGCD polynomial/degree budget".into()));
                    }
                }
                let generators = std::slice::from_ref(&xs[2]);
                if crate::polynomial::coprime_linear(c, &xs[0], &xs[1], &xs[2])? {
                    return Ok(ex(c.one()));
                }
                let p = c.poly_new(&xs[0], generators, None).map_err(eng)?;
                let q = c.poly_new(&xs[1], generators, None).map_err(eng)?;
                let gcd = c.poly_gcd2(&p, &q).map_err(eng)?;
                let (_, primitive) = c.poly_primitive(&gcd).map_err(eng)?;
                let result = c.poly_as_expr(&primitive);
                let mut allowed = c.free_symbols(&xs[0]);
                allowed.extend(c.free_symbols(&xs[1]));
                if c.free_symbols(&result).iter().any(|s| !allowed.contains(s)) {
                    return Err(Fail::Unsupported(
                        "PolyGCD introduced coefficient parameters".into(),
                    ));
                }
                Ok(ex(if free_of(&result, &xs[2]) {
                    c.integer(1)
                } else {
                    result
                }))
            }
            "Expon" | "Exponent" => {
                let xs = self.exprs(&args[..2])?;
                if !matches!(xs[1].node(), Node::Symbol(_)) {
                    let terms = power_polynomial_terms(c, &xs[0], &xs[1])?
                        .ok_or_else(|| Fail::Unsupported("Expon of non-polynomial".into()))?;
                    let degrees = terms.iter().filter(|(_, v)| !v.is_zero()).map(|(k, _)| *k);
                    let degree = if args.len() == 3 && args[2].sym() == Some("Min") {
                        degrees.min()
                    } else {
                        degrees.max()
                    }
                    .unwrap_or(0);
                    return Ok(ex(c.integer(degree)));
                }
                if args.len() == 3 && args[2].sym() == Some("Min") {
                    let mut lo = i64::MAX;
                    for k in 0..=poly_degree(&xs[0], &xs[1]).unwrap_or(0) {
                        if !coefficient(c, &xs[0], &xs[1], k)?.is_zero() {
                            lo = k;
                            break;
                        }
                    }
                    return Ok(ex(c.integer(if lo == i64::MAX { 0 } else { lo })));
                }
                let d = poly_degree(&xs[0], &xs[1])
                    .ok_or_else(|| Fail::Unsupported("Expon of non-polynomial".into()))?;
                Ok(ex(c.integer(d)))
            }
            "Coefficient" | "Coeff" => {
                let xs = self.exprs(args)?;
                let n = if let Some(index) = xs.get(2) {
                    int_of(index)
                        .and_then(|n| n.to_i64())
                        .ok_or_else(|| Fail::Unsupported("symbolic Coeff index".into()))?
                } else {
                    1
                };
                Ok(ex(coefficient(c, &xs[0], &xs[1], n)?))
            }
            "IntPart" | "FracPart" => {
                let v = self.expr(&args[0])?;
                let terms: Vec<Expr> = match v.node() {
                    Node::Add(a) => a.to_vec(),
                    _ => vec![v.clone()],
                };
                let mut ip = Vec::new();
                let mut fp = Vec::new();
                for t in terms {
                    if let Some(r) = rat_of(&t) {
                        let i = r.trunc();
                        ip.push(rat_expr(c, &i)?);
                        fp.push(rat_expr(c, &(r - i))?);
                    } else {
                        fp.push(t);
                    }
                }
                let out = if head == "IntPart" { ip } else { fp };
                Ok(ex(c.add(out).map_err(eng)?))
            }
            "Rt" => {
                let radicand = self.simplified(&args[0])?;
                Ok(ex(rt(c, &radicand, &self.expr(&args[1])?)?))
            }
            "RemoveContent" => {
                let xs = self.exprs(args)?;
                Ok(ex(remove_content(c, &xs[0], &xs[1])?))
            }
            "Simp" => {
                let v = self.expr(&args[0])?;
                Ok(ex(if args.len() == 2 {
                    simp_rational_factors(c, &v, &self.expr(&args[1])?, true)?
                } else {
                    v
                }))
            }
            "ExpandToSum" if matches!(args.len(), 2 | 3) => {
                let xs = self.exprs(args)?;
                let (u, x) = (&xs[xs.len() - 2], &xs[xs.len() - 1]);
                let expanded = expand_to_sum(c, u, x)?;
                if xs.len() == 2 {
                    return Ok(ex(expanded));
                }
                let terms = match expanded.node() {
                    Node::Add(terms) => terms.as_ref(),
                    _ => std::slice::from_ref(&expanded),
                };
                let distributed = terms
                    .iter()
                    .map(|term| c.mul(vec![xs[0].clone(), term.clone()]).map_err(eng))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(ex(c.add(distributed).map_err(eng)?))
            }
            "SubstFor" if matches!(args.len(), 3 | 4) => {
                let xs = self.exprs(args)?;
                let offset = xs.len() - 3;
                let result =
                    substitute_power_generator(c, &xs[offset], &xs[offset + 1], &xs[offset + 2])?;
                if offset == 0 {
                    Ok(ex(result))
                } else {
                    Ok(ex(c.mul(vec![xs[0].clone(), result]).map_err(eng)?))
                }
            }
            "InverseFunctionFreeQ" if args.len() == 2 => {
                let xs = self.exprs(args)?;
                Ok(b(crate::inverse::inverse_function_free(&xs[0], &xs[1])?))
            }
            "SimplifyIntegrand" if args.len() == 2 => {
                let xs = self.exprs(args)?;
                Ok(ex(crate::normalize::simplify_integrand(c, &xs[0], &xs[1])?))
            }
            "Simplify" | "FullSimplify" => {
                let v = self.expr(&args[0])?;
                Ok(ex(c.simplify(&v, Default::default()).map_err(eng)?))
            }
            "Together" => {
                let v = self.expr(&args[0])?;
                Ok(ex(c.together(&v).map_err(eng)?))
            }
            "ExpandIntegrand" => {
                let xs = self.exprs(args)?;
                let (u, x) = (&xs[xs.len() - 2], &xs[xs.len() - 1]);
                let u = if xs.len() == 3 {
                    // It is expanded by itself. Partial fractions of the product
                    // would split what the rule keeps together, and a product
                    // of powers of one base would hide the poles.
                    let expanded = match crate::expansion::power_of_fractions(c, u, x)? {
                        Some(sum) => Some(sum),
                        None if rational_in(u, x) => Some(expand_integrand(c, u, x)?),
                        None => None,
                    };
                    if let Some(sum) = expanded
                        && let Node::Add(terms) = sum.node()
                    {
                        let terms = terms
                            .iter()
                            .map(|term| c.mul(vec![xs[0].clone(), term.clone()]).map_err(eng))
                            .collect::<Result<Vec<_>, _>>()?;
                        return Ok(ex(c.add(terms).map_err(eng)?));
                    }
                    c.mul(vec![xs[0].clone(), u.clone()]).map_err(eng)?
                } else {
                    u.clone()
                };
                let expanded = expand_integrand(c, &u, x)?;
                Ok(ex(expanded))
            }
            "Subst" => {
                let xs = self.exprs(args)?;
                Ok(ex(subst(c, &xs[0], &xs[1], &xs[2])?))
            }
            "D" => {
                let xs = self.exprs(args)?;
                Ok(ex(bela_core::diff::diff(&xs[0], &xs[1]).map_err(eng)?))
            }
            "Equal" | "Unequal" | "SameQ" | "UnsameQ" => {
                let xs = self.exprs(args)?;
                let same = if head.ends_with("SameQ") || head == "SameQ" {
                    xs[0] == xs[1]
                } else {
                    let d = c.add(vec![xs[0].clone(), neg(c, &xs[1])?]).map_err(eng)?;
                    is_zero(c, &d)?
                };
                Ok(b(same == (head == "Equal" || head == "SameQ")))
            }
            "Less" | "Greater" | "LessEqual" | "GreaterEqual" => {
                let xs = self.exprs(args)?;
                let mut ok = true;
                for w in xs.windows(2) {
                    let (Some(p), Some(q)) = (real(c, &w[0]), real(c, &w[1])) else {
                        return Err(Fail::Unsupported(format!("{head} of non-numeric")));
                    };
                    ok &= match head {
                        "Less" => p < q,
                        "Greater" => p > q,
                        "LessEqual" => p <= q,
                        _ => p >= q,
                    };
                }
                Ok(b(ok))
            }
            "EvenQ" | "OddQ" => {
                let v = self.expr(&args[0])?;
                Ok(b(int_of(&v).is_some_and(|n| {
                    (n % 2 == BigInt::zero()) == (head == "EvenQ")
                })))
            }
            "SumQ" | "NonsumQ" | "ProductQ" | "PowerQ" => {
                let v = self.expr(&args[0])?;
                Ok(b(match head {
                    "SumQ" => matches!(v.node(), Node::Add(_)),
                    "NonsumQ" => !matches!(v.node(), Node::Add(_)),
                    "ProductQ" => matches!(v.node(), Node::Mul(_)),
                    _ => matches!(v.node(), Node::Pow(_)),
                }))
            }
            "GCD" => {
                let xs = self.exprs(args)?;
                let mut g = BigInt::zero();
                let mut l = BigInt::one();
                for v in &xs {
                    let r = rat_of(v).ok_or_else(|| Fail::Unsupported("symbolic GCD".into()))?;
                    g = num_integer_gcd(&g, r.numer());
                    l = num_integer_lcm(&l, r.denom());
                }
                Ok(ex(rat_expr(c, &BigRational::new(g, l))?))
            }
            "FunctionOfExponentialQ"
            | "FunctionOfExponential"
            | "FunctionOfExponentialFunction"
                if args.len() == 2 =>
            {
                let xs = self.exprs(args)?;
                let coordinate = crate::exponential::analyze(c, &xs[0], &xs[1])?;
                if head == "FunctionOfExponentialQ" {
                    return Ok(b(coordinate.is_some()));
                }
                let coordinate = coordinate.ok_or_else(|| {
                    Fail::Unsupported("unproved common exponential coordinate".into())
                })?;
                Ok(ex(if head == "FunctionOfExponential" {
                    coordinate.basis(c, &xs[1])?
                } else {
                    coordinate.transform(c, &xs[0], &xs[1])?
                }))
            }
            "LinearPairQ" => {
                let xs = self.exprs(args)?;
                let (u, v, x) = (&xs[0], &xs[1], &xs[2]);
                if poly_degree(u, x) != Some(1) || poly_degree(v, x) != Some(1) {
                    return Ok(b(false));
                }
                let (u0, u1) = (coefficient(c, u, x, 0)?, coefficient(c, u, x, 1)?);
                let (v0, v1) = (coefficient(c, v, x, 0)?, coefficient(c, v, x, 1)?);
                if is_zero(c, &u0)? {
                    return Ok(b(false));
                }
                let d = c
                    .add(vec![
                        c.mul(vec![u0, v1]).map_err(eng)?,
                        neg(c, &c.mul(vec![u1, v0]).map_err(eng)?)?,
                    ])
                    .map_err(eng)?;
                Ok(b(is_zero(c, &d)?))
            }
            "NiceSqrtQ" => {
                let u = self.expr(&args[0])?;
                if let Some(r) = rat_of(&u) {
                    return Ok(b(r.is_positive()));
                }
                let r = rt(c, &u, &c.integer(2))?;
                Ok(b(!fractional_power_factor_q(&r)))
            }
            "FractionalPowerFactorQ" => {
                let u = self.expr(&args[0])?;
                Ok(b(fractional_power_factor_q(&u)))
            }
            "Denominator" | "Numerator" | "Numer" | "Denom" => {
                let v = self.expr(&args[0])?;
                let (n, d) = num_den(c, &v)?;
                Ok(ex(if head.starts_with("Numer") { n } else { d }))
            }
            "Min" | "Max" => {
                let xs = self.exprs(args)?;
                let mut best = xs[0].clone();
                for v in &xs[1..] {
                    let (Some(p), Some(q)) = (real(c, v), real(c, &best)) else {
                        return Err(Fail::Unsupported("symbolic Min".into()));
                    };
                    if (head == "Min") == (p < q) {
                        best = v.clone();
                    }
                }
                Ok(ex(best))
            }
            "MatchQ" => {
                let e = self.expr(&args[0])?;
                let (pt, cond) = crate::split_condition(&args[1]);
                let (rubi, names, binds, depth) = (self.rubi, self.names, self.binds, self.depth);
                let locals = self.locals.clone();
                let lit = |t: &Term| {
                    let mut ev = Ev {
                        rubi,
                        c,
                        names,
                        binds,
                        locals: locals.clone(),
                        depth,
                    };
                    ev.expr(t)
                };
                let mut vars = bela_language::pattern::Vars::default();
                let pat = bela_language::pattern::compile(
                    &bela_language::pattern::normalize(pt.clone()),
                    &mut vars,
                    None,
                    c,
                    &lit,
                )?;
                let m = Matcher::new(c);
                let mut b2: Binds = vec![None; vars.names.len()];
                let found = m.mat(&pat, &e, &mut b2, &mut |b2: &mut Binds| {
                    let Some(cond) = &cond else { return Ok(true) };
                    let mut l = locals.clone();
                    for (n, v) in vars.names.iter().zip(b2.iter()) {
                        if let Some(v) = v {
                            l.push((n.clone(), Val::E(v.clone())));
                        }
                    }
                    let mut ev = Ev {
                        rubi,
                        c,
                        names,
                        binds,
                        locals: l,
                        depth,
                    };
                    ev.truth(cond)
                })?;
                Ok(b(found))
            }
            "Hypergeometric2F1" => {
                let xs = self.exprs(args)?;
                // Equal parameters stay: a series may end by one of them.
                Ok(ex(c
                    .hyper_new(&xs[..2], &xs[2..3], &xs[3], false)
                    .map_err(eng)?))
            }
            "ArcTan" if args.len() == 2 => {
                let xs = self.exprs(args)?;
                Ok(ex(c
                    .func(Func::Atan2, &[xs[1].clone(), xs[0].clone()])
                    .map_err(eng)?))
            }
            "Gamma" | "PolyGamma" | "ProductLog"
                if matches!(
                    (head, args.len()),
                    ("Gamma", 2 | 3) | ("PolyGamma", 1) | ("ProductLog", 2)
                ) =>
            {
                let xs = self.exprs(args)?;
                Ok(ex(crate::special::native_call(c, head, &xs)?))
            }
            _ => {
                if let Some(value) = crate::utilities::apply(self, head, args)? {
                    return Ok(value);
                }
                if let Some(f) = func_of(head) {
                    let xs = self.exprs(args)?;
                    return Ok(ex(c.func(f, &xs).map_err(eng)?));
                }
                if let Some(defs) = self.rubi.helpers.get(head) {
                    let xs = self.exprs(args)?;
                    for h in defs {
                        if let Some(v) = self.rubi.apply_helper(c, h, &xs, self.depth)? {
                            return Ok(v);
                        }
                    }
                    return Err(Fail::Unsupported(format!("{head}: no definition matched")));
                }
                Err(Fail::Unsupported(head.to_string()))
            }
        }
    }
}

pub use bela_language::functions::number;

pub fn neg(c: &Context, e: &Expr) -> Result<Expr, Fail> {
    c.mul(vec![c.integer(-1), e.clone()]).map_err(eng)
}

/// Rubi's `Star[u, v]`: `u*v` with `u` distributed over the terms of `v`.
pub fn star(c: &Context, u: &Expr, v: &Expr) -> Result<Expr, Fail> {
    if let Node::Add(ts) = v.node() {
        let parts = ts
            .iter()
            .map(|t| c.mul(vec![u.clone(), t.clone()]))
            .collect::<bela_core::Result<Vec<_>>>()
            .map_err(eng)?;
        return c.add(parts).map_err(eng);
    }
    c.mul(vec![u.clone(), v.clone()]).map_err(eng)
}

pub fn free_of(e: &Expr, x: &Expr) -> bool {
    if e == x {
        return false;
    }
    e.args().iter().all(|a| free_of(a, x))
}

pub fn rat_of(e: &Expr) -> Option<BigRational> {
    match e.node() {
        Node::Number(n) if n.is_exact() => n.to_big_rational(),
        _ => None,
    }
}

pub fn int_of(e: &Expr) -> Option<BigInt> {
    rat_of(e).filter(|r| r.is_integer()).map(|r| r.to_integer())
}

pub fn rat_expr(c: &Context, r: &BigRational) -> Result<Expr, Fail> {
    c.rational(
        bela_core::Integer::from(r.numer().clone()),
        bela_core::Integer::from(r.denom().clone()),
    )
    .map_err(eng)
}

/// Rubi's `EqQ[u, 0]` is `PossibleZeroQ`: here, zero after expansion or
/// after cancelling to a common denominator.
pub fn is_zero(c: &Context, e: &Expr) -> Result<bool, Fail> {
    if e.is_zero() {
        return Ok(true);
    }
    if e.is_number() {
        return Ok(false);
    }
    crate::identity::is_zero(e, || {
        // A counterexample can only disprove an identity. Zeros, poles, and
        // undecided values retain the exact proof.
        if crate::identity::rational_counterexample(e)
            || crate::identity::enclosed_counterexample(c, e)
        {
            return Ok(false);
        }
        crate::identity::within_work(|| vanishes(c, e))?
    })
}

/// The exact proof behind [`is_zero`].
fn vanishes(c: &Context, e: &Expr) -> Result<bool, Fail> {
    let x = c.expand(e).map_err(eng)?;
    if x.is_zero() {
        return Ok(true);
    }
    let t = c.cancel(&c.together(&x).map_err(eng)?, &[]).map_err(eng)?;
    if t.is_zero() {
        return Ok(true);
    }
    // Positive parameter samples cannot establish an identity: sqrt(d^2)
    // agrees with d there but not for negative or complex d. Unproved
    // symbolic identities must not admit branch-changing source rewrites.
    // The same applies to tiny nonzero constants: numerical closeness to
    // zero is not an equality proof. Leave unproved radical identities as
    // explicit coverage gaps instead of admitting a source specialization.
    Ok(false)
}

/// A constant's numeric value as (re, im).
pub fn numeric(c: &Context, e: &Expr) -> Option<(f64, f64)> {
    let v = c.evalf(e, 20, &Default::default()).ok()?;
    let i = c.special(Special::ImaginaryUnit);
    let parts: Vec<Expr> = match v.node() {
        Node::Add(a) => a.to_vec(),
        _ => vec![v.clone()],
    };
    let (mut re, mut im) = (0.0, 0.0);
    for p in parts {
        match p.node() {
            Node::Number(n) => re += n.to_f64(),
            Node::Special(Special::ImaginaryUnit) => im += 1.0,
            Node::Mul(a) if a.len() == 2 && a[1] == i => match a[0].node() {
                Node::Number(n) => im += n.to_f64(),
                _ => return None,
            },
            _ => return None,
        }
    }
    Some((re, im))
}

/// The value of a real constant, for Rubi's `GtQ` family: explicit
/// numbers, or constants that evaluate to real numbers. Symbolic
/// expressions are not known to be positive (Rubi asks `Refine`, which
/// without assumptions is undecided for them too).
pub fn real(c: &Context, e: &Expr) -> Option<f64> {
    if let Some(r) = rat_of(e) {
        return r.to_f64();
    }
    if !c.free_symbols(e).is_empty() {
        // Rubi's GtQ asks N[Together[u]]: a symbolic expression that
        // cancels to a number counts as that number.
        let t = c.cancel(&c.together(e).ok()?, &[]).ok()?;
        if t != *e && c.free_symbols(&t).is_empty() {
            return real(c, &t);
        }
        return None;
    }
    let (re, im) = numeric(c, e)?;
    (im.abs() < 1e-14 * (1.0 + re.abs())).then_some(re)
}

/// Rubi's `PosQ`: whether `u` has a positive form.
pub fn pos_q(c: &Context, u: &Expr) -> bool {
    if let Some(v) = real(c, u) {
        return v > 0.0;
    }
    if c.free_symbols(u).is_empty()
        && let Some((re, im)) = numeric(c, u)
    {
        return if re.abs() < 1e-14 { im > 0.0 } else { re > 0.0 };
    }
    match u.node() {
        Node::Mul(fs) => {
            let first = pos_q(c, &fs[0]);
            let rest = if fs.len() == 2 {
                fs[1].clone()
            } else {
                match c.mul(fs[1..].to_vec()) {
                    Ok(r) => r,
                    Err(_) => return true,
                }
            };
            if first {
                pos_q(c, &rest)
            } else {
                !pos_q(c, &rest)
            }
        }
        Node::Pow([b, e]) => match int_of(e) {
            Some(n) => n.clone() % 2 == BigInt::zero() || pos_q(c, b),
            None => true,
        },
        // Mathematica orders a sum's terms canonically and Rubi inspects the
        // first; SymPy's order differs, so use the term with the largest
        // numeric content as the proxy (see the design note).
        Node::Add(ts) => pos_q(c, &ts[ts.len() - 1]),
        _ => true,
    }
}

fn leaf_count(e: &Expr) -> usize {
    1 + e.args().iter().map(leaf_count).sum::<usize>()
}

/// Rubi's `SimplerQ[u, v]`.
pub fn simpler_q(c: &Context, u: &Expr, v: &Expr) -> bool {
    let (ru, rv) = (rat_of(u), rat_of(v));
    match (&ru, &rv) {
        (Some(p), Some(q)) if p.is_integer() && q.is_integer() => {
            if p == q {
                false
            } else if *p == -q.clone() {
                q.is_negative()
            } else {
                p.abs() < q.abs()
            }
        }
        (Some(p), _) if p.is_integer() => true,
        (_, Some(q)) if q.is_integer() => false,
        (Some(p), Some(q)) => {
            if p.denom() == q.denom() {
                simpler_q(
                    c,
                    &c.integer(bela_core::Integer::from(p.numer().clone())),
                    &c.integer(bela_core::Integer::from(q.numer().clone())),
                )
            } else {
                p.denom() < q.denom()
            }
        }
        (Some(_), None) => true,
        (None, Some(_)) => false,
        _ => {
            // Rubi compares sums term by term and falls back on leaf count.
            if let (Node::Add(a), Node::Add(b)) = (u.node(), v.node())
                && a.len() == b.len()
                && a.len() == 2
            {
                // a + b x vs c + d x: compare constant terms, then slopes.
                if a[0] != b[0] {
                    return simpler_q(c, &a[0], &b[0]);
                }
                return simpler_q(c, &a[1], &b[1]);
            }
            let (lu, lv) = (leaf_count(u), leaf_count(v));
            if lu != lv {
                lu < lv
            } else {
                u.to_string() < v.to_string()
            }
        }
    }
}

/// Degree of `u` as a polynomial in `x`, or `None`.
pub fn poly_degree(u: &Expr, x: &Expr) -> Option<i64> {
    if free_of(u, x) {
        return Some(0);
    }
    if u == x {
        return Some(1);
    }
    match u.node() {
        Node::Add(ts) => ts
            .iter()
            .map(|t| poly_degree(t, x))
            .try_fold(0, |m, d| d.map(|d| m.max(d))),
        Node::Mul(fs) => fs
            .iter()
            .map(|f| poly_degree(f, x))
            .try_fold(0, |m, d| d.map(|d| m + d)),
        Node::Pow([b, e]) => {
            let n = int_of(e)?.to_i64()?;
            if n < 0 {
                return None;
            }
            Some(poly_degree(b, x)? * n)
        }
        _ => None,
    }
}

/// Rational dividend and polynomial divisor, with coprime denominator.
/// R = numerator * denominator^(-1) mod divisor; Q = (dividend-R)/divisor.
/// PolynomialQuotient explicitly supports rational functions in Wolfram's
/// public specification. A noninvertible denominator remains unsupported.
fn rational_polynomial_division(
    c: &Context,
    u: &Expr,
    divisor: &Expr,
    x: &Expr,
    quotient: bool,
) -> Result<Expr, Fail> {
    let reduced = c.cancel(u, &[]).map_err(eng)?;
    let (numerator, denominator) = c.numer_denom(&reduced).map_err(eng)?;
    let generators = std::slice::from_ref(x);
    let numerator = c.poly_new(&numerator, generators, None).map_err(eng)?;
    let denominator = c.poly_new(&denominator, generators, None).map_err(eng)?;
    let modulus = c.poly_new(divisor, generators, None).map_err(eng)?;
    let inverse = c.poly_invert(&denominator, &modulus).map_err(|_| {
        Fail::Unsupported("rational polynomial division requires coprime denominator".into())
    })?;
    let product = c.poly_mul2(&numerator, &inverse).map_err(eng)?;
    let remainder = c.poly_as_expr(&c.poly_rem(&product, &modulus).map_err(eng)?);
    if !quotient {
        return Ok(remainder);
    }
    let difference = c.add(vec![reduced, neg(c, &remainder)?]).map_err(eng)?;
    c.cancel(&c.div(&difference, divisor).map_err(eng)?, &[])
        .map_err(eng)
}

/// Rubi's PolyQ also accepts powers of a symbol. Independence of the
/// *whole* generator is insufficient: x is not a coefficient in x^2.
fn rubi_poly_degree(c: &Context, u: &Expr, x: &Expr) -> Result<Option<i64>, Fail> {
    if matches!(x.node(), Node::Symbol(_)) {
        return Ok(poly_degree(u, x));
    }
    Ok(power_polynomial_terms(c, u, x)?.map(|terms| {
        terms
            .iter()
            .filter(|(_, v)| !v.is_zero())
            .map(|(k, _)| *k)
            .max()
            .unwrap_or(0)
    }))
}

/// Expand in the underlying symbol, then require every exponent to lie on
/// the nonnegative integer lattice of the generator. Coefficients must be
/// free of the underlying symbol, not merely of its power.
fn power_polynomial_terms(
    c: &Context,
    u: &Expr,
    generator: &Expr,
) -> Result<Option<Vec<(i64, Expr)>>, Fail> {
    let Node::Pow([base, power]) = generator.node() else {
        return Ok(None);
    };
    if !matches!(base.node(), Node::Symbol(_)) {
        return Ok(None);
    }
    let Some(power) = rat_of(power).filter(|p| !p.is_zero()) else {
        return Err(Fail::Unsupported("symbolic PolyQ power generator".into()));
    };
    if free_of(u, base) {
        return Ok(Some(vec![(0, u.clone())]));
    }
    // Refuse expensive dense expansion explicitly, rather than guessing a
    // predicate result. The Int driver's case deadline remains the outer cap.
    if poly_degree(u, base).is_some_and(|d| d > 4096) {
        return Err(Fail::Unsupported(
            "PolyQ power expansion degree budget".into(),
        ));
    }
    let expanded = c.expand(u).map_err(eng)?;
    let terms: &[Expr] = match expanded.node() {
        Node::Add(ts) => ts,
        _ => std::slice::from_ref(&expanded),
    };
    let mut coefficients = std::collections::BTreeMap::<i64, Vec<Expr>>::new();
    for term in terms {
        let factors: &[Expr] = match term.node() {
            Node::Mul(fs) => fs,
            _ => std::slice::from_ref(term),
        };
        let mut exponent = BigRational::zero();
        let mut coefficient = Vec::new();
        for f in factors {
            if f == base {
                exponent += BigRational::one();
            } else if let Node::Pow([b, e]) = f.node()
                && b == base
            {
                let Some(e) = rat_of(e) else { return Ok(None) };
                exponent += e;
            } else if free_of(f, base) {
                coefficient.push(f.clone());
            } else {
                return Ok(None);
            }
        }
        let degree = exponent / &power;
        if !degree.is_integer() || degree.is_negative() {
            return Ok(None);
        }
        let Some(degree) = degree.to_integer().to_i64() else {
            return Err(Fail::Unsupported("PolyQ power degree overflow".into()));
        };
        coefficients
            .entry(degree)
            .or_default()
            .push(c.mul(coefficient).map_err(eng)?);
    }
    coefficients
        .into_iter()
        .map(|(k, vs)| Ok((k, c.add(vs).map_err(eng)?)))
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

/// Audited rational subset of SimpHelp: normalize polynomial rational
/// factors recursively, without combining fractional powers or trig branches.
fn simp_rational_factors(
    c: &Context,
    u: &Expr,
    x: &Expr,
    cancel_products: bool,
) -> Result<Expr, Fail> {
    let u = match u.node() {
        Node::Add(terms) => c
            .add(
                terms
                    .iter()
                    .map(|t| simp_rational_factors(c, t, x, cancel_products))
                    .collect::<Result<Vec<_>, _>>()?,
            )
            .map_err(eng)?,
        Node::Mul(factors) => c
            .mul(
                factors
                    .iter()
                    .map(|t| simp_rational_factors(c, t, x, cancel_products))
                    .collect::<Result<Vec<_>, _>>()?,
            )
            .map_err(eng)?,
        _ => u.clone(),
    };
    // ExpandIntegrand intentionally expands powers of rational sums (e.g.
    // parity decompositions). Cancelling a whole product/power here would
    // undo that source transformation before it can be distributed.
    if !cancel_products && !matches!(u.node(), Node::Add(_)) {
        return Ok(u);
    }
    // Leave polynomial nodes and high-order poles to their dedicated paths;
    // generic cancellation can be vastly more expensive than pole division.
    if poly_degree(&u, x).is_some() {
        return Ok(u);
    }
    let (numerator, denominator) = c.numer_denom(&u).map_err(eng)?;
    if [numerator, denominator]
        .iter()
        .all(|e| poly_degree(e, x).is_some_and(|degree| degree <= 8))
    {
        c.cancel(&u, std::slice::from_ref(x)).map_err(eng)
    } else {
        Ok(u)
    }
}

/// Polynomial subset of Rubi's quotient-plus-remainder decomposition.
/// Core canonical coefficients perform the source's Together/Simp grouping;
/// keep the quotient separate so subsequent Int rules can split the sum.
fn polynomial_divide(c: &Context, u: &Expr, v: &Expr, x: &Expr) -> Result<Expr, Fail> {
    for e in [u, v] {
        if poly_degree(e, x).is_none_or(|degree| degree > 4096) {
            return Err(Fail::Unsupported(
                "PolynomialDivide polynomial/degree budget".into(),
            ));
        }
    }
    let generators = std::slice::from_ref(x);
    let numerator = c.poly_new(u, generators, None).map_err(eng)?;
    let denominator = c.poly_new(v, generators, None).map_err(eng)?;
    let quotient = c.poly_quo(&numerator, &denominator).map_err(eng)?;
    let remainder = c.poly_rem(&numerator, &denominator).map_err(eng)?;
    let remainder = c
        .div(&c.poly_as_expr(&remainder), &expand_to_sum(c, v, x)?)
        .map_err(eng)?;
    c.add(vec![c.poly_as_expr(&quotient), remainder])
        .map_err(eng)
}

/// Rubi's monomial-sum normalization, grouping polynomial coefficients in x.
fn expand_to_sum(c: &Context, u: &Expr, x: &Expr) -> Result<Expr, Fail> {
    if poly_degree(u, x).is_some_and(|degree| degree > 4096) {
        return Err(Fail::Unsupported("ExpandToSum degree budget".into()));
    }
    if let Ok(polynomial) = c.poly_new(u, std::slice::from_ref(x), None) {
        return Ok(c.poly_as_expr(&polynomial));
    }
    // The source falls back to Expand for expressions outside its recognized
    // polynomial/binomial classes. Core expansion preserves fractional powers.
    c.expand(u).map_err(eng)
}

/// Audited polynomial subset of SubstFor; never discard off-lattice terms.
fn substitute_power_generator(c: &Context, v: &Expr, u: &Expr, x: &Expr) -> Result<Expr, Fail> {
    if matches!(v.node(), Node::Symbol(_)) {
        return subst(c, u, v, x);
    }
    if !matches!(v.node(), Node::Pow([base, _]) if base == x) {
        return crate::utilities::in_terms_of(c, v, u, x, x, false)?
            .ok_or_else(|| Fail::Unsupported("SubstFor of another function".into()));
    }
    let terms = power_polynomial_terms(c, u, v)?
        .ok_or_else(|| Fail::Unsupported("SubstFor non-polynomial power generator".into()))?;
    let terms = terms
        .into_iter()
        .map(|(degree, coefficient)| {
            let power = c.pow(x, &c.integer(degree)).map_err(eng)?;
            c.mul(vec![coefficient, power]).map_err(eng)
        })
        .collect::<Result<Vec<_>, _>>()?;
    c.add(terms).map_err(eng)
}

/// Structural a_. + b_.*x, not polynomiality after expansion.
fn linear_match_q(u: &Expr, x: &Expr) -> bool {
    let terms: &[Expr] = match u.node() {
        Node::Add(terms) => terms,
        _ => std::slice::from_ref(u),
    };
    let mut slope = false;
    for term in terms {
        if free_of(term, x) {
            continue;
        }
        if slope {
            return false;
        }
        slope = match term.node() {
            Node::Mul(factors) => {
                factors.iter().filter(|f| *f == x).count() == 1
                    && factors.iter().all(|f| f == x || free_of(f, x))
            }
            _ => term == x,
        };
        if !slope {
            return false;
        }
    }
    slope
}

fn monomial_q(u: &Expr, x: &Expr) -> bool {
    let f = |e: &Expr| -> bool {
        match e.node() {
            Node::Pow([b, ex]) => b == x && free_of(ex, x),
            _ => e == x,
        }
    };
    match u.node() {
        Node::Mul(fs) => fs.iter().filter(|g| !free_of(g, x)).count() == 1 && fs.iter().any(&f),
        _ => f(u),
    }
}

/// Rubi's BinomialParts: a + b*x^n, including monomials, negative or
/// parameter exponents, products and cancellations that expand to that form.
/// Coefficients and exponents must be independent of x. Constants alone and
/// two distinct nonconstant powers are not binomials.
pub(crate) fn power_sum_parts(
    c: &Context,
    u: &Expr,
    x: &Expr,
) -> Result<Option<Vec<(Expr, Expr)>>, Fail> {
    if free_of(u, x) {
        return Ok(Some(vec![(c.integer(0), u.clone())]));
    }
    fn bounded(u: &Expr, x: &Expr) -> bool {
        if free_of(u, x) {
            return true;
        }
        if let Node::Pow([base, exponent]) = u.node()
            && base != x
            && int_of(exponent).is_some_and(|n| n.abs() > BigInt::from(64))
        {
            return false;
        }
        u.args().iter().all(|a| bounded(a, x))
    }
    if !bounded(u, x) {
        return Err(Fail::Unsupported("BinomialParts expansion budget".into()));
    }
    let expanded = c.expand(u).map_err(eng)?;
    let terms = match expanded.node() {
        Node::Add(terms) => terms.as_ref(),
        _ => std::slice::from_ref(&expanded),
    };
    let mut constant = Vec::new();
    let mut powers: Vec<(Expr, Expr)> = Vec::new();
    for term in terms {
        let factors = match term.node() {
            Node::Mul(factors) => factors.as_ref(),
            _ => std::slice::from_ref(term),
        };
        let mut coefficients = Vec::new();
        let mut exponents = Vec::new();
        for factor in factors {
            if free_of(factor, x) {
                coefficients.push(factor.clone());
            } else if factor == x {
                exponents.push(c.integer(1));
            } else if let Node::Pow([base, exponent]) = factor.node()
                && base == x
                && free_of(exponent, x)
            {
                exponents.push(exponent.clone());
            } else {
                return Ok(None);
            }
        }
        let coefficient = c.mul(coefficients).map_err(eng)?;
        let exponent = c.expand(&c.add(exponents).map_err(eng)?).map_err(eng)?;
        if is_zero(c, &exponent)? {
            constant.push(coefficient);
            continue;
        }
        let mut same = None;
        for (i, (existing, _)) in powers.iter().enumerate() {
            if is_zero(c, &c.sub(existing, &exponent).map_err(eng)?)? {
                same = Some(i);
                break;
            }
        }
        if let Some(i) = same {
            powers[i].1 = c.add(vec![powers[i].1.clone(), coefficient]).map_err(eng)?;
        } else {
            powers.push((exponent, coefficient));
        }
    }
    let mut nonzero = Vec::new();
    for (degree, coefficient) in powers {
        if !is_zero(c, &coefficient)? {
            nonzero.push((degree, coefficient));
        }
    }
    let constant = c.add(constant).map_err(eng)?;
    if !is_zero(c, &constant)? {
        nonzero.push((c.integer(0), constant));
    }
    Ok(Some(nonzero))
}

pub(crate) fn binomial_parts(c: &Context, u: &Expr, x: &Expr) -> Result<Option<[Expr; 3]>, Fail> {
    let Some(terms) = power_sum_parts(c, u, x)? else {
        return Ok(None);
    };
    let mut constant = c.integer(0);
    let mut powers = Vec::new();
    for (degree, coefficient) in terms {
        if degree.is_zero() {
            constant = coefficient;
        } else {
            powers.push((degree, coefficient));
        }
    }
    if powers.len() != 1 {
        return Ok(None);
    }
    let (degree, coefficient) = powers.pop().unwrap();
    Ok(Some([constant, coefficient, degree]))
}

fn trinomial_parts(c: &Context, u: &Expr, x: &Expr) -> Result<Option<[Expr; 4]>, Fail> {
    let Some(terms) = power_sum_parts(c, u, x)? else {
        return Ok(None);
    };
    let mut constant = c.integer(0);
    let mut powers = Vec::new();
    for (degree, coefficient) in terms {
        if degree.is_zero() {
            constant = coefficient;
        } else {
            powers.push((degree, coefficient));
        }
    }
    if powers.len() != 2 {
        return Ok(None);
    }
    for i in 0..2 {
        let j = 1 - i;
        if is_zero(
            c,
            &c.sub(
                &powers[j].0,
                &c.mul(vec![c.integer(2), powers[i].0.clone()])
                    .map_err(eng)?,
            )
            .map_err(eng)?,
        )? {
            return Ok(Some([
                constant,
                powers[i].1.clone(),
                powers[j].1.clone(),
                powers[i].0.clone(),
            ]));
        }
    }
    Ok(None)
}

fn trinomial_q(c: &Context, u: &Expr, x: &Expr) -> Result<bool, Fail> {
    if poly_degree(u, x) == Some(2) || trinomial_parts(c, u, x)?.is_none() {
        return Ok(false);
    }
    if let Node::Pow([base, exponent]) = u.node()
        && *exponent == c.integer(2)
        && binomial_parts(c, base, x)?.is_some()
    {
        return Ok(false);
    }
    Ok(true)
}

/// Coefficient of `x^n` in the expansion of `u`.
pub fn coefficient(c: &Context, u: &Expr, x: &Expr, n: i64) -> Result<Expr, Fail> {
    if !matches!(x.node(), Node::Symbol(_)) {
        let terms = power_polynomial_terms(c, u, x)?
            .ok_or_else(|| Fail::Unsupported("Coeff of non-polynomial power generator".into()))?;
        return c
            .add(terms.into_iter().filter(|(k, _)| *k == n).map(|(_, v)| v))
            .map_err(eng);
    }
    let u = c.expand(u).map_err(eng)?;
    let terms: Vec<Expr> = match u.node() {
        Node::Add(a) => a.to_vec(),
        _ => vec![u.clone()],
    };
    let mut out = Vec::new();
    for t in terms {
        let fs: Vec<Expr> = match t.node() {
            Node::Mul(a) => a.to_vec(),
            _ => vec![t.clone()],
        };
        let mut deg = 0i64;
        let mut rest = Vec::new();
        for f in fs {
            if f == *x {
                deg += 1;
            } else if let Node::Pow([b, e]) = f.node()
                && b == x
                && let Some(k) = int_of(e).and_then(|k| k.to_i64())
            {
                deg += k;
            } else {
                rest.push(f);
            }
        }
        if deg == n {
            out.push(c.mul(rest).map_err(eng)?);
        }
    }
    c.add(out).map_err(eng)
}

/// Rubi's `Rt[u, n]`: the principal `n`th root, written without `(-1)^(1/n)`
/// for negative numbers and odd `n`.
pub(crate) fn rt(c: &Context, u: &Expr, n: &Expr) -> Result<Expr, Fail> {
    let inv = c.pow(n, &c.integer(-1)).map_err(eng)?;
    if let (Some(r), Some(k)) = (rat_of(u), int_of(n))
        && r.is_negative()
        && k.clone() % 2 == BigInt::one()
    {
        let p = c.pow(&neg(c, u)?, &inv).map_err(eng)?;
        return neg(c, &p);
    }
    c.pow(u, &inv).map_err(eng)
}

/// Rubi's `RemoveContent[u, x]`: `u` without its factors free of `x` and
/// without the numeric content of a sum. Rubi uses it inside `Log`, where
/// the dropped constant only shifts the antiderivative.
fn remove_content(c: &Context, u: &Expr, x: &Expr) -> Result<Expr, Fail> {
    let u = match u.node() {
        Node::Mul(fs) => c
            .mul(
                fs.iter()
                    .filter(|f| !free_of(f, x))
                    .cloned()
                    .collect::<Vec<_>>(),
            )
            .map_err(eng)?,
        _ => u.clone(),
    };
    if let Node::Add(ts) = u.node() {
        let coeffs: Vec<BigRational> = ts
            .iter()
            .map(|t| match t.node() {
                Node::Number(_) => rat_of(t),
                Node::Mul(fs) => rat_of(&fs[0]).or(Some(BigRational::one())),
                _ => Some(BigRational::one()),
            })
            .collect::<Option<_>>()
            .unwrap_or_default();
        if coeffs.len() == ts.len() && !coeffs.is_empty() {
            let mut g = BigInt::zero();
            let mut l = BigInt::one();
            for q in &coeffs {
                g = num_integer_gcd(&g, q.numer());
                l = num_integer_lcm(&l, q.denom());
            }
            if !g.is_zero() {
                let content = BigRational::new(g, l);
                if !content.is_one() {
                    let inv = rat_expr(c, &content.recip())?;
                    return star(c, &inv, &u);
                }
            }
        }
    }
    Ok(u)
}

fn num_integer_gcd(a: &BigInt, b: &BigInt) -> BigInt {
    let (mut a, mut b) = (a.abs(), b.abs());
    while !b.is_zero() {
        let t = &a % &b;
        a = b;
        b = t;
    }
    a
}

fn num_integer_lcm(a: &BigInt, b: &BigInt) -> BigInt {
    if a.is_zero() || b.is_zero() {
        return BigInt::zero();
    }
    (a * b).abs() / num_integer_gcd(a, b)
}

/// Expose exact monomial factors of polynomial integer poles before rule
/// matching. This preserves degenerate lower-degree specializations instead
/// of presenting them to higher-degree rules with zero constant coefficient.
pub(crate) fn normalize_monomial_poles(c: &Context, u: &Expr, x: &Expr) -> Result<Expr, Fail> {
    if let Node::Mul(factors) = u.node() {
        return c
            .mul(
                factors
                    .iter()
                    .map(|f| normalize_monomial_poles(c, f, x))
                    .collect::<Result<Vec<_>, _>>()?,
            )
            .map_err(eng);
    }
    let Node::Pow([base, exponent]) = u.node() else {
        return Ok(u.clone());
    };
    if !int_of(exponent).is_some_and(|n| n.is_negative()) || !matches!(base.node(), Node::Add(_)) {
        return Ok(u.clone());
    }
    let Some(degree) = poly_degree(base, x).filter(|d| (1..=128).contains(d)) else {
        return Ok(u.clone());
    };
    let constant = coefficient(c, base, x, 0)?;
    if !constant.is_zero() {
        return Ok(u.clone());
    }
    let mut coefficients = vec![constant];
    for d in 1..=degree {
        coefficients.push(coefficient(c, base, x, d)?);
    }
    let Some(valuation) = coefficients
        .iter()
        .position(|e| !e.is_zero())
        .filter(|v| *v > 0)
    else {
        return Ok(u.clone());
    };
    let mut terms = Vec::new();
    for (d, coefficient) in coefficients.into_iter().enumerate().skip(valuation) {
        terms.push(
            c.mul(vec![
                coefficient,
                c.pow(x, &c.integer((d - valuation) as i64)).map_err(eng)?,
            ])
            .map_err(eng)?,
        );
    }
    c.mul(vec![
        c.pow(
            x,
            &c.mul(vec![c.integer(valuation as i64), exponent.clone()])
                .map_err(eng)?,
        )
        .map_err(eng)?,
        c.pow(&c.add(terms).map_err(eng)?, exponent).map_err(eng)?,
    ])
    .map_err(eng)
}

/// Rubi's `ExpandIntegrand[u, x]` for the algebraic cases the linear
/// section needs: partial fractions of rational functions, else expansion.
/// Distribute numerators without turning Q^(-p) into an expanded denominator
/// such as Q*sqrt(Q). The latter is equal but no longer a source pole pattern.
pub(crate) fn expand_preserving_algebraic_poles(
    c: &Context,
    u: &Expr,
    x: &Expr,
) -> Result<Expr, Fail> {
    if free_of(u, x) {
        return Ok(u.clone());
    }
    match u.node() {
        Node::Pow([base, exponent])
            if rat_of(exponent).is_some_and(|p| p.is_negative() && !p.is_integer()) =>
        {
            c.pow(&c.expand(base).map_err(eng)?, exponent).map_err(eng)
        }
        // Of a function other than a rational one: its powers have rules.
        Node::Pow([base, exponent])
            if matches!(base.node(), Node::Add(_))
                && int_of(exponent).is_some_and(|n| n < (-1).into())
                && !rational_in(base, x) =>
        {
            c.pow(&c.expand(base).map_err(eng)?, exponent).map_err(eng)
        }
        Node::Add(terms) => c
            .add(
                terms
                    .iter()
                    .map(|term| expand_preserving_algebraic_poles(c, term, x))
                    .collect::<Result<Vec<_>, _>>()?,
            )
            .map_err(eng),
        Node::Mul(factors) => {
            let mut terms = vec![c.one()];
            for factor in factors.iter() {
                let factor = expand_preserving_algebraic_poles(c, factor, x)?;
                let parts = match factor.node() {
                    Node::Add(parts) => parts.as_ref(),
                    _ => std::slice::from_ref(&factor),
                };
                let mut next = Vec::new();
                for term in terms {
                    for part in parts {
                        next.push(c.mul(vec![term.clone(), part.clone()]).map_err(eng)?);
                    }
                }
                terms = next;
            }
            c.add(terms).map_err(eng)
        }
        _ => c.expand(u).map_err(eng),
    }
}

pub fn expand_integrand(c: &Context, u: &Expr, x: &Expr) -> Result<Expr, Fail> {
    if let Node::Add(terms) = u.node() {
        return c
            .add(
                terms
                    .iter()
                    .map(|term| expand_integrand(c, term, x))
                    .collect::<Result<Vec<_>, _>>()?,
            )
            .map_err(eng);
    }
    // Preserve radical linear factors introduced by quadratic substitutions:
    // recombining them first would undo the source rule's decomposition.
    if let Some(v) = two_linear_fractions(c, u, x)? {
        return Ok(v);
    }
    // Cancel rational subfactors before expanding across algebraic roots.
    // Otherwise a constant rational numerator can become an unmatchable sum
    // of fractions with expanded square-root denominators.
    let normalized = simp_rational_factors(c, u, x, false)?;
    let u = &normalized;
    for expansion in [
        expand_linear_product,
        crate::expansion::in_argument_of_logarithm,
        crate::expansion::in_one_function,
        crate::expansion::over_sine_and_cosine,
    ] {
        if let Some(v) = expansion(c, u, x)? {
            return Ok(v);
        }
    }
    if let Some(v) = two_linear_fractions(c, u, x)? {
        return Ok(v);
    }
    if let Some(v) = expand_polynomial_pole(c, u, x)? {
        return Ok(v);
    }
    if rational_in(u, x) {
        if let Some(v) = shared_quadratic_fractions(c, u, x)? {
            return Ok(v);
        }
        if let Some(v) = linear_quadratic_fractions(c, u, x)? {
            return Ok(v);
        }
        let a = c.apart(u, Some(x), false).map_err(eng)?;
        // A rational identity cannot introduce independent parameters. Some
        // unsupported coefficient-domain conversions leak their temporary
        // generators; reject that normalization instead of integrating it.
        let parameters = c.free_symbols(u);
        if c.free_symbols(&a).iter().any(|s| !parameters.contains(s)) {
            return Err(Fail::Unsupported(
                "Apart introduced coefficient parameters".into(),
            ));
        }
        if matches!(a.node(), Node::Add(_)) {
            return Ok(a);
        }
    }
    // Rubi's ExpandExpression also tries SmartApart on rational factors,
    // distributing a nonrational multiplier only when the result is a sum.
    // Do not undo a normalized polynomial pole underneath an algebraic factor.
    if let Node::Mul(factors) = u.node() {
        let (rational, nonrational): (Vec<_>, Vec<_>) =
            factors.iter().cloned().partition(|f| rational_in(f, x));
        if !rational.is_empty() && !nonrational.is_empty() {
            let rational = c.mul(rational).map_err(eng)?;
            let outside = c.mul(nonrational).map_err(eng)?;
            let partial = expand_integrand(c, &rational, x)?;
            if partial == rational
                && let Some(v) = crate::binomial_fractions::split(c, u, x)?
            {
                return Ok(v);
            }
            let outside = expand_preserving_algebraic_poles(c, &outside, x)?;
            let rational_terms = match partial.node() {
                Node::Add(terms) => terms.as_ref(),
                _ => std::slice::from_ref(&partial),
            };
            let algebraic_terms = match outside.node() {
                Node::Add(terms) => terms.as_ref(),
                _ => std::slice::from_ref(&outside),
            };
            let mut terms = Vec::new();
            for rational in rational_terms {
                for algebraic in algebraic_terms {
                    terms.push(
                        c.mul(vec![rational.clone(), algebraic.clone()])
                            .map_err(eng)?,
                    );
                }
            }
            return c.add(terms).map_err(eng);
        }
    }
    let expanded = expand_preserving_algebraic_poles(c, u, x)?;
    if expanded == *u
        && !rational_in(u, x)
        && let Some(v) = crate::binomial_fractions::split(c, u, x)?
    {
        return Ok(v);
    }
    if matches!(expanded.node(), Node::Add(_)) || !rational_in(u, x) {
        // Expanding inside a radical/power can expose a polynomial pattern
        // without making the outer expression a sum.
        Ok(expanded)
    } else {
        Ok(u.clone())
    }
}

/// Decompose quadratic poles (A_j*(x^2+b_j*x+r))^m_j by partial
/// fractions in t=x+r/x. Finite Taylor coefficients at each pole give
/// every repeated-pole residue without algebraic coefficient fields,
/// multivariate GCD or symbolic linear-system elimination.
fn shared_quadratic_fractions(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    let factors = match u.node() {
        Node::Mul(factors) => factors.as_ref(),
        _ => std::slice::from_ref(u),
    };
    let mut numerator = Vec::new();
    let mut poles = Vec::new();
    let mut leading = Vec::new();
    let mut shifts = Vec::new();
    let mut orders = Vec::new();
    let mut ratio: Option<Expr> = None;
    for factor in factors {
        if let Node::Pow([base, exponent]) = factor.node()
            && let Some(order) = int_of(exponent)
                .and_then(|n| (-n).to_usize())
                .filter(|m| (1..=64).contains(m))
            && poly_degree(base, x) == Some(2)
        {
            let a = coefficient(c, base, x, 2)?;
            let b = coefficient(c, base, x, 1)?;
            let d = coefficient(c, base, x, 0)?;
            let shift = c.div(&b, &a).map_err(eng)?;
            let r = c.div(&d, &a).map_err(eng)?;
            if let Some(previous) = &ratio {
                if !is_zero(c, &c.sub(previous, &r).map_err(eng)?)? {
                    return Ok(None);
                }
            } else {
                ratio = Some(r.clone());
            }
            let monic = c
                .add(vec![
                    c.pow(x, &c.integer(2)).map_err(eng)?,
                    c.mul(vec![shift.clone(), x.clone()]).map_err(eng)?,
                    r,
                ])
                .map_err(eng)?;
            poles.push(monic);
            leading.push(c.pow(&a, &c.integer(order as i64)).map_err(eng)?);
            shifts.push(shift);
            orders.push(order);
        } else {
            if let Node::Pow([base, exponent]) = factor.node()
                && base != x
                && int_of(exponent).is_some_and(|n| n.is_negative())
                && !free_of(factor, x)
            {
                return Ok(None);
            }
            numerator.push(factor.clone());
        }
    }
    if !(2..=8).contains(&poles.len()) {
        return Ok(None);
    }
    let mut terms = Vec::new();
    let common = c
        .div(
            &c.mul(numerator).map_err(eng)?,
            &c.mul(leading).map_err(eng)?,
        )
        .map_err(eng)?;
    let total_order: usize = orders.iter().sum();
    for (j, pole) in poles.iter().enumerate() {
        let count = orders[j];
        let mut series = vec![c.integer(0); count];
        series[0] = c.integer(1);
        for (k, other) in shifts.iter().enumerate() {
            if j == k {
                continue;
            }
            let difference = c.sub(other, &shifts[j]).map_err(eng)?;
            if is_zero(c, &difference)? {
                return Ok(None);
            }
            // (difference+z)^(-m): successive coefficients have ratio
            // -(m+s-1)/(s*difference), with exact rational arithmetic.
            let inverse = c.pow(&difference, &c.integer(-1)).map_err(eng)?;
            let mut factor = vec![
                c.pow(&difference, &c.integer(-(orders[k] as i64)))
                    .map_err(eng)?,
            ];
            for s in 1..count {
                factor.push(
                    c.mul(vec![
                        factor[s - 1].clone(),
                        inverse.clone(),
                        c.rational(-((orders[k] + s - 1) as i64), s as i64)
                            .map_err(eng)?,
                    ])
                    .map_err(eng)?,
                );
            }
            let mut product = Vec::with_capacity(count);
            for s in 0..count {
                let mut coefficients = Vec::with_capacity(s + 1);
                for r in 0..=s {
                    coefficients.push(
                        c.mul(vec![series[r].clone(), factor[s - r].clone()])
                            .map_err(eng)?,
                    );
                }
                product.push(c.add(coefficients).map_err(eng)?);
            }
            series = product;
        }
        for (s, coefficient) in series.into_iter().enumerate() {
            let order = (count - s) as i64;
            terms.push(
                c.mul(vec![
                    common.clone(),
                    coefficient,
                    c.pow(x, &c.integer(order - total_order as i64))
                        .map_err(eng)?,
                    c.pow(pole, &c.integer(-order)).map_err(eng)?,
                ])
                .map_err(eng)?,
            );
        }
    }
    Ok(Some(c.add(terms).map_err(eng)?))
}

/// Separate repeated linear/quadratic poles by a local Taylor expansion.
/// The remaining numerator is obtained from the polynomial tail, avoiding
/// a symbolic coefficient-field linear system (notably for Cardano roots).
fn linear_quadratic_fractions(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    fn product(c: &Context, a: &[Expr], b: &[Expr], count: usize) -> Result<Vec<Expr>, Fail> {
        (0..count)
            .map(|s| {
                let mut terms = Vec::new();
                for (i, ai) in a.iter().enumerate().take(s + 1) {
                    if let Some(bj) = b.get(s - i) {
                        terms.push(c.mul(vec![ai.clone(), bj.clone()]).map_err(eng)?);
                    }
                }
                c.add(terms).map_err(eng)
            })
            .collect()
    }
    let factors = match u.node() {
        Node::Mul(fs) => fs.as_ref(),
        _ => std::slice::from_ref(u),
    };
    let mut linear = None;
    let mut quadratic = None;
    let mut numerator = Vec::new();
    for factor in factors {
        if let Node::Pow([base, exponent]) = factor.node()
            && let Some(order) = int_of(exponent)
                .and_then(|n| (-n).to_usize())
                .filter(|m| (1..=16).contains(m))
        {
            match poly_degree(base, x) {
                Some(1) if linear.is_none() => {
                    linear = Some((base, order));
                    continue;
                }
                Some(2) if quadratic.is_none() => {
                    quadratic = Some((base, order));
                    continue;
                }
                _ if !free_of(factor, x) => return Ok(None),
                _ => {}
            }
        }
        numerator.push(factor.clone());
    }
    let (Some((line, m)), Some((quad, n))) = (linear, quadratic) else {
        return Ok(None);
    };
    let a = coefficient(c, line, x, 1)?;
    let root = c
        .div(&neg(c, &coefficient(c, line, x, 0)?)?, &a)
        .map_err(eng)?;
    let qa = coefficient(c, quad, x, 2)?;
    let qb = c.div(&coefficient(c, quad, x, 1)?, &qa).map_err(eng)?;
    let qc = c.div(&coefficient(c, quad, x, 0)?, &qa).map_err(eng)?;
    let q0 = c
        .add(vec![
            c.pow(&root, &c.integer(2)).map_err(eng)?,
            c.mul(vec![qb.clone(), root.clone()]).map_err(eng)?,
            qc,
        ])
        .map_err(eng)?;
    if is_zero(c, &q0)? {
        return Ok(None);
    }
    let q1 = c
        .add(vec![
            c.mul(vec![c.integer(2), root.clone()]).map_err(eng)?,
            qb,
        ])
        .map_err(eng)?;
    let scale = c
        .mul(vec![
            c.pow(&a, &c.integer(m as i64)).map_err(eng)?,
            c.pow(&qa, &c.integer(n as i64)).map_err(eng)?,
        ])
        .map_err(eng)?;
    let numerator = c
        .div(&c.mul(numerator).map_err(eng)?, &scale)
        .map_err(eng)?;
    let Some(degree) = poly_degree(&numerator, x).filter(|d| *d <= 32) else {
        return Ok(None);
    };
    // Horner shift: N(root+z), with no coefficient-domain conversion.
    let mut shifted = vec![coefficient(c, &numerator, x, degree)?];
    for d in (0..degree).rev() {
        shifted = product(
            c,
            &shifted,
            &[root.clone(), c.integer(1)],
            shifted.len() + 1,
        )?;
        shifted[0] = c
            .add(vec![shifted[0].clone(), coefficient(c, &numerator, x, d)?])
            .map_err(eng)?;
    }
    // Q H' + n Q' H = 0 for H(z)=Q(root+z)^(-n).
    let mut inverse = vec![c.pow(&q0, &c.integer(-(n as i64))).map_err(eng)?];
    for s in 1..m {
        let mut terms = vec![
            c.mul(vec![
                q1.clone(),
                c.integer((s + n - 1) as i64),
                inverse[s - 1].clone(),
            ])
            .map_err(eng)?,
        ];
        if s >= 2 {
            terms.push(
                c.mul(vec![
                    c.integer((s + 2 * n - 2) as i64),
                    inverse[s - 2].clone(),
                ])
                .map_err(eng)?,
            );
        }
        inverse.push(
            c.div(
                &neg(c, &c.add(terms).map_err(eng)?)?,
                &c.mul(vec![c.integer(s as i64), q0.clone()]).map_err(eng)?,
            )
            .map_err(eng)?,
        );
    }
    let residues = product(c, &shifted, &inverse, m)?;
    let mut qpower = vec![c.integer(1)];
    for _ in 0..n {
        qpower = product(
            c,
            &qpower,
            &[q0.clone(), q1.clone(), c.integer(1)],
            qpower.len() + 2,
        )?;
    }
    let removed = product(c, &qpower, &residues, qpower.len() + m - 1)?;
    let z = c.sub(x, &root).map_err(eng)?;
    let mut terms = Vec::new();
    for (s, residue) in residues.into_iter().enumerate() {
        terms.push(
            c.mul(vec![
                residue,
                c.pow(&z, &c.integer(s as i64 - m as i64)).map_err(eng)?,
            ])
            .map_err(eng)?,
        );
    }
    let mut tail = Vec::new();
    for d in m..shifted.len().max(removed.len()) {
        let value = c
            .sub(
                shifted.get(d).unwrap_or(&c.integer(0)),
                removed.get(d).unwrap_or(&c.integer(0)),
            )
            .map_err(eng)?;
        tail.push(
            c.mul(vec![
                value,
                c.pow(&z, &c.integer((d - m) as i64)).map_err(eng)?,
            ])
            .map_err(eng)?,
        );
    }
    // Original quad includes qa; compensate the normalized Q^n here.
    terms.push(
        c.mul(vec![
            c.add(tail).map_err(eng)?,
            c.pow(&qa, &c.integer(n as i64)).map_err(eng)?,
            c.pow(quad, &c.integer(-(n as i64))).map_err(eng)?,
        ])
        .map_err(eng)?,
    );
    Ok(Some(c.add(terms).map_err(eng)?))
}

/// Remove common scalar content from inert-trig sums under integer powers.
/// Perfect-square source rewrites otherwise repeatedly square parameter
/// content while returning to the same integral up to an x-free factor.
/// Never descend through fractional powers or function arguments: no root
/// product identity or argument normalization is justified by this operation.
pub(crate) fn normalize_inert_scalar_content(
    c: &Context,
    u: &Expr,
    x: &Expr,
) -> Result<Expr, Fail> {
    if !crate::trig::contains_inert(u)
        || bela_core::assume::ask(u, bela_core::assume::Fact::Commutative) != Some(true)
    {
        return Ok(u.clone());
    }
    match u.node() {
        Node::Add(terms) if terms.len() <= 64 => {
            let terms = terms
                .iter()
                .map(|term| normalize_inert_scalar_content(c, term, x))
                .collect::<Result<Vec<_>, _>>()?;
            let (content, numerator, denominator) =
                c.gcd_terms_parts(&terms, false, false).map_err(eng)?;
            if !content.is_one() && free_of(&content, x) && denominator.is_one() {
                c.mul_unevaluated(vec![content, numerator]).map_err(eng)
            } else {
                c.add(terms).map_err(eng)
            }
        }
        Node::Mul(terms) if terms.len() <= 64 => {
            let terms = terms
                .iter()
                .map(|term| normalize_inert_scalar_content(c, term, x))
                .collect::<Result<Vec<_>, _>>()?;
            if terms.as_slice() == u.args() {
                Ok(u.clone())
            } else {
                c.mul(terms).map_err(eng)
            }
        }
        Node::Pow([base, exponent])
            if int_of(exponent)
                .and_then(|n| n.abs().to_u32())
                .is_some_and(|n| n <= 64) =>
        {
            let normalized = normalize_inert_scalar_content(c, base, x)?;
            if normalized == *base {
                Ok(u.clone())
            } else {
                c.pow(&normalized, exponent).map_err(eng)
            }
        }
        _ => Ok(u.clone()),
    }
}

/// Pull an x-free scalar out of a product before pattern matching.
/// This keeps coefficient arithmetic opaque to AC matching.
pub(crate) fn split_free_factor(
    c: &Context,
    u: &Expr,
    x: &Expr,
) -> Result<Option<(Expr, Expr)>, Fail> {
    let Node::Mul(factors) = u.node() else {
        return Ok(None);
    };
    let (free, bound): (Vec<_>, Vec<_>) = factors.iter().cloned().partition(|f| free_of(f, x));
    if free.is_empty() || bound.is_empty() {
        return Ok(None);
    }
    Ok(Some((
        c.mul(free).map_err(eng)?,
        c.mul(bound).map_err(eng)?,
    )))
}

/// Collect an affine expression in x without expanding its x-free
/// coefficient arithmetic (especially repeated parameter denominators).
fn affine_parts(c: &Context, u: &Expr, x: &Expr) -> Result<Option<(Expr, Expr)>, Fail> {
    if free_of(u, x) {
        return Ok(Some((u.clone(), c.zero())));
    }
    if u == x {
        return Ok(Some((c.zero(), c.one())));
    }
    match u.node() {
        Node::Add(terms) => {
            let mut constants = Vec::new();
            let mut linears = Vec::new();
            for term in terms.iter() {
                let Some((a, b)) = affine_parts(c, term, x)? else {
                    return Ok(None);
                };
                constants.push(a);
                linears.push(b);
            }
            Ok(Some((
                c.add(constants).map_err(eng)?,
                c.add(linears).map_err(eng)?,
            )))
        }
        Node::Mul(factors) => {
            let (mut a, mut b) = (c.one(), c.zero());
            for factor in factors.iter() {
                let Some((d, e)) = affine_parts(c, factor, x)? else {
                    return Ok(None);
                };
                if !b.is_zero() && !e.is_zero() {
                    return Ok(None);
                }
                let next_b = c
                    .add(vec![
                        c.mul(vec![a.clone(), e]).map_err(eng)?,
                        c.mul(vec![b, d.clone()]).map_err(eng)?,
                    ])
                    .map_err(eng)?;
                a = c.mul(vec![a, d]).map_err(eng)?;
                b = next_b;
            }
            Ok(Some((a, b)))
        }
        _ => Ok(None),
    }
}

/// Collect an affine numerator in the basis 1, Q' of its quadratic pole Q.
/// Keep coefficient arithmetic and pole factors intact. This exact linear
/// change of basis avoids both associative parameter matching and the
/// unsupported standalone x/Q forms that plain monomial splitting can create.
pub(crate) fn split_affine_pole_numerator(
    c: &Context,
    u: &Expr,
    x: &Expr,
) -> Result<Option<Expr>, Fail> {
    // Coupled algebraic poles need their original numerator: the source's
    // elliptic substitutions use the other quadratic's derivative basis.
    // The rational-only normalization must not pre-empt those rules.
    if !rational_in(u, x) {
        return Ok(None);
    }
    let Node::Mul(factors) = u.node() else {
        return Ok(None);
    };
    let Some(quadratic) = factors.iter().find_map(|factor| match factor.node() {
        Node::Pow([base, exponent])
            if int_of(exponent).is_some_and(|n| n.is_negative())
                && poly_degree(base, x) == Some(2) =>
        {
            Some(base)
        }
        _ => None,
    }) else {
        return Ok(None);
    };
    let q1 = coefficient(c, quadratic, x, 1)?;
    let twice_q2 = c
        .mul(vec![c.integer(2), coefficient(c, quadratic, x, 2)?])
        .map_err(eng)?;
    let derivative = c
        .add(vec![
            q1.clone(),
            c.mul(vec![twice_q2.clone(), x.clone()]).map_err(eng)?,
        ])
        .map_err(eng)?;
    for (index, factor) in factors.iter().enumerate() {
        if !matches!(factor.node(), Node::Add(_)) || free_of(factor, x) {
            continue;
        }
        let Some((constant, linear)) = affine_parts(c, factor, x)? else {
            continue;
        };
        let rest = c
            .mul(
                factors
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != index)
                    .map(|(_, factor)| factor.clone()),
            )
            .map_err(eng)?;
        let scale = c.div(&linear, &twice_q2).map_err(eng)?;
        let remainder = c
            .sub(
                &constant,
                &c.mul(vec![scale.clone(), q1.clone()]).map_err(eng)?,
            )
            .map_err(eng)?;
        let expanded = c
            .add(vec![
                c.mul(vec![remainder, rest.clone()]).map_err(eng)?,
                c.mul(vec![scale, derivative.clone(), rest]).map_err(eng)?,
            ])
            .map_err(eng)?;
        if expanded != *u {
            return Ok(Some(expanded));
        }
    }
    Ok(None)
}

/// Expand P in powers of a polynomial pole Q by repeated univariate
/// division. P = sum R_j Q^j, deg R_j < deg Q; no multivariate gcd is
/// needed. This preserves Q's factored structure for Rubi's own rules.
fn expand_polynomial_pole(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    let factors = match u.node() {
        Node::Mul(factors) => factors.as_ref(),
        _ => std::slice::from_ref(u),
    };
    for (i, f) in factors.iter().enumerate() {
        let Node::Pow([base, exponent]) = f.node() else {
            continue;
        };
        if !int_of(exponent).is_some_and(|n| n.is_negative()) {
            continue;
        }
        let Some(degree) = poly_degree(base, x).filter(|d| *d >= 2) else {
            continue;
        };
        let numerator = c
            .mul(
                factors
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, v)| v.clone())
                    .collect::<Vec<_>>(),
            )
            .map_err(eng)?;
        let Some(numerator_degree) = poly_degree(&numerator, x) else {
            continue;
        };
        if numerator_degree < degree {
            if degree == 2 {
                // Keep the pole intact, but collect its linear numerator:
                // residues from local Taylor decomposition can contain nested
                // products such as C*(x+d). Rubi's A+B*x patterns need the
                // collected form, not a freshly factored coefficient field.
                let Some((constant, linear)) = affine_parts(c, &numerator, x)? else {
                    continue;
                };
                let collected = c
                    .add(vec![
                        constant.clone(),
                        c.mul(vec![linear.clone(), x.clone()]).map_err(eng)?,
                    ])
                    .map_err(eng)?;
                if collected == numerator {
                    return Ok(Some(u.clone()));
                }
                // Split the affine numerator so scalar coefficients can be
                // pulled outside Int, not searched recursively by AC patterns.
                return Ok(Some(
                    c.add(vec![
                        c.mul(vec![constant, f.clone()]).map_err(eng)?,
                        c.mul(vec![linear, x.clone(), f.clone()]).map_err(eng)?,
                    ])
                    .map_err(eng)?,
                ));
            }
            continue;
        }
        let generators = std::slice::from_ref(x);
        let mut p = c.poly_new(&numerator, generators, None).map_err(eng)?;
        let q = c.poly_new(base, generators, None).map_err(eng)?;
        let mut terms = vec![];
        let mut j = 0;
        loop {
            let (quotient, remainder) = c.poly_div(&p, &q).map_err(eng)?;
            let r = c.poly_as_expr(&remainder);
            if !r.is_zero() {
                let power = c.add(vec![exponent.clone(), c.integer(j)]).map_err(eng)?;
                terms.push(
                    c.mul(vec![r, c.pow(base, &power).map_err(eng)?])
                        .map_err(eng)?,
                );
            }
            if c.poly_as_expr(&quotient).is_zero() {
                break;
            }
            p = quotient;
            j += 1;
        }
        return Ok(Some(c.add(terms).map_err(eng)?));
    }
    Ok(None)
}

pub(crate) fn rational_in(u: &Expr, x: &Expr) -> bool {
    if free_of(u, x) || u == x {
        return true;
    }
    match u.node() {
        Node::Add(a) | Node::Mul(a) => a.iter().all(|t| rational_in(t, x)),
        Node::Pow([b, e]) => int_of(e).is_some() && rational_in(b, x),
        _ => false,
    }
}

/// Rubi's `Subst[u, x, v]`: `u` with `x` replaced by `v`.
pub fn subst(c: &Context, u: &Expr, x: &Expr, v: &Expr) -> Result<Expr, Fail> {
    c.subs(u, x, v).map_err(eng)
}

pub fn num_den(c: &Context, e: &Expr) -> Result<(Expr, Expr), Fail> {
    let fs: Vec<Expr> = match e.node() {
        Node::Mul(a) => a.to_vec(),
        _ => vec![e.clone()],
    };
    let (mut n, mut d) = (Vec::new(), Vec::new());
    for f in fs {
        match f.node() {
            Node::Pow([b, ex]) if rat_of(ex).is_some_and(|r| r.is_negative()) => {
                d.push(c.pow(b, &neg(c, ex)?).map_err(eng)?)
            }
            Node::Number(_) => {
                let r = rat_of(&f).unwrap_or_else(BigRational::one);
                n.push(c.integer(bela_core::Integer::from(r.numer().clone())));
                d.push(c.integer(bela_core::Integer::from(r.denom().clone())));
            }
            _ => n.push(f),
        }
    }
    Ok((c.mul(n).map_err(eng)?, c.mul(d).map_err(eng)?))
}

/// Run a helper definition's patterns against evaluated arguments.
pub fn match_args(
    m: &Matcher,
    pats: &[bela_language::pattern::Pat],
    xs: &[Expr],
    b: &mut Binds,
    k: bela_language::pattern::K,
) -> Result<bool, Fail> {
    if pats.len() != xs.len() {
        return Ok(false);
    }
    m.seq(pats, xs, 0, b, k)
}

/// Rubi's `ExpandLinearProduct`: `P(x) (c+d x)^n` with `P` a polynomial and
/// `n` non-integral or negative, as a sum of `k (c+d x)^(n+j)`.
/// Integer poles use the same finite polynomial shift, avoiding a generic
/// multivariate polynomial GCD in `apart` for high-order linear poles.
fn expand_linear_product(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    let Node::Mul(fs) = u.node() else {
        return Ok(None);
    };
    let mut lin = None;
    let mut poly = Vec::new();
    for f in fs.iter() {
        if let Node::Pow([b, e]) = f.node()
            && int_of(e).is_none_or(|n| n.is_negative())
            && free_of(e, x)
            && poly_degree(b, x) == Some(1)
            && lin.is_none()
        {
            lin = Some((b.clone(), e.clone()));
        } else {
            poly.push(f.clone());
        }
    }
    let Some((l, n)) = lin else { return Ok(None) };
    let p = c.mul(poly).map_err(eng)?;
    if poly_degree(&p, x).is_none_or(|d| d < 1) {
        return Ok(None);
    }
    let mut terms = Vec::new();
    for (front, k) in crate::expansion::powers_of_linear(c, &p, &l, x)? {
        let exponent = c.add(vec![n.clone(), c.integer(k)]).map_err(eng)?;
        let power = c.pow(&l, &exponent).map_err(eng)?;
        terms.push(c.mul(vec![front, power]).map_err(eng)?);
    }
    Ok(Some(c.add(terms).map_err(eng)?))
}

/// Rubi's `FractionalPowerFactorQ`: a factor is a complex constant or a
/// fractional power.
fn fractional_power_factor_q(u: &Expr) -> bool {
    match u.node() {
        Node::Special(Special::ImaginaryUnit) => true,
        Node::Pow([_, e]) => rat_of(e).is_some_and(|r| !r.is_integer()),
        Node::Mul(fs) => fs.iter().any(fractional_power_factor_q),
        _ => false,
    }
}

/// `1/((a1+b1 x)(a2+b2 x))` as `A/(a1+b1 x) + B/(a2+b2 x)`, the partial
/// fraction Rubi's `ExpandIntegrand` produces even when the linear factors
/// have radical coefficients (where `apart` may recombine them).
fn two_linear_fractions(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    let (numerator, denominator) = num_den(c, u)?;
    if poly_degree(&numerator, x).is_none_or(|degree| degree > 1) {
        return Ok(None);
    }
    let factors: &[Expr] = match denominator.node() {
        Node::Mul(factors) => factors,
        _ => std::slice::from_ref(&denominator),
    };
    let mut lins = Vec::new();
    let mut orders = Vec::new();
    let mut constants = Vec::new();
    for f in factors {
        if poly_degree(f, x) == Some(1) {
            lins.push(f.clone());
            orders.push(1);
        } else if let Node::Pow([base, exponent]) = f.node()
            && poly_degree(base, x) == Some(1)
            && let Some(order) = int_of(exponent).and_then(|n| n.to_usize())
            && (2..=64).contains(&order)
        {
            lins.push(base.clone());
            orders.push(order);
        } else if free_of(f, x) {
            constants.push(f.clone());
        } else {
            return Ok(None);
        }
    }
    if lins.len() != 2 {
        return Ok(None);
    }
    let numerator = c
        .div(&numerator, &c.mul(constants).map_err(eng)?)
        .map_err(eng)?;
    if orders.iter().any(|order| *order > 1) {
        return repeated_linear_fractions(c, &numerator, x, &lins, &orders);
    }
    let p0 = coefficient(c, &numerator, x, 0)?;
    let p1 = coefficient(c, &numerator, x, 1)?;
    let (a1, b1) = (
        coefficient(c, &lins[0], x, 0)?,
        coefficient(c, &lins[0], x, 1)?,
    );
    let (a2, b2) = (
        coefficient(c, &lins[1], x, 0)?,
        coefficient(c, &lins[1], x, 1)?,
    );
    let det = c
        .add(vec![
            c.mul(vec![a2.clone(), b1.clone()]).map_err(eng)?,
            neg(c, &c.mul(vec![a1.clone(), b2.clone()]).map_err(eng)?)?,
        ])
        .map_err(eng)?;
    if is_zero(c, &det)? {
        return Ok(None);
    }
    let residue1 = c
        .sub(
            &c.mul(vec![p0.clone(), b1]).map_err(eng)?,
            &c.mul(vec![p1.clone(), a1]).map_err(eng)?,
        )
        .map_err(eng)?;
    let residue2 = c
        .sub(
            &c.mul(vec![p1, a2]).map_err(eng)?,
            &c.mul(vec![p0, b2]).map_err(eng)?,
        )
        .map_err(eng)?;
    let t1 = c
        .mul(vec![
            residue1,
            c.pow(&det, &c.integer(-1)).map_err(eng)?,
            c.pow(&lins[0], &c.integer(-1)).map_err(eng)?,
        ])
        .map_err(eng)?;
    let t2 = c
        .mul(vec![
            residue2,
            c.pow(&det, &c.integer(-1)).map_err(eng)?,
            c.pow(&lins[1], &c.integer(-1)).map_err(eng)?,
        ])
        .map_err(eng)?;
    Ok(Some(c.add(vec![t1, t2]).map_err(eng)?))
}

/// Principal parts at two distinct linear poles, including multiplicities.
/// In t = a_i + b_i*x the other pole is alpha + beta*t. Expand its
/// negative integer power only through degree order_i-1. With numerator
/// degree <= 1 the rational function is proper, so these principal parts
/// exhaust it. This avoids expanding and refactoring radical coefficients.
fn repeated_linear_fractions(
    c: &Context,
    numerator: &Expr,
    x: &Expr,
    poles: &[Expr],
    orders: &[usize],
) -> Result<Option<Expr>, Fail> {
    let p0 = coefficient(c, numerator, x, 0)?;
    let p1 = coefficient(c, numerator, x, 1)?;
    let mut parts = Vec::with_capacity(orders.iter().sum());
    for i in 0..2 {
        let j = 1 - i;
        let a = coefficient(c, &poles[i], x, 0)?;
        let b = coefficient(c, &poles[i], x, 1)?;
        let other_a = coefficient(c, &poles[j], x, 0)?;
        let other_b = coefficient(c, &poles[j], x, 1)?;
        let root = neg(c, &c.div(&a, &b).map_err(eng)?)?;
        let alpha = c
            .expand(
                &c.add(vec![
                    other_a,
                    c.mul(vec![other_b.clone(), root.clone()]).map_err(eng)?,
                ])
                .map_err(eng)?,
            )
            .map_err(eng)?;
        if is_zero(c, &alpha)? {
            return Ok(None);
        }
        let beta = c.div(&other_b, &b).map_err(eng)?;
        let shifted_p0 = c
            .add(vec![
                p0.clone(),
                c.mul(vec![p1.clone(), root]).map_err(eng)?,
            ])
            .map_err(eng)?;
        let shifted_p1 = c.div(&p1, &b).map_err(eng)?;
        let mut previous = c.integer(0);
        let mut current = c
            .pow(&alpha, &c.integer(-(orders[j] as i64)))
            .map_err(eng)?;
        for k in 0..orders[i] {
            let residue = c
                .add(vec![
                    c.mul(vec![shifted_p0.clone(), current.clone()])
                        .map_err(eng)?,
                    c.mul(vec![shifted_p1.clone(), previous]).map_err(eng)?,
                ])
                .map_err(eng)?;
            parts.push(
                c.mul(vec![
                    residue,
                    c.pow(&poles[i], &c.integer(-((orders[i] - k) as i64)))
                        .map_err(eng)?,
                ])
                .map_err(eng)?,
            );
            previous = current.clone();
            if k + 1 < orders[i] {
                current = c
                    .mul(vec![
                        current,
                        c.rational(-((orders[j] + k) as i64), (k + 1) as i64)
                            .map_err(eng)?,
                        beta.clone(),
                        c.pow(&alpha, &c.integer(-1)).map_err(eng)?,
                    ])
                    .map_err(eng)?;
            }
        }
    }
    Ok(Some(c.add(parts).map_err(eng)?))
}
