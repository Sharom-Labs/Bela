//! `_exp_part` and `_log_part`: the exponentials and logarithms of a pass
//! either rewritten in terms of the tower or added to it as monomials.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Func, Node};
use crate::hash::ExprMap;
use crate::number::Number;

use super::{DiffExt, TFunc};
use crate::prde::structure::{is_deriv_k, is_log_deriv_k_t_radical};
use crate::risch::RResult;
use crate::risch::basics::{derivation, frac_in, integer_powers};
use crate::risch::poly as P;

/// The outcome of `_exp_part`: a new extension or not, or a restart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExpPart {
    New(bool),
    Restart,
}

impl DiffExt {
    /// `next(self.ts)`: `t0`, `t1`, ... (Dummies when `dummy`).
    fn next_t(&mut self, c: &Context) -> Result<Expr> {
        let k = self.ts.unwrap_or(0);
        self.ts = Some(k + 1);
        let name = format!("t{k}");
        if self.dummy == Some(true) {
            c.dummy(Some(&name), &[], None)
        } else {
            Ok(c.symbol(&name))
        }
    }

    /// The variable of a new `Tfuncs` lambda: `Dummy("i")` or `Symbol('i')`.
    fn lambda_var(&self, c: &Context) -> Result<Expr> {
        if self.dummy == Some(true) {
            c.dummy(Some("i"), &[], None)
        } else {
            Ok(c.symbol("i"))
        }
    }

    /// The derivative of `arg` as an expression: `D(a/d)` cancelled.
    fn arg_derivative(&mut self, c: &Context, arg: &Expr, cancel: bool) -> Result<Expr> {
        let t = self.t.clone();
        let (arga, argd) = frac_in(c, arg, &t, false, false)?;
        let da = derivation(c, &arga, self, false)?;
        let dd = derivation(c, &argd, self, false)?;
        let darga = P::sub(c, &P::mul(c, &argd, &da)?, &P::mul(c, &arga, &dd)?)?;
        let dargd = P::pow(c, &argd, 2);
        let (darga, dargd) = if cancel {
            P::cancel(c, &darga, &dargd)?
        } else {
            (darga, dargd)
        };
        Ok(c.div_(&P::ex(c, &darga), &P::ex(c, &dargd)))
    }

    /// Adds the monomial `t` for `ext(arg)` with the derivation `d`.
    fn push_monomial(
        &mut self,
        c: &Context,
        t: Expr,
        ext: &str,
        arg: &Expr,
        d: bela_polytools::poly::Poly,
    ) -> Result<()> {
        self.t = t.clone();
        self.t_list.push(t);
        self.extargs
            .get_or_insert_with(Vec::new)
            .push(Some(arg.clone()));
        self.exts
            .get_or_insert_with(Vec::new)
            .push(Some(ext.to_string()));
        self.d_list.push(d);
        let var = self.lambda_var(c)?;
        let func = if ext == "exp" { Func::Exp } else { Func::Log };
        let body = c.func_(func, vec![c.subs(arg, &self.x, &var)?]);
        self.tfuncs.get_or_insert_with(Vec::new).push(TFunc {
            var,
            body,
            shown: None,
        });
        Ok(())
    }

    fn replace(&mut self, c: &Context, m: &ExprMap<Expr>) {
        let f = c.xreplace_one(self.newf.as_ref().unwrap(), m);
        self.newf = Some(f);
    }

