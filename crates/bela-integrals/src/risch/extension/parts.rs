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
use crate::risch::basics::{derivation, frac_in, integer_powers, subs_seq};
use crate::risch::logpow::HeldLog;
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

    /// Whether every power in `ans` is one of an exponential of the tower.
    fn is_exponential(&self, ans: &[(Expr, Expr)]) -> bool {
        ans.iter().filter(|(_, k)| !k.is_zero()).all(|(u, _)| {
            let i = self.t_list.iter().position(|t| t == u);
            i.is_some_and(|i| self.exts()[i].as_deref() == Some("exp"))
        })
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
                // bela correction: with `exparg = p*arg` the exponential
                // `exp(exparg)` is `(exp(cst)*u)**p`. SymPy looks for
                // `exp(p*exparg)`, and forgets the power of `u`.
                let power = |p: &Expr, n: &Expr| {
                    let mut factors = vec![exp(c.mul_(vec![cst.clone(), p.clone()]))];
                    for (u, k) in &ans {
                        let e = c.div_(&c.mul_(vec![k.clone(), p.clone()]), n);
                        factors.push(c.pow_(u, &e));
                    }
                    c.mul_(factors)
                };
                let m: ExprMap<Expr> = others
                    .iter()
                    .map(|(exparg, p)| (exp(exparg.clone()), power(p, &n)))
                    .collect();
                if n.is_one() {
                    self.replace(c, &m);
                    continue;
                }
                // A root of an exponential is an exponential; the next tower
                // has the smaller one.
                if !cst.is_zero() || ans.len() > 1 || self.is_exponential(&ans) {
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

    /// `u` plus a held constant with the value `log(arg) - u`.
    fn hold_log(&mut self, c: &Context, arg: &Expr, u: &Expr, cst: &Expr) -> Result<Expr> {
        let value = c.sub_(&c.func_(Func::Log, vec![arg.clone()]), u);
        let value = subs_seq(c, &value, &self.backsub_pairs(c)?)?;
        let constant = c.dummy(Some("c"), &[], None)?;
        self.held.get_or_insert_with(Vec::new).push(HeldLog {
            constant: constant.clone(),
            value,
            usual: c.func_(Func::Log, vec![cst.clone()]),
        });
        Ok(c.add2_(u, &constant))
    }

    /// Whether `log(arg)` is `log(cst)` plus the terms `t*k` of `ans` (from
    /// `is_deriv_k`) for every value of the symbols, not only up to a multiple
    /// of `2*pi*I`: `arg` is a positive multiple of the argument of one
    /// logarithm of the tower, or everything is positive or real.
    fn log_splits(&self, c: &Context, arg: &Expr, ans: &[(Expr, Expr)], cst: &Expr) -> bool {
        use crate::assume::{Fact, ask};
        let mut terms = ans.iter().filter(|(_, k)| !k.is_zero());
        let argument = |t: &Expr| {
            let i = self.t_list.iter().position(|e| e == t)?;
            let known = self.exts().get(i)?.as_deref() == Some("log");
            known.then(|| self.extargs()[i].clone()).flatten()
        };
        if let (Some((t, k)), None) = (terms.next(), terms.next())
            && k.is_one()
            && ask(cst, Fact::Positive) == Some(true)
            && let Some(a) = argument(t)
            && c.cancel(&c.sub_(arg, &c.mul_(vec![cst.clone(), a])), &[])
                .is_ok_and(|rest| rest.is_zero())
        {
            return true;
        }
        let Ok(pairs) = self.backsub_pairs(c) else {
            return false;
        };
        let is = |e: &Expr, fact| subs_seq(c, e, &pairs).is_ok_and(|e| ask(&e, fact) == Some(true));
        is(arg, Fact::Positive)
            && ans
                .iter()
                .filter(|(_, k)| !k.is_zero())
                .all(|(t, _)| match argument(t) {
                    Some(a) => is(&a, Fact::Positive),
                    None => is(t, Fact::Real),
                })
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
            if let Some((ans, u, cst)) = is_deriv_k(c, &arga, &argd, self)? {
                let newterm = if self.held.is_none() || self.log_splits(c, &arg, &ans, &cst) {
                    c.add_(vec![log(&cst), u])
                } else {
                    self.hold_log(c, &arg, &u, &cst)?
                };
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
