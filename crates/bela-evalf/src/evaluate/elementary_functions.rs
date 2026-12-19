//! Elementary polar/sinc numerical rules; not owned by the special provider.
use super::*;
use bela_mp::special::Num;

impl Evaluator<'_> {
    fn sinc_evalf(self, x: &Num, prec: i64) -> Option<Expr> {
        let wp = prec + 10;
        let v = match x {
            Num::R(m) => {
                if m.is_inf() {
                    MpNum::R(mp::mpf_div(&Mpf::one(), m, wp, RND).ok()?)
                } else if *m == Mpf::zero() {
                    MpNum::R(Mpf::one())
                } else {
                    let s = ef::mpf_sin(m, wp, RND);
                    MpNum::R(mp::mpf_div(&s, m, wp, RND).ok()?)
                }
            }
            Num::C(z) => {
                if z.0 == Mpf::zero() && z.1 == Mpf::zero() {
                    MpNum::C((Mpf::one(), Mpf::zero()))
                } else {
                    let s = mc::mpc_sin(z, wp, RND);
                    MpNum::C(mc::mpc_div(&s, z, wp, RND).ok()?)
                }
            }
        };
        Some(self.mpmath_expr(v.pos(prec), prec))
    }

    fn exp_polar_evalf(self, x: &Expr, prec: i64) -> Option<Expr> {
        let i = self.im_(x);
        let pi = self.special(Special::Pi);
        // `bad = (i <= -pi or i > pi)` inside `try ... except TypeError`,
        // then `if bad:`. These are actual comparisons, not finite-sign
        // facts: oo is not positive in the assumptions system, but it is
        // greater than pi. `or` makes the first comparison a bool (an
        // undecided relational raises the caught TypeError) and returns
        // the second as it is, so an undecided `i > pi` raises outside.
        let f = self.boolean(false);
        let t = self.boolean(true);
        let bad = match self.relational(kernel::Compound::LessThan, &i, &self.neg_(&pi)) {
            Ok(le) if le == f => {
                match self.relational(kernel::Compound::StrictGreaterThan, &i, &pi) {
                    Ok(gt) if gt == f => false,
                    Ok(gt) if gt == t => true,
                    Ok(gt) => {
                        kernel::build::defer_error(kernel::Error::RelationalTruth(gt));
                        return None;
                    }
                    Err(kernel::Error::Type(_)) => true,
                    Err(error) => {
                        kernel::build::defer_error(error);
                        return None;
                    }
                }
            }
            Ok(_) | Err(kernel::Error::Type(_) | kernel::Error::RelationalTruth(_)) => true,
            Err(error) => {
                kernel::build::defer_error(error);
                return None;
            }
        };
        if bad {
            return Some(self.intern(Node::Func(Func::ExpPolar, vec![x.clone()].into())));
        }
        let res = self.eval_evalf(&self.func_(Func::Exp, vec![x.clone()]), prec)?;
        if facts(&i).positive() == Some(true) && facts(&self.im_(&res)).negative() == Some(true) {
            return Some(self.re_(&res));
        }
        Some(res)
    }

    pub(super) fn elementary_function_evalf(
        self,
        f: Func,
        args: &[Expr],
        prec: i64,
    ) -> Option<Expr> {
        use Func as F;
        match f {
            // polar_lift._eval_evalf: self.args[0]._eval_evalf(prec)
            F::PolarLift => self.eval_evalf(&args[0], prec),
            F::ExpPolar => self.exp_polar_evalf(&args[0], prec),
            F::PeriodicArgument => {
                let Some(unbranched) = self.get_unbranched(&args[0]) else {
                    return Some(self.intern(Node::Func(f, args.to_vec().into())));
                };
                let ub = self.eval_evalf(&unbranched, prec)?;
                if matches!(args[1].node(), Node::Special(Special::Infinity)) {
                    return Some(ub);
                }
                let q = self.sub_(&self.div_(&ub, &args[1]), &self.rat(1.into(), 2.into()));
                let n = self.func_(F::Ceiling, vec![q]);
                let value = self.sub_(&ub, &self.mul_(vec![n, args[1].clone()]));
                self.eval_evalf(&value, prec)
            }
            F::PrincipalBranch => {
                let pa = self.func_(F::PeriodicArgument, args.to_vec());
                let p = self.eval_evalf(&pa, prec)?;
                let pi = self.special(Special::Pi);
                let abs_p = self.func_(F::Abs, vec![p.clone()]);
                let greater =
                    match self.relational(kernel::expr::Compound::StrictGreaterThan, &abs_p, &pi) {
                        Ok(value) => value,
                        Err(error) => {
                            kernel::build::defer_error(error);
                            return None;
                        }
                    };
                if greater == self.boolean(true) || p == self.neg_(&pi) {
                    return Some(self.intern(Node::Func(f, args.to_vec().into())));
                }
                let magnitude = self.func_(F::Abs, vec![args[0].clone()]);
                let phase = self.mul_(vec![self.imaginary_unit(), p]);
                let exponential = self.func_(F::Exp, vec![phase]);
                self.eval_evalf(&self.mul_(vec![magnitude, exponential]), prec)
            }
            F::Sinc => {
                let a = self.sp_function_args(args, prec + 5)?;
                self.sinc_evalf(&a[0], prec)
            }
            _ => None,
        }
    }
}