    /// `_exp_part(exps)`.
    pub(crate) fn exp_part(&mut self, c: &Context, exps: &[Expr]) -> RResult<ExpPart> {
        let mut new_extension = false;
        // `[i.exp for i in exps]`: an atom that evaluated to something
        // other than an exponential (`1.0**exp(x)` is `1`) has no `.exp`.
        let expargs: Vec<Expr> = exps
            .iter()
            .map(|i| match i.node() {
                Node::Func(Func::Exp, a) => Ok(a[0].clone()),
                Node::Pow([_, e]) => Ok(e.clone()),
                _ => Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'exp'",
                    crate::order::class_name(i)
                ))),
            })
            .collect::<Result<_>>()?;
        let ip = integer_powers(c, &expargs)?;
        let exp = |e: Expr| c.func_(Func::Exp, vec![e]);
        for (arg, mut others) in ip {
            others.sort_by_key(|(_, k)| match k.as_number() {
                Some(Number::Integer(i)) => i.to_i64().unwrap_or(i64::MAX),
                _ => i64::MAX,
            });
            // An exponential with a literal nonfinite coefficient cannot
            // define a differential-field extension. This can arise from
            // log(0.0) even when the original integrand has no nonfinite
            // atoms. Decline the optional algorithm before EX cancellation
            // attempts arithmetic on those coefficients. Historical
            // validation must still run unchanged and preserve its errors.
            if !bela_polytools::coefficient_domain::coefficient_validation_active()
                && crate::traverse::post_order(std::slice::from_ref(&arg))
                    .iter()
                    .any(|atom| {
                        matches!(
                            atom.node(),
                            Node::Special(
                                crate::Special::Infinity
                                    | crate::Special::NegativeInfinity
                                    | crate::Special::ComplexInfinity
                                    | crate::Special::NaN
                            )
                        )
                    })
            {
                return Err(Error::NotImplemented(format!(
                    "Couldn't find an elementary transcendental extension for {}.  Try using a \
                     manual extension with the extension flag.",
                    crate::display::to_str(self.f.as_ref().expect("extension has an integrand"))
                ))
                .into());
            }
            let t = self.t.clone();
            let (arga, argd) = frac_in(c, &arg, &t, false, false)?;
            if let Some((ans, u, n, cst)) = is_log_deriv_k_t_radical(c, &arga, &argd, self, true)? {
                let (mut ans, mut _u, mut n, mut cst) = (ans, u, n, cst);
                if n == c.int(-1) {
                    n = c.one();
                    _u = c.pow_(&_u, &c.int(-1));
                    cst = c.neg_(&cst);
                    ans = ans.into_iter().map(|(i, j)| (i, c.neg_(&j))).collect();
                }
                let prod = || c.mul_(ans.iter().map(|(u, p)| c.pow_(u, p)).collect());
                if n.is_one() {
                    let m: ExprMap<Expr> =
                        [(exp(arg.clone()), c.mul_(vec![exp(cst.clone()), prod()]))]
                            .into_iter()
                            .collect();
                    self.replace(c, &m);
                    let mut m = ExprMap::default();
                    for (exparg, p) in &others {
                        m.insert(
                            exp(c.mul_(vec![p.clone(), exparg.clone()])),
                            c.mul_(vec![exp(c.mul_(vec![cst.clone(), p.clone()])), prod()]),
                        );
                    }
                    self.replace(c, &m);
                    continue;
                }
                if !cst.is_zero() || ans.len() > 1 {
                    let rad = c.mul_(
                        ans.iter()
                            .map(|(term, power)| c.pow_(term, &c.div_(power, &n)))
                            .collect(),
                    );
                    let mut m = ExprMap::default();
                    for (exparg, p) in &others {
                        m.insert(
                            exp(c.mul_(vec![p.clone(), exparg.clone()])),
                            c.mul_(vec![exp(c.mul_(vec![cst.clone(), p.clone()])), rad.clone()]),
                        );
                    }
                    self.replace(c, &m);
                    let back: ExprMap<Expr> = self.backsub_pairs(c)?.into_iter().collect();
                    self.replace(c, &back);
                    return Ok(ExpPart::Restart);
                }
                return Err(Error::NotImplemented(
                    "Cannot integrate over algebraic extensions.".into(),
                )
                .into());
            }
            let darg = self.arg_derivative(c, &arg, true)?;
            let nt = self.next_t(c)?;
            let ts = std::slice::from_ref(&nt);
            let dp = P::poly(c, &darg, ts)?;
            let d = P::mul(c, &dp, &P::poly(c, &nt, ts)?)?;
            self.push_monomial(c, nt.clone(), "exp", &arg, d)?;
            let mut m = ExprMap::default();
            for (exparg, p) in &others {
                m.insert(exp(exparg.clone()), c.pow_(&nt, p));
            }
            self.replace(c, &m);
            new_extension = true;
        }
        Ok(ExpPart::New(new_extension))
    }

    /// `_log_part(logs)`.
    pub(crate) fn log_part(&mut self, c: &Context, logs: &[Expr]) -> RResult<bool> {
        let mut new_extension = false;
        let mut logargs: Vec<Expr> = logs
            .iter()
            .map(|i| {
                i.args()
                    .first()
                    .cloned()
                    .ok_or_else(|| Error::Index("tuple index out of range".into()))
            })
            .collect::<Result<_>>()?;
        crate::order::ordered(&mut logargs);
        let log = |e: &Expr| c.func_(Func::Log, vec![e.clone()]);
        for arg in logargs {
            let t = self.t.clone();
            let (arga, argd) = frac_in(c, &arg, &t, false, false)?;
            if let Some((_, u, cst)) = is_deriv_k(c, &arga, &argd, self)? {
                let newterm = c.add_(vec![log(&cst), u]);
                let m: ExprMap<Expr> = [(log(&arg), newterm)].into_iter().collect();
                self.replace(c, &m);
                continue;
            }
            let darg = self.arg_derivative(c, &arg, false)?;
            let nt = self.next_t(c)?;
            let d = c.cancel(&c.div_(&darg, &arg), &[])?;
            let d = P::poly(c, &d, std::slice::from_ref(&nt))?;
            self.push_monomial(c, nt.clone(), "log", &arg, d)?;
            let m: ExprMap<Expr> = [(log(&arg), nt)].into_iter().collect();
            self.replace(c, &m);
            new_extension = true;
        }
        Ok(new_extension)
    }
}
