//! Leading terms: `as_leading_term`, `_eval_as_leading_term` of each
//! class, `leadterm`, `as_coeff_exponent`, `Expr.dir` and
//! `is_meromorphic`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_core::display::text::Excerpt;

use super::*;

pub mod algebraic;
pub mod functions;
pub mod inverse_functions;
pub mod logarithms;
pub mod meromorphic;
pub mod trigonometric;

/// `logx` and `cdir`, the options threaded through the series methods.
pub use crate::build::asymptotic::Logx;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticLeadingContext {
    /// `e.asymptotic_as_leading_term(*symbols, logx=logx, cdir=cdir)`.
    fn asymptotic_as_leading_term(
        &self,
        e: &Expr,
        symbols: &[Expr],
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// `e.asymptotic_as_leading_term(x)` with the default options.
    fn asymptotic_lt0(&self, e: &Expr, x: &Expr) -> Result<Expr>;
    /// `e.asymptotic_as_leading_term(x, logx=logx, cdir=cdir)`.
    fn asymptotic_lterm(&self, e: &Expr, x: &Expr, logx: Logx, cdir: &Expr) -> Result<Expr>;
    /// `e._eval_as_leading_term(x, logx, cdir)`.
    fn asymptotic_eval_as_leading_term_pub(
        &self,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// `e._eval_as_leading_term(x, logx=logx, cdir=cdir)`.
    fn asymptotic_eval_as_leading_term(
        &self,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// `e.asymptotic_leadterm(x, logx=logx, cdir=cdir)`: the leading term `c*x**e`
    /// as `(c, e)`.
    fn asymptotic_leadterm(
        &self,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<(Expr, Expr)>;
    /// `e.asymptotic_as_coeff_exponent(x)`: `c*x**e` as `(c, e)`.
    fn asymptotic_as_coeff_exponent(&self, e: &Expr, x: &Expr) -> Result<(Expr, Expr)>;
    /// `e.asymptotic_dir(x, cdir)`: the direction in which `e` leaves 0 as `x`
    /// leaves 0 in direction `cdir`.
    fn asymptotic_dir(&self, e: &Expr, x: &Expr, cdir: &Expr) -> Result<Expr>;
    /// `e.asymptotic_is_meromorphic(x, a)`.
    fn asymptotic_is_meromorphic(&self, e: &Expr, x: &Expr, a: &Expr) -> Result<Option<bool>>;
}

/// The leading term of `owens_t(h, a)` where both have finite values at `x = 0`:
/// `a*exp(-h**2/2)/(2*pi)` for a vanishing `a`, and else the value, except at the
/// singular points `I` and `-I` of `a`.
fn owens_t(c: &Context, args: &[Expr], x: &Expr, logx: Logx, cdir: &Expr) -> Result<Option<Expr>> {
    let (h, a) = (
        c.subs1(&args[0], x, &c.zero())?,
        c.subs1(&args[1], x, &c.zero())?,
    );
    if has_illegal(&h) || has_illegal(&a) {
        return Ok(None);
    }
    if zero(&a) == Some(true) {
        let first = c.asymptotic_lterm(&args[1], x, logx, cdir)?;
        let normal = c.func_r(
            Func::Exp,
            vec![c.div_r(&c.pow_r(&h, &c.int(2))?, &c.int(-2))?],
        )?;
        let turn = c.mul_r(vec![c.int(2), c.pi()])?;
        return Ok(Some(c.mul_r(vec![
            first,
            normal,
            c.div_r(&c.one(), &turn)?,
        ])?));
    }
    let square = c.expand_r(&c.pow_r(&a, &c.int(2))?)?;
    if zero(&c.add_r(vec![c.one(), square])?) != Some(false) {
        return Ok(None);
    }
    let value = c.func_r(Func::OwensT, vec![h, a])?;
    Ok((!has_illegal(&value) && zero(&value) != Some(true)).then_some(value))
}

impl AsymptoticLeadingContext for crate::Context {
    fn asymptotic_as_leading_term(
        &self,
        e: &Expr,
        symbols: &[Expr],
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        let mut key = vec![
            Some(e.clone()),
            logx.cloned(),
            Some(cdir.clone()),
            super::branch_side::growing_in(e),
        ];
        key.extend(symbols.iter().cloned().map(Some));
        match super::cache::memo((3, key), || {
            super::with_stack(|| self.as_leading_term_uncached(e, symbols, logx, cdir))
                .map(super::cache::Val::Expr)
        })? {
            super::cache::Val::Expr(r) => Ok(r),
            _ => unreachable!(),
        }
    }
    fn asymptotic_lt0(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        self.asymptotic_as_leading_term(e, std::slice::from_ref(x), None, &self.zero())
    }
    fn asymptotic_lterm(&self, e: &Expr, x: &Expr, logx: Logx, cdir: &Expr) -> Result<Expr> {
        self.asymptotic_as_leading_term(e, std::slice::from_ref(x), logx, cdir)
    }
    fn asymptotic_eval_as_leading_term_pub(
        &self,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        self.asymptotic_eval_as_leading_term(e, x, logx, cdir)
    }
    fn asymptotic_eval_as_leading_term(
        &self,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        let _binder = super::local_minmax::BinderScope::enter(e);
        let local = self.localize_minmax(e, x, logx, cdir)?;
        if local != *e {
            return self.asymptotic_eval_as_leading_term(&local, x, logx, cdir);
        }
        if let Node::Compound(Compound::Ext(h), _) = e.node() {
            if let Some(result) = crate::ext::family(h.family).leading_term(self, e, x) {
                return result;
            }
        }
        match e.node() {
            Node::Add(_) => self.add_eval_as_leading_term(e, x, logx, cdir),
            Node::Mul(_) => {
                let args = sympy_args(e)
                    .iter()
                    .map(|t| self.asymptotic_lterm(t, x, logx, cdir))
                    .collect::<Result<Vec<_>>>()?;
                self.mul_r(args)
            }
            Node::Pow([b, ex]) => self.pow_eval_as_leading_term(e, b, ex, x, logx, cdir),
            Node::Func(f, args) => match super::branch_cuts::leading_value(self, e, x, cdir)? {
                Some(value) => Ok(value),
                None if *f == Func::OwensT
                    && let Some(term) = owens_t(self, args, x, logx, cdir)? =>
                {
                    Ok(term)
                }
                None => self.func_eval_as_leading_term(e, *f, args, x, logx, cdir),
            },
            Node::Apply(h, a) if h.base().is_some() => {
                let b = self.as_base(e).expect("a subclass of a built-in function");
                let r = self.asymptotic_eval_as_leading_term(&b, x, logx, cdir)?;
                Ok(self.rewrap_base_result(h, &r, a))
            }
            Node::Apply(h, _) => {
                if h.is_undefined() {
                    Ok(e.clone())
                } else {
                    self.function_eval_as_leading_term(e, x, logx)
                }
            }
            Node::Compound(Compound::Integral | Compound::NonElementaryIntegral, _) => {
                self.integral_eval_as_leading_term(e, x)
            }
            Node::Compound(Compound::Subs, a) => {
                let (expr, vars, pts) = (&a[0], a[1].args(), a[2].args());
                if let Some(i) = pts.iter().position(|p| p == x) {
                    return self.asymptotic_lt0(expr, &vars[i]);
                }
                if vars.contains(x) {
                    return Ok(e.clone());
                }
                self.asymptotic_lt0(expr, x)
            }
            Node::Compound(Compound::Derivative, a) => {
                // Derivative._eval_as_leading_term: the first nonzero
                // derivative of the terms of the lseries.
                let mut vars = vec![];
                for vc in &a[1..] {
                    vars.push((vc.args()[0].clone(), vc.args()[1].clone()));
                }
                let mut it =
                    self.asymptotic_lseries(&a[0], Some(x), &self.zero(), "+", None, &self.zero())?;
                let mut d = self.zero();
                let mut steps = 0;
                while let Some(t) = it.next_term()? {
                    d = self.derivative(&t, &vars, true)?;
                    if d != self.zero() {
                        break;
                    }
                    steps += 1;
                    if steps > 64 {
                        return Err(not_impl("Derivative leading term: no nonzero term found"));
                    }
                }
                Ok(d)
            }
            _ => Ok(e.clone()),
        }
    }
    fn asymptotic_leadterm(
        &self,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<(Expr, Expr)> {
        let mut l = self.asymptotic_lterm(e, x, logx, cdir)?;
        let d = self.new_dummy(Some("logx"), &[]);
        let logx_ = self.log_(x)?;
        if has(&l, &logx_) {
            l = self.subs1(&l, &logx_, &d)?;
        }
        let (c, ex) = self.asymptotic_as_coeff_exponent(&l, x)?;
        if self.has_free(&c, x) {
            return Err(value_err(format!(
                "cannot compute leadterm({}, {x}). The coefficient should have been free of {x} but got {}",
                Excerpt(e),
                Excerpt(&c)
            )));
        }
        let c = self.subs1(&c, &d, &logx_)?;
        Ok((c, ex))
    }
    fn asymptotic_as_coeff_exponent(&self, e: &Expr, x: &Expr) -> Result<(Expr, Expr)> {
        let s = match self.collect(e, std::slice::from_ref(x), true, Some(false))? {
            Ok(s) => s,
            Err(_) => unreachable!("evaluated collect"),
        };
        let (c, p) = self.as_coeff_mul_deps(&s, x);
        if p.len() == 1 {
            let (b, ex) = self.as_base_exp(&p[0]);
            if b == *x {
                return Ok((c, ex));
            }
        }
        Ok((s, self.zero()))
    }
    fn asymptotic_dir(&self, e: &Expr, x: &Expr, cdir: &Expr) -> Result<Expr> {
        if zero(e) == Some(true) {
            return Ok(self.zero());
        }
        let mut minexp = self.zero();
        let mut arg = e.clone();
        let mut coeff = self.zero();
        while truthy(&arg) {
            minexp = self.add_r(vec![minexp, self.one()])?;
            arg = self.diff1(&arg, x)?;
            coeff = self.subs1(&arg, x, &self.zero())?;
            if is_nan(&coeff) {
                coeff = self.asymptotic_limit(&arg, x, &self.zero(), "+")?;
            }
            if is_special(&coeff, Special::ComplexInfinity) {
                let r = self
                    .asymptotic_leadterm(&arg, x, None, &self.zero())
                    .and_then(|(c, _)| {
                        if has(&c, &self.log_(x)?) {
                            Err(value_err(""))
                        } else {
                            Ok(c)
                        }
                    });
                coeff = match r {
                    Ok(c) => c,
                    Err(e) if exc(&e) == Exc::Value => {
                        self.asymptotic_limit(&arg, x, &self.zero(), "+")?
                    }
                    Err(e) => return Err(e),
                };
            }
            if coeff != self.zero() {
                break;
            }
        }
        self.mul_r(vec![coeff, self.pow_r(cdir, &minexp)?])
    }
    fn asymptotic_is_meromorphic(&self, e: &Expr, x: &Expr, a: &Expr) -> Result<Option<bool>> {
        if !is_symbol(x) && crate::indexed::kind(x).is_none() {
            return Err(type_err(format!("{x} should be of symbol type")));
        }
        self.eval_is_meromorphic(e, x, a)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait AsymptoticLeadingContextInternal {
    fn as_leading_term_uncached(
        &self,
        e: &Expr,
        symbols: &[Expr],
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// `Function._eval_as_leading_term`: raises when an argument vanishes
    /// at 0, since the function would need its own method.
    fn function_eval_as_leading_term(&self, e: &Expr, x: &Expr, logx: Logx) -> Result<Expr>;
}

impl AsymptoticLeadingContextInternal for crate::Context {
    fn as_leading_term_uncached(
        &self,
        e: &Expr,
        symbols: &[Expr],
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        let _depth = super::enter()?;
        if let Node::Compound(Compound::TupleArg, args) = e.node() {
            // TupleArg overrides Tuple's missing method, applying it to
            // each parameter (including nested Meijer-G parameter tuples).
            let terms = args
                .iter()
                .map(|a| self.asymptotic_as_leading_term(a, symbols, logx, cdir))
                .collect::<Result<Vec<_>>>()?;
            return self.make_tuple_arg(&terms);
        }
        if matches!(e.node(), Node::Compound(Compound::Tuple, _)) {
            return Err(Error::Attribute(
                "'Tuple' object has no attribute 'as_leading_term'".into(),
            ));
        }
        if symbols.len() > 1 {
            let mut c = e.clone();
            for x in symbols {
                c = self.asymptotic_as_leading_term(&c, std::slice::from_ref(x), logx, cdir)?;
            }
            return Ok(c);
        }
        let Some(x) = symbols.first() else {
            return Ok(e.clone());
        };
        if !is_symbol(x) {
            return Err(value_err(format!("expecting a Symbol but got {x}")));
        }
        if !self.has_free(e, x) {
            return Ok(e.clone());
        }
        let obj = self.asymptotic_eval_as_leading_term(e, x, logx, cdir)?;
        Ok(self.powsimp_e(&obj))
    }
    fn function_eval_as_leading_term(&self, e: &Expr, x: &Expr, logx: Logx) -> Result<Expr> {
        let o = self.asymptotic_order_x(&self.one(), x)?;
        // The parameter lists of hyper and meijerg are not expressions: each
        // parameter in them is an argument of the function.
        let mut arguments = vec![];
        let mut pending: Vec<Expr> = sympy_args(e).into_iter().rev().collect();
        while let Some(a) = pending.pop() {
            match a.node() {
                Node::Compound(Compound::TupleArg, parameters) => {
                    pending.extend(parameters.iter().rev().cloned());
                }
                _ => arguments.push(a),
            }
        }
        for a in arguments {
            let a = self.asymptotic_lterm(&a, x, logx, &self.zero())?;
            if self.has_free(&a, x) && self.asymptotic_order_contains(&o, &a)? == Some(true) {
                let name = crate::order::class_name(e).to_string();
                return Err(Error::NotImplemented(format!(
                    "{name} has no _eval_as_leading_term routine"
                )));
            }
        }
        Ok(e.clone())
    }
}
