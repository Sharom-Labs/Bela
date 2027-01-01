//! The `_eval_rewrite_as_<target>` methods of the special functions.
#[allow(unused_imports)]
use crate::prelude::*;

use super::util::*;
use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Node};
use crate::order::sympy_args;
use bela_core::rewrite::Target;

/// `e.has(f)` for a function class.
fn has_func(e: &Expr, f: Func) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|x| matches!(x.node(), Node::Func(g, _) if *g == f))
}

/// The first item of a `Tuple`.
fn tuple_first(e: &Expr) -> Expr {
    e.args()[0].clone()
}

/// Whether `z` has a polar factor but isn't polar, like `x*exp_polar(I*pi)` with
/// a plain `x`. The factor says that the function is meant on the Riemann surface,
/// continued from `x` by that turn, so the forms of a polar argument hold.
pub(crate) fn partly_polar(z: &Expr) -> bool {
    use crate::assume::{Fact, ask};
    ask(z, Fact::Polar) != Some(true)
        && bela_core::traverse::has_where(z, |e| match e.node() {
            Node::Func(Func::ExpPolar | Func::PolarLift, _) => true,
            Node::Symbol(_) => ask(e, Fact::Polar) == Some(true),
            _ => false,
        })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RewriteContextInternal {
    /// `e.rewrite(f)`, deep, for a function class `f` (`None` when it
    /// fails).
    fn rewrite_special_to(&self, e: &Expr, f: Func) -> Option<Expr>;
    /// `e.rewrite(f)`, deep.
    fn rewrite_deep_to(&self, e: &Expr, f: Func) -> Result<Expr>;
    /// `(1 + I)*(fresnelc(arg) - I*fresnels(arg))` with `c = 1 + I`.
    fn fresnel_combo(&self, c: &Expr, arg: &Expr) -> Expr;
    /// `erf(z).rewrite(t)` for the targets shared by `erf`, `erfc` and
    /// `erf2` (`fresnels`, `fresnelc`, `meijerg`, `hyper`, `uppergamma`,
    /// `expint`).
    fn erf_rule(&self, z: &Expr, t: Func) -> Option<Expr>;
    /// `exp(z)*_eis(z)`-style helpers: `S.One - _erfs(z)*exp(-z**2)`.
    fn erf_tractable(&self, z: &Expr) -> Expr;
    /// `E1(x)`.
    fn e1(&self, x: &Expr) -> Expr;
    /// `TrigonometricIntegral._eval_rewrite_as_expint(z)`.
    /// Whether the short forms with `exp_polar` hold for `z`: it is positive,
    /// or a point of the Riemann surface of the logarithm.
    fn on_main_sheet(&self, z: &Expr) -> bool;
    /// `(log(z) - log(1/z))/2 - log(-z)`: what `Ei(z)` and `-E1(-z)` differ by.
    fn minus_logarithms(&self, z: &Expr) -> Expr;
    fn trig_integral_as_principal_expint(&self, f: Func, z: &Expr) -> Expr;
    fn trig_integral_as_expint(&self, f: Func, z: &Expr) -> Expr;
    /// `Integral(f, (t, a, b))` with `t` a dummy named after
    /// `uniquely_named_symbol('t', args)`.
    fn integral_rw(
        &self,
        args: &[Expr],
        f: impl Fn(&Expr) -> Expr,
        a: Expr,
        b: Expr,
    ) -> Result<Expr>;
    /// The rule of a special function (or of `zeta` and `catalan` for
    /// the targets of this module) for `t`, applied to the (rewritten)
    /// arguments `args`.
    fn special_rewrite(&self, e: &Expr, f: Func, args: &[Expr], t: Target) -> Result<Option<Expr>>;
    /// `e.rewrite('tractable', deep=True, limitvar=x)` of the special
    /// functions with a `limitvar` rule (`erf` at `-oo`), for gruntz: the
    /// rule applied to the rewritten arguments `new`.
    fn special_tractable_limitvar(
        &self,
        e: &Expr,
        new: &[Expr],
        limitvar: &Expr,
    ) -> Result<Option<Expr>>;
}

impl RewriteContextInternal for crate::Context {
    fn rewrite_special_to(&self, e: &Expr, f: Func) -> Option<Expr> {
        self.rewrite_deep_to(e, f).ok()
    }
    fn rewrite_deep_to(&self, e: &Expr, f: Func) -> Result<Expr> {
        let t = Target::from_name(f.name()).unwrap_or(Target::Fn(f));
        self.rewrite(e, t)
    }
    fn fresnel_combo(&self, c: &Expr, arg: &Expr) -> Expr {
        let i = self.i_unit();
        let t = self.sub_(
            &self.sf1(Func::Fresnelc, arg),
            &self.m2(&i, &self.sf1(Func::Fresnels, arg)),
        );
        self.m2(c, &t)
    }
    fn erf_rule(&self, z: &Expr, t: Func) -> Option<Expr> {
        let one = self.one();
        let i = self.i_unit();
        Some(match t {
            Func::Fresnels | Func::Fresnelc => {
                let arg = self.div_(&self.m2(&self.sub_(&one, &i), z), &self.sqrt_pi());
                self.fresnel_combo(&self.a2(&one, &i), &arg)
            }
            // z/sqrt(pi)*meijerg([S.Half], [], [0], [Rational(-1, 2)], z**2)
            Func::Meijerg => {
                let g = self.meijerg_(
                    vec![self.half()],
                    vec![],
                    vec![self.zero()],
                    vec![self.ratq(-1, 2)],
                    &self.sqr(z),
                );
                self.m2(&self.div_(z, &self.sqrt_pi()), &g)
            }
            // 2*z/sqrt(pi)*hyper([S.Half], [3*S.Half], -z**2)
            Func::Hyper => {
                let h = self.hyper_(
                    vec![self.half()],
                    vec![self.ratq(3, 2)],
                    &self.neg_(&self.sqr(z)),
                );
                self.m2(&self.div_(&self.m2(&self.int(2), z), &self.sqrt_pi()), &h)
            }
            // sqrt(z**2)/z*(S.One - uppergamma(S.Half, z**2)/sqrt(pi))
            Func::Uppergamma => {
                let z2 = self.sqr(z);
                let u = self.div_(
                    &self.sf2(Func::Uppergamma, &self.half(), &z2),
                    &self.sqrt_pi(),
                );
                self.m2(&self.div_(&self.sqrt1(&z2), z), &self.sub_(&one, &u))
            }
            // sqrt(z**2)/z - z*expint(S.Half, z**2)/sqrt(pi)
            Func::Expint => {
                let z2 = self.sqr(z);
                let e = self.sf2(Func::Expint, &self.half(), &z2);
                self.sub_(
                    &self.div_(&self.sqrt1(&z2), z),
                    &self.div_(&self.m2(z, &e), &self.sqrt_pi()),
                )
            }
            Func::Erfc => self.sub_(&one, &self.sf1(Func::Erfc, z)),
            Func::Erfi => self.neg_(&self.m2(&i, &self.sf1(Func::Erfi, &self.m2(&i, z)))),
            _ => return None,
        })
    }
    fn erf_tractable(&self, z: &Expr) -> Expr {
        let e = self.exp1(&self.neg_(&self.sqr(z)));
        self.sub_(&self.one(), &self.m2(&self.sf1(Func::Erfs, z), &e))
    }
    fn e1(&self, x: &Expr) -> Expr {
        self.sf2(Func::Expint, &self.one(), x)
    }
    fn on_main_sheet(&self, z: &Expr) -> bool {
        use crate::assume::{Fact, ask};
        [Fact::Positive, Fact::Polar]
            .iter()
            .any(|&fact| ask(z, fact) == Some(true))
            || partly_polar(z)
    }
    fn minus_logarithms(&self, z: &Expr) -> Expr {
        let log = |e: &Expr| self.sf1(Func::Log, e);
        let half = self.div_(
            &self.sub_(&log(z), &log(&self.div_(&self.one(), z))),
            &self.int(2),
        );
        self.sub_(&half, &log(&self.neg_(z)))
    }
    /// The same with arguments on the principal branch. `E1(z) + log(z)` is
    /// entire, so `E1(-z)` with logarithms holds on the whole plane.
    fn trig_integral_as_principal_expint(&self, f: Func, z: &Expr) -> Expr {
        let i = self.i_unit();
        let turned = match f {
            Func::Si | Func::Ci => self.m2(&i, z),
            _ => z.clone(),
        };
        let back = self.neg_(&turned);
        let log = |e: &Expr| self.sf1(Func::Log, e);
        let odd = matches!(f, Func::Si | Func::Shi);
        let (first, second) = (self.e1(&turned), self.e1(&back));
        let mut terms = if odd {
            vec![
                first,
                self.neg_(&second),
                log(&turned),
                self.neg_(&log(&back)),
            ]
        } else {
            vec![
                self.neg_(&first),
                self.neg_(&second),
                self.neg_(&log(&turned)),
                self.neg_(&log(&back)),
            ]
        };
        if !odd {
            // `Ci(z) - log(z)` and `Chi(z) - log(z)` are entire.
            terms.push(self.m2(&self.int(2), &log(z)));
        }
        let half = self.div_(&self.add_(terms), &self.int(2));
        if f == Func::Si {
            self.div_(&half, &i)
        } else {
            half
        }
    }
    fn trig_integral_as_expint(&self, f: Func, z: &Expr) -> Expr {
        if !self.on_main_sheet(z) {
            return self.trig_integral_as_principal_expint(f, z);
        }
        let i = self.i_unit();
        let pl = |x: &Expr| self.polar_lift_(x);
        let two = self.int(2);
        match f {
            // pi/2 + (E1(polar_lift(I)*z) - E1(polar_lift(-I)*z))/2/I
            Func::Si => {
                let d = self.sub_(
                    &self.e1(&self.m2(&pl(&i), z)),
                    &self.e1(&self.m2(&pl(&self.neg_(&i)), z)),
                );
                self.a2(
                    &self.div_(&self.pi_(), &two),
                    &self.div_(&self.div_(&d, &two), &i),
                )
            }
            // -(E1(polar_lift(I)*z) + E1(polar_lift(-I)*z))/2
            Func::Ci => {
                let s = self.a2(
                    &self.e1(&self.m2(&pl(&i), z)),
                    &self.e1(&self.m2(&pl(&self.neg_(&i)), z)),
                );
                self.neg_(&self.div_(&s, &two))
            }
            // (E1(z) - E1(exp_polar(I*pi)*z))/2 - I*pi/2
            Func::Shi => {
                let d = self.sub_(
                    &self.e1(z),
                    &self.e1(&self.m2(&self.exp_polar_(&self.i_pi()), z)),
                );
                self.sub_(&self.div_(&d, &two), &self.div_(&self.i_pi(), &two))
            }
            // -I*pi/2 - (E1(z) + E1(exp_polar(I*pi)*z))/2
            _ => {
                let s = self.a2(
                    &self.e1(z),
                    &self.e1(&self.m2(&self.exp_polar_(&self.i_pi()), z)),
                );
                self.sub_(
                    &self.neg_(&self.div_(&self.i_pi(), &two)),
                    &self.div_(&s, &two),
                )
            }
        }
    }
    fn integral_rw(
        &self,
        args: &[Expr],
        f: impl Fn(&Expr) -> Expr,
        a: Expr,
        b: Expr,
    ) -> Result<Expr> {
        let tup = self.tup(args.to_vec());
        let name = self.uniquely_named_symbol("t", &tup);
        let Node::Symbol(s) = name.node() else {
            unreachable!("a symbol")
        };
        let t = self.new_dummy(Some(s.name()), &[]);
        let lim = self.tup(vec![t.clone(), a, b]);
        self.limits_new_(Compound::Integral, &f(&t), vec![lim], 1)
    }
    fn special_rewrite(&self, e: &Expr, f: Func, args: &[Expr], t: Target) -> Result<Option<Expr>> {
        use Func as F;
        match f {
            f if f.is_bessel() || matches!(f, F::BesseliTractable | F::BesselkTractable) => {
                return self.bessel_rewrite(e, f, args, t);
            }
            F::Airyai | F::Airybi | F::Airyaiprime | F::Airybiprime => {
                return Ok(match t {
                    Target::Fn(g) => self.airy_rewrite(f, &args[0], g),
                    _ => None,
                });
            }
            F::Marcumq => {
                return Ok(match t {
                    Target::Fn(F::Besseli) => self.marcumq_as_besseli(&args[0], &args[1], &args[2]),
                    Target::Integral => {
                        Some(self.marcumq_rewrite_as(&args[0], &args[1], &args[2], false, None)?)
                    }
                    _ => None,
                });
            }
            F::EllipticK | F::EllipticF | F::EllipticE | F::EllipticPi => {
                return self.elliptic_rewrite(f, args, t);
            }
            F::Subfactorial => return self.subfactorial_rewrite(&args[0], t),
            F::SingularityFunction => return self.singularity_rewrite(args, t),
            F::Ynm => return self.ynm_rewrite(e, args, t),
            F::Digamma | F::Trigamma => return Ok(self.digamma_rewrite(f, &args[0], t)),
            F::Rem
            | F::LeviCivita
            | F::Znm
            | F::Multigamma
            | F::Mathieus
            | F::Mathieuc
            | F::Mathieusprime
            | F::Mathieucprime => return Ok(None),
            _ => {}
        }
        let one = self.one();
        let i = self.i_unit();
        let pi = self.pi_();
        let tf = match t {
            Target::Fn(g) => Some(g),
            Target::Exp => Some(F::Exp),
            Target::Log => None,
            Target::Gamma { .. } => Some(F::Gamma),
            Target::Zeta => Some(F::Zeta),
            Target::Genocchi => Some(F::Genocchi),
            Target::Bernoulli => Some(F::Bernoulli),
            _ => None,
        };
        let z = &args[0];
        let r = match (f, t, tf) {
            (F::Erf, Target::Tractable, _) => self.erf_tractable(z),
            (F::Erf, _, Some(g)) => match self.erf_rule(z, g) {
                Some(r) => r,
                None => return Ok(None),
            },
            (F::Erfc, Target::Tractable, _) | (F::Erfi, Target::Tractable, _) => {
                let r = self.rewrite_deep_to(e, F::Erf)?;
                self.rewrite(&r, Target::Tractable)?
            }
            (F::Erfc, _, Some(F::Erf)) => self.sub_(&one, &self.sf1(F::Erf, z)),
            // S.One + I*erfi(I*z)
            (F::Erfc, _, Some(F::Erfi)) => {
                self.a2(&one, &self.m2(&i, &self.sf1(F::Erfi, &self.m2(&i, z))))
            }
            (
                F::Erfc,
                _,
                Some(g @ (F::Fresnels | F::Fresnelc | F::Meijerg | F::Hyper | F::Uppergamma)),
            ) => self.sub_(&one, &self.erf_rule(z, g).expect("a rule")),
            // S.One - sqrt(z**2)/z + z*expint(S.Half, z**2)/sqrt(pi)
            (F::Erfc, _, Some(F::Expint)) => {
                let z2 = self.sqr(z);
                let ex = self.sf2(F::Expint, &self.half(), &z2);
                self.add_(vec![
                    one.clone(),
                    self.neg_(&self.div_(&self.sqrt1(&z2), z)),
                    self.div_(&self.m2(z, &ex), &self.sqrt_pi()),
                ])
            }
            // erfi
            (F::Erfi, _, Some(F::Erf)) => {
                self.neg_(&self.m2(&i, &self.sf1(F::Erf, &self.m2(&i, z))))
            }
            (F::Erfi, _, Some(F::Erfc)) => {
                self.sub_(&self.m2(&i, &self.sf1(F::Erfc, &self.m2(&i, z))), &i)
            }
            (F::Erfi, _, Some(F::Fresnels | F::Fresnelc)) => {
                let arg = self.div_(&self.m2(&self.a2(&one, &i), z), &self.sqrt_pi());
                self.fresnel_combo(&self.sub_(&one, &i), &arg)
            }
            (F::Erfi, _, Some(F::Meijerg)) => {
                let g = self.meijerg_(
                    vec![self.half()],
                    vec![],
                    vec![self.zero()],
                    vec![self.ratq(-1, 2)],
                    &self.neg_(&self.sqr(z)),
                );
                self.m2(&self.div_(z, &self.sqrt_pi()), &g)
            }
            (F::Erfi, _, Some(F::Hyper)) => {
                let h = self.hyper_(vec![self.half()], vec![self.ratq(3, 2)], &self.sqr(z));
                self.m2(&self.div_(&self.m2(&self.int(2), z), &self.sqrt_pi()), &h)
            }
            // sqrt(-z**2)/z*(uppergamma(S.Half, -z**2)/sqrt(pi) - S.One)
            (F::Erfi, _, Some(F::Uppergamma)) => {
                let mz2 = self.neg_(&self.sqr(z));
                let u = self.div_(
                    &self.sf2(F::Uppergamma, &self.half(), &mz2),
                    &self.sqrt_pi(),
                );
                self.m2(&self.div_(&self.sqrt1(&mz2), z), &self.sub_(&u, &one))
            }
            // PR #30353: agree with the uppergamma rewrite on principal
            // branches; the algebraic term has a minus sign.
            (F::Erfi, _, Some(F::Expint)) => {
                let mz2 = self.neg_(&self.sqr(z));
                let ex = self.sf2(F::Expint, &self.half(), &mz2);
                self.sub_(
                    &self.neg_(&self.div_(&self.sqrt1(&mz2), z)),
                    &self.div_(&self.m2(z, &ex), &self.sqrt_pi()),
                )
            }
            // erf2
            (F::Erf2, _, Some(g)) => {
                let (x, y) = (&args[0], &args[1]);
                match g {
                    F::Erf => self.sub_(&self.sf1(F::Erf, y), &self.sf1(F::Erf, x)),
                    F::Erfc => self.sub_(&self.sf1(F::Erfc, x), &self.sf1(F::Erfc, y)),
                    F::Erfi => {
                        let d = self.sub_(
                            &self.sf1(F::Erfi, &self.m2(&i, x)),
                            &self.sf1(F::Erfi, &self.m2(&i, y)),
                        );
                        self.m2(&i, &d)
                    }
                    F::Uppergamma => {
                        let part = |v: &Expr| {
                            let v2 = self.sqr(v);
                            let u = self
                                .div_(&self.sf2(F::Uppergamma, &self.half(), &v2), &self.sqrt_pi());
                            self.m2(&self.div_(&self.sqrt1(&v2), v), &self.sub_(&one, &u))
                        };
                        self.sub_(&part(y), &part(x))
                    }
                    F::Fresnels | F::Fresnelc | F::Meijerg | F::Hyper | F::Expint => {
                        let ry = self.rewrite(&self.sf1(F::Erf, y), t)?;
                        let rx = self.rewrite(&self.sf1(F::Erf, x), t)?;
                        self.sub_(&ry, &rx)
                    }
                    _ => return Ok(None),
                }
            }
            (F::Erfinv, _, Some(F::Erfcinv)) => self.sf1(F::Erfcinv, &self.sub_(&one, z)),
            (F::Erfcinv, _, Some(F::Erfinv)) => self.sf1(F::Erfinv, &self.sub_(&one, z)),
            (F::Erfs, Target::Intractable, _) => {
                // (S.One - erf(z))*exp(z**2)
                self.m2(
                    &self.sub_(&one, &self.sf1(F::Erf, z)),
                    &self.exp1(&self.sqr(z)),
                )
            }
            (F::Eis, Target::Intractable, _) => {
                self.m2(&self.exp1(&self.neg_(z)), &self.sf1(F::Ei, z))
            }
            // Ei
            (F::Ei, Target::Tractable, _) => self.m2(&self.exp1(z), &self.sf1(F::Eis, z)),
            (F::Ei, _, Some(g @ (F::Uppergamma | F::Expint))) if !self.on_main_sheet(z) => {
                let minus = self.neg_(z);
                let u = match g {
                    F::Expint => self.e1(&minus),
                    _ => self.sf2(F::Uppergamma, &self.zero(), &minus),
                };
                self.sub_(&self.minus_logarithms(z), &u)
            }
            (F::Ei, _, Some(F::Uppergamma)) => {
                let u = self.sf2(
                    F::Uppergamma,
                    &self.zero(),
                    &self.m2(&self.polar_lift_(&self.int(-1)), z),
                );
                self.sub_(&self.neg_(&u), &self.i_pi())
            }
            (F::Ei, _, Some(F::Expint)) => {
                let u = self.e1(&self.m2(&self.polar_lift_(&self.int(-1)), z));
                self.sub_(&self.neg_(&u), &self.i_pi())
            }
            (F::Ei, _, Some(F::LogIntegral)) => match func_args(z, F::Log) {
                Some(a) => self.sf1(F::LogIntegral, &a[0]),
                None => {
                    // li uses the principal logarithm. Outside the open
                    // strip, log(exp(z)) need not recover z.
                    let magnitude = self.sf1(F::Abs, &self.im_(z));
                    let in_strip =
                        self.relational(Compound::StrictLessThan, &magnitude, &self.pi_())?;
                    let candidate = self.sf1(F::LogIntegral, &self.exp1(z));
                    self.piecewise(
                        vec![
                            (candidate, in_strip),
                            (self.sf1(F::Ei, z), self.boolean(true)),
                        ],
                        true,
                    )
                }
            },
            (F::Ei, _, Some(F::Si | F::Ci | F::Shi | F::Chi)) => {
                let s = self.a2(&self.sf1(F::Shi, z), &self.sf1(F::Chi, z));
                // Chi includes the winding on an explicitly lifted sheet.
                // Only remove its jump for the ordinary negative-real Ei.
                if crate::assume::facts(z).negative() == Some(true)
                    && self.extract_branch_factor(z, true).1.is_zero()
                {
                    self.sub_(&s, &self.i_pi())
                } else {
                    s
                }
            }
            (F::Ei, Target::Integral, _) => self.integral_rw(
                &sympy_args(e),
                |t| self.div_(&self.pow_(&self.special(crate::expr::Special::E), t), t),
                self.neg_oo(),
                z.clone(),
            )?,
            // expint
            (F::Expint, _, Some(F::Uppergamma)) => {
                let (nu, x) = (&args[0], &args[1]);
                self.m2(
                    &self.pow_(x, &self.sub_(nu, &one)),
                    &self.sf2(F::Uppergamma, &self.sub_(&one, nu), x),
                )
            }
            (F::Expint, _, Some(F::Ei)) => {
                let (nu, x) = (&args[0], &args[1]);
                if is_int_one(nu) && !self.on_main_sheet(x) {
                    let minus = self.neg_(x);
                    let logarithms = self.minus_logarithms(&minus);
                    self.sub_(&logarithms, &self.sf1(F::Ei, &minus))
                } else if is_int_one(nu) {
                    // -Ei(z*exp_polar(-I*pi)) - I*pi
                    let a = self.m2(x, &self.exp_polar_(&self.neg_(&self.i_pi())));
                    self.sub_(&self.neg_(&self.sf1(F::Ei, &a)), &self.i_pi())
                } else if let Some(n) = as_int(nu).filter(|&n| n > 1) {
                    // DLMF, 8.19.7
                    let xx = self.neg_(&self.unpolarify_(x));
                    let fnm1 = self.fact_int(n - 1);
                    let e1 = self.rewrite_deep_to(&self.e1(x), F::Ei)?;
                    let sum = self.add_(
                        (0..n - 1)
                            .map(|k| {
                                self.m2(&self.fact_int(n - k - 2), &self.pow_(&xx, &self.int(k)))
                            })
                            .collect(),
                    );
                    self.a2(
                        &self.m2(&self.div_(&self.pow_(&xx, &self.int(n - 1)), &fnm1), &e1),
                        &self.m2(&self.div_(&self.exp1(&xx), &fnm1), &sum),
                    )
                } else {
                    e.clone()
                }
            }
            (F::Expint, _, Some(F::Si | F::Ci | F::Shi | F::Chi)) => {
                if !is_int_one(&args[0]) {
                    e.clone()
                } else {
                    self.sub_(&self.sf1(F::Shi, &args[1]), &self.sf1(F::Chi, &args[1]))
                }
            }
            (F::OwensT, Target::Integral, _) => {
                let a = sympy_args(e);
                let square = |x: &Expr| self.a2(&one, &self.sqr(x));
                let integral = self.integral_rw(
                    &a,
                    |t| {
                        let exponent = self.m2(&self.sqr(&a[0]), &square(t));
                        let exponent = self.div_(&exponent, &self.int(-2));
                        self.div_(&self.exp1(&exponent), &square(t))
                    },
                    self.zero(),
                    a[1].clone(),
                )?;
                self.div_(&integral, &self.m2(&self.int(2), &self.pi_()))
            }
            (F::Expint, Target::Integral, _) => {
                let a = sympy_args(e);
                let (n, x) = (a[0].clone(), a[1].clone());
                self.integral_rw(
                    &a,
                    |t| {
                        self.m2(
                            &self.pow_(t, &self.neg_(&n)),
                            &self.exp1(&self.neg_(&self.m2(t, &x))),
                        )
                    },
                    one.clone(),
                    self.oo(),
                )?
            }
            // li
            (F::LogIntegral, _, Some(F::OffsetLogIntegral)) => self.a2(
                &self.sf1(F::OffsetLogIntegral, z),
                &self.sf1(F::LogIntegral, &self.int(2)),
            ),
            (F::LogIntegral, _, Some(F::Ei)) => self.sf1(F::Ei, &self.log1(z)),
            (F::LogIntegral, _, Some(g))
                if matches!(
                    g,
                    F::Uppergamma | F::Si | F::Ci | F::Shi | F::Chi | F::Hyper | F::Meijerg
                ) =>
            {
                let lz = self.log1(z);
                // S.Half*(log(log(z)) - log(S.One/log(z)))
                let hl = self.m2(
                    &self.half(),
                    &self.sub_(&self.log1(&lz), &self.log1(&self.div_(&one, &lz))),
                );
                let nlz = self.neg_(&lz);
                match g {
                    F::Uppergamma => self.add_(vec![
                        self.neg_(&self.sf2(F::Uppergamma, &self.zero(), &nlz)),
                        hl,
                        self.neg_(&self.log1(&nlz)),
                    ]),
                    F::Si | F::Ci => {
                        let il = self.m2(&i, &lz);
                        self.add_(vec![
                            self.sf1(F::Ci, &il),
                            self.neg_(&self.m2(&i, &self.sf1(F::Si, &il))),
                            hl,
                            self.neg_(&self.log1(&il)),
                        ])
                    }
                    F::Shi | F::Chi => self.add_(vec![
                        self.sf1(F::Chi, &lz),
                        self.sf1(F::Shi, &lz),
                        // Ei(w) = Chi(w) + Shi(w), with the logarithmic
                        // branch correction (SymPy PR #30353).
                        self.neg_(&self.m2(
                            &self.half(),
                            &self.a2(&self.log1(&self.div_(&one, &lz)), &self.log1(&lz)),
                        )),
                    ]),
                    F::Hyper => {
                        let h = self.hyper_(
                            vec![one.clone(), one.clone()],
                            vec![self.int(2), self.int(2)],
                            &lz,
                        );
                        self.add_(vec![
                            self.m2(&lz, &h),
                            hl,
                            self.special(crate::expr::Special::EulerGamma),
                        ])
                    }
                    _ => {
                        let g = self.meijerg_(
                            vec![],
                            vec![one.clone()],
                            vec![self.zero(), self.zero()],
                            vec![],
                            &nlz,
                        );
                        self.add_(vec![self.neg_(&self.log1(&nlz)), hl, self.neg_(&g)])
                    }
                }
            }
            (F::LogIntegral, Target::Tractable, _) => self.m2(z, &self.sf1(F::Eis, &self.log1(z))),
            // Li
            (F::OffsetLogIntegral, _, Some(F::LogIntegral)) => self.sub_(
                &self.sf1(F::LogIntegral, z),
                &self.sf1(F::LogIntegral, &self.int(2)),
            ),
            (F::OffsetLogIntegral, Target::Tractable, _) => {
                let r = self.rewrite_deep_to(e, F::LogIntegral)?;
                self.rewrite(&r, Target::Tractable)?
            }
            // the trigonometric integrals
            (F::Si | F::Ci | F::Shi | F::Chi, _, Some(F::Expint)) => {
                self.trig_integral_as_expint(f, z)
            }
            (F::Si | F::Ci | F::Shi | F::Chi, _, Some(g @ (F::Ei | F::Uppergamma))) => {
                let r = self.trig_integral_as_expint(f, z);
                self.rewrite_deep_to(&r, g)?
            }
            (F::Si, Target::Integral, _) | (F::Si, _, Some(F::Sinc)) => self.integral_rw(
                &sympy_args(e),
                |t| self.sf1(F::Sinc, t),
                self.zero(),
                z.clone(),
            )?,
            // S.EulerGamma + log(z) - Integral((1-cos(t))/t, (t, 0, z))
            (F::Ci, Target::Integral, _) => {
                let int = self.integral_rw(
                    &sympy_args(e),
                    |t| self.div_(&self.sub_(&one, &self.sf1(F::Cos, t)), t),
                    self.zero(),
                    z.clone(),
                )?;
                self.add_(vec![
                    self.special(crate::expr::Special::EulerGamma),
                    self.log1(z),
                    self.neg_(&int),
                ])
            }
            // the Fresnel integrals
            (F::Fresnels | F::Fresnelc, _, Some(F::Erf)) => {
                let c = self.div_(&self.a2(&one, &i), &self.int(2));
                let cm = self.div_(&self.sub_(&one, &i), &self.int(2));
                let ea = self.sf1(
                    F::Erf,
                    &self.mul_(vec![c.clone(), self.sqrt_pi(), z.clone()]),
                );
                let eb = self.sf1(
                    F::Erf,
                    &self.mul_(vec![cm.clone(), self.sqrt_pi(), z.clone()]),
                );
                if f == F::Fresnels {
                    // (S.One + I)/4 * (erf(...) - I*erf(...))
                    let k = self.div_(&self.a2(&one, &i), &self.int(4));
                    self.m2(&k, &self.sub_(&ea, &self.m2(&i, &eb)))
                } else {
                    let k = self.div_(&self.sub_(&one, &i), &self.int(4));
                    self.m2(&k, &self.a2(&ea, &self.m2(&i, &eb)))
                }
            }
            (F::Fresnels | F::Fresnelc, _, Some(F::Hyper)) => {
                let arg = self.div_(
                    &self.neg_(&self.mul_(vec![self.sqr(&pi), self.pow_(z, &self.int(4))])),
                    &self.int(16),
                );
                if f == F::Fresnels {
                    let h = self.hyper_(
                        vec![self.ratq(3, 4)],
                        vec![self.ratq(3, 2), self.ratq(7, 4)],
                        &arg,
                    );
                    self.m2(
                        &self.div_(&self.m2(&pi, &self.pow_(z, &self.int(3))), &self.int(6)),
                        &h,
                    )
                } else {
                    let h = self.hyper_(
                        vec![self.ratq(1, 4)],
                        vec![self.half(), self.ratq(5, 4)],
                        &arg,
                    );
                    self.m2(z, &h)
                }
            }
            (F::Fresnels | F::Fresnelc, _, Some(F::Meijerg)) => {
                let arg = self.div_(
                    &self.neg_(&self.mul_(vec![self.sqr(&pi), self.pow_(z, &self.int(4))])),
                    &self.int(16),
                );
                if f == F::Fresnels {
                    // pi*z**(9/4)/(sqrt(2)*(z**2)**(3/4)*(-z)**(3/4))
                    //     * meijerg([], [1], [3/4], [1/4, 0], -pi**2*z**4/16)
                    let k = self.div_(
                        &self.m2(&pi, &self.pow_(z, &self.ratq(9, 4))),
                        &self.mul_(vec![
                            self.sqrt1(&self.int(2)),
                            self.pow_(&self.sqr(z), &self.ratq(3, 4)),
                            self.pow_(&self.neg_(z), &self.ratq(3, 4)),
                        ]),
                    );
                    let g = self.meijerg_(
                        vec![],
                        vec![one.clone()],
                        vec![self.ratq(3, 4)],
                        vec![self.ratq(1, 4), self.zero()],
                        &arg,
                    );
                    self.m2(&k, &g)
                } else {
                    // pi*z**(3/4)/(sqrt(2)*root(z**2, 4)*root(-z, 4))
                    //     * meijerg([], [1], [1/4], [3/4, 0], -pi**2*z**4/16)
                    let k = self.div_(
                        &self.m2(&pi, &self.pow_(z, &self.ratq(3, 4))),
                        &self.mul_(vec![
                            self.sqrt1(&self.int(2)),
                            self.pow_(&self.sqr(z), &self.ratq(1, 4)),
                            self.pow_(&self.neg_(z), &self.ratq(1, 4)),
                        ]),
                    );
                    let g = self.meijerg_(
                        vec![],
                        vec![one.clone()],
                        vec![self.ratq(1, 4)],
                        vec![self.ratq(3, 4), self.zero()],
                        &arg,
                    );
                    self.m2(&k, &g)
                }
            }
            (F::Fresnels | F::Fresnelc, Target::Integral, _) => {
                let g = if f == F::Fresnels { F::Sin } else { F::Cos };
                self.integral_rw(
                    &sympy_args(e),
                    |t| self.sf1(g, &self.div_(&self.m2(&pi, &self.sqr(t)), &self.int(2))),
                    self.zero(),
                    z.clone(),
                )?
            }
            // the incomplete gamma functions
            (F::Lowergamma, _, Some(F::Uppergamma)) => self.sub_(
                &self.sf1(F::Gamma, &args[0]),
                &self.sf2(F::Uppergamma, &args[0], &args[1]),
            ),
            (F::Lowergamma, _, Some(F::Expint)) => {
                let s = &args[0];
                let fs = crate::assume::facts(s);
                if fs.integer() == Some(true) && fs.nonpositive() == Some(true) {
                    e.clone()
                } else {
                    let r = self.rewrite_deep_to(e, F::Uppergamma)?;
                    self.rewrite_deep_to(&r, F::Expint)?
                }
            }
            (F::Uppergamma, _, Some(F::Lowergamma)) => self.sub_(
                &self.sf1(F::Gamma, &args[0]),
                &self.sf2(F::Lowergamma, &args[0], &args[1]),
            ),
            (F::Uppergamma, Target::Tractable, _) => self.sub_(
                &self.exp1(&self.sf1(F::LogGamma, &args[0])),
                &self.sf2(F::Lowergamma, &args[0], &args[1]),
            ),
            (F::Uppergamma, _, Some(F::Expint)) => {
                let (s, x) = (&args[0], &args[1]);
                self.m2(
                    &self.sf2(F::Expint, &self.sub_(&one, s), x),
                    &self.pow_(x, s),
                )
            }
            // the incomplete beta functions
            (F::Betainc | F::BetaincRegularized, _, Some(F::Hyper)) => {
                let (a, b, x1, x2) = (&args[0], &args[1], &args[2], &args[3]);
                let h = |x: &Expr| {
                    self.m2(
                        &self.pow_(x, a),
                        &self.hyper_(
                            vec![a.clone(), self.sub_(&one, b)],
                            vec![self.a2(a, &one)],
                            x,
                        ),
                    )
                };
                let r = self.div_(&self.sub_(&h(x2), &h(x1)), a);
                if f == F::Betainc {
                    r
                } else {
                    self.div_(&r, &self.sf2(F::Beta, a, b))
                }
            }
            (F::Betainc | F::BetaincRegularized, Target::Integral, _) => {
                let (a, b, x1, x2) = (&args[0], &args[1], &args[2], &args[3]);
                let integrand = |t: &Expr| {
                    self.m2(
                        &self.pow_(t, &self.sub_(a, &one)),
                        &self.pow_(&self.sub_(&one, t), &self.sub_(b, &one)),
                    )
                };
                let int = self.integral_rw(args, integrand, x1.clone(), x2.clone())?;
                if f == F::Betainc {
                    int
                } else {
                    let tup = self.tup(args.to_vec());
                    let Node::Symbol(s) = self.uniquely_named_symbol("t", &tup).node().clone()
                    else {
                        unreachable!("a symbol")
                    };
                    // the same dummy for both integrals
                    let Node::Compound(_, ia) = int.node() else {
                        return Ok(Some(int));
                    };
                    let t = tuple_first(&ia[1]);
                    let _ = s;
                    let lim = self.tup(vec![t.clone(), self.zero(), one.clone()]);
                    let den = self.limits_new_(Compound::Integral, &integrand(&t), vec![lim], 1)?;
                    self.div_(&int, &den)
                }
            }
            // polylog, lerchphi, zeta, dirichlet_eta
            (F::Polylog, _, Some(F::Lerchphi)) => {
                let (s, x) = (&args[0], &args[1]);
                self.m2(
                    x,
                    &self.sfn(F::Lerchphi, &[x.clone(), s.clone(), one.clone()]),
                )
            }
            (F::Lerchphi, _, Some(g @ (F::Zeta | F::Polylog))) => {
                // _eval_rewrite_helper: the expansion if it has the target
                match self.lerchphi_expand_func(e, &sympy_args(e)) {
                    Some(r) if has_func(&r, g) => r,
                    _ => e.clone(),
                }
            }
            (F::Zeta, _, Some(F::Lerchphi)) => {
                let a = args.get(1).cloned().unwrap_or_else(|| one.clone());
                self.sfn(F::Lerchphi, &[one.clone(), args[0].clone(), a])
            }
            (F::Zeta, _, Some(F::DirichletEta)) => {
                if args.get(1).is_some_and(|a| !is_int_one(a)) {
                    e.clone()
                } else {
                    let s = &sympy_args(e)[0];
                    let d = self.sub_(&one, &self.pow_(&self.int(2), &self.sub_(&one, s)));
                    self.div_(&self.sf1(F::DirichletEta, s), &d)
                }
            }
            (F::DirichletEta, _, Some(g @ (F::Zeta | F::Genocchi))) => {
                let s = &args[0];
                let a = args.get(1).cloned().unwrap_or_else(|| one.clone());
                let s_is_1 = self.relational(Compound::Equality, s, &one)?;
                let d = |x: &Expr| self.sf2(F::Polygamma, &self.zero(), x);
                let a1 = self.div_(&self.a2(&a, &one), &self.int(2));
                let two_pow = self.pow_(&self.int(2), &self.sub_(&one, s));
                let tr = self.boolean(true);
                if g == F::Zeta && is_int_one(&a) {
                    let v = self.m2(&self.sub_(&one, &two_pow), &self.sf1(F::Zeta, s));
                    self.piecewise(vec![(self.log1(&self.int(2)), s_is_1), (v, tr)], true)
                } else {
                    let l = self.add_(vec![self.log1(&self.int(2)), self.neg_(&d(&a)), d(&a1)]);
                    let v = if g == F::Zeta {
                        self.sub_(
                            &self.sf2(F::Zeta, s, &a),
                            &self.m2(&two_pow, &self.sf2(F::Zeta, s, &a1)),
                        )
                    } else {
                        let gn = self.sf2(F::Genocchi, &self.sub_(&one, s), &a);
                        self.div_(&gn, &self.m2(&self.int(2), &self.sub_(s, &one)))
                    };
                    self.piecewise(vec![(l, s_is_1), (v, tr)], true)
                }
            }
            // riemann_xi._eval_rewrite_as_zeta
            (F::RiemannXi, _, Some(F::Zeta)) => {
                let s = z;
                let s2 = self.div_(s, &self.int(2));
                let num = self.mul_(vec![
                    s.clone(),
                    self.sub_(s, &one),
                    self.sf1(F::Gamma, &s2),
                    self.sf1(F::Zeta, s),
                ]);
                self.div_(&num, &self.m2(&self.int(2), &self.pow_(&pi, &s2)))
            }
            // zeta._eval_rewrite_as_bernoulli
            (F::Zeta, _, Some(F::Bernoulli)) => {
                let s = z;
                let a = args.get(1).cloned().unwrap_or_else(|| one.clone());
                let fs = crate::assume::facts(s);
                if a.is_one()
                    && fs.integer() == Some(true)
                    && fs.nonnegative() == Some(true)
                    && fs.even() == Some(true)
                {
                    // -(2*pi*I)**s*bernoulli(s)/(2*factorial(s))
                    let p = self.pow_(&self.mul_(vec![self.int(2), pi.clone(), i.clone()]), s);
                    let num = self.mul_(vec![self.int(-1), p, self.sf1(F::Bernoulli, s)]);
                    self.div_(&num, &self.m2(&self.int(2), &self.sf1(F::Factorial, s)))
                } else {
                    let b = self.sf2(F::Bernoulli, &self.sub_(&one, s), &a);
                    self.div_(&b, &self.sub_(s, &one))
                }
            }
            // polygamma._eval_rewrite_as_harmonic
            (F::Polygamma, _, Some(F::Harmonic)) => {
                let (n, x) = (&args[0], &args[1]);
                let fnn = crate::assume::facts(n);
                if fnn.integer() != Some(true) {
                    return Ok(None);
                }
                let xm1 = self.sub_(x, &one);
                if fnn.zero() == Some(true) {
                    self.sub_(
                        &self.sf1(F::Harmonic, &xm1),
                        &self.special(crate::expr::Special::EulerGamma),
                    )
                } else {
                    let n1 = self.a2(n, &one);
                    let d = self.sub_(&self.sf1(F::Zeta, &n1), &self.sf2(F::Harmonic, &xm1, &n1));
                    self.mul_(vec![
                        self.pow_(&self.int(-1), &n1),
                        self.sf1(F::Factorial, n),
                        d,
                    ])
                }
            }
            // beta._eval_rewrite_as_Integral
            (F::Beta, Target::Integral, _) => {
                let a = sympy_args(e);
                let (x, y) = (
                    a[0].clone(),
                    a.get(1).cloned().unwrap_or_else(|| a[0].clone()),
                );
                self.integral_rw(
                    &[x.clone(), y.clone()],
                    |t| {
                        self.m2(
                            &self.pow_(t, &self.sub_(&x, &one)),
                            &self.pow_(&self.sub_(&one, t), &self.sub_(&y, &one)),
                        )
                    },
                    self.zero(),
                    one.clone(),
                )?
            }
            // catalan(n).rewrite(hyper): hyper([1 - n, -n], [2], 1)
            (F::Catalan, _, Some(F::Hyper)) => {
                let n = z;
                self.hyper_(
                    vec![self.sub_(&one, n), self.neg_(n)],
                    vec![self.int(2)],
                    &one,
                )
            }
            // sinc
            (F::Sinc, Target::Sin, _) => {
                let ne = self.relational(Compound::Unequality, z, &self.zero())?;
                let v = self.div_(&self.sf1(F::Sin, z), z);
                self.piecewise(vec![(v, ne), (one.clone(), self.boolean(true))], true)
            }
            // sinc(x).rewrite(jn): jn(0, x)
            (F::Sinc, _, Some(F::Jn)) => self.func_(F::Jn, vec![self.zero(), z.clone()]),
            _ => return Ok(None),
        };
        Ok(Some(r))
    }
    fn special_tractable_limitvar(
        &self,
        e: &Expr,
        new: &[Expr],
        limitvar: &Expr,
    ) -> Result<Option<Expr>> {
        let Node::Func(f, _) = e.node() else {
            return Ok(None);
        };
        match f {
            Func::Erf => {
                let z = &new[0];
                let lim = self.limit(z, limitvar, &self.oo(), "+")?;
                if is_neg_oo(&lim) {
                    // S.NegativeOne + _erfs(-z)*exp(-z**2)
                    let e2 = self.exp1(&self.neg_(&self.sqr(z)));
                    let t = self.m2(&self.sf1(Func::Erfs, &self.neg_(z)), &e2);
                    return Ok(Some(self.a2(&self.int(-1), &t)));
                }
                Ok(Some(self.erf_tractable(z)))
            }
            Func::Erfc | Func::Erfi => {
                let rebuilt = self.rebuild(e.node(), new.to_vec())?;
                let r = self.rewrite_deep_to(&rebuilt, Func::Erf)?;
                self.gruntz_tractable(&r, limitvar).map(Some)
            }
            // exp(z)*_eis(z) has no constant, and Ei(z) tends to I*pi or
            // -I*pi on a line above or below the negative axis.
            Func::Ei => {
                let z = &new[0];
                let im = self.im_(z);
                if crate::assume::facts(&im).zero() != Some(false)
                    || self.free_symbols(&im).contains(limitvar)
                {
                    return Ok(None);
                }
                let above = crate::assume::facts(&im).positive();
                if above.is_none()
                    || !is_neg_oo(&self.limit(&self.re_(z), limitvar, &self.oo(), "+")?)
                {
                    return Ok(None);
                }
                let turn = if above == Some(true) {
                    self.i_pi()
                } else {
                    self.neg_(&self.i_pi())
                };
                let decaying = self.m2(&self.exp1(z), &self.sf1(Func::Eis, z));
                Ok(Some(self.a2(&turn, &decaying)))
            }
            // For real z > 0: Shi(z) = (Ei(z) - Ei(-z))/2 and
            // Chi(z) = (Ei(z) + Ei(-z))/2, so at z -> +oo they inherit the
            // tractable form exp(z)*_eis(z) of Ei. Elsewhere there is no rule:
            // gruntz then declines instead of guessing their growth.
            Func::Shi | Func::Chi => {
                let z = &new[0];
                if crate::assume::facts(z).real() != Some(true) {
                    return Ok(None);
                }
                let lim = self.limit(z, limitvar, &self.oo(), "+")?;
                if lim != self.oo() {
                    return Ok(None);
                }
                let ep = self.sf1(Func::Ei, z);
                let em = self.sf1(Func::Ei, &self.neg_(z));
                let em = if *f == Func::Shi { self.neg_(&em) } else { em };
                let r = self.m2(&self.half(), &self.a2(&ep, &em));
                self.gruntz_tractable(&r, limitvar).map(Some)
            }
            _ => Ok(None),
        }
    }
}
