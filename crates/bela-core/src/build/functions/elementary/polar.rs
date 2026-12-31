//! Polar numbers: `exp_polar` (`sympy/functions/elementary/exponential.py`),
//! `polar_lift`, `periodic_argument`, `principal_branch` and `unpolarify`
//! (`sympy/functions/elementary/complexes.py`), `Expr.extract_branch_factor`
//! (`sympy/core/expr.py`), and `sinc`
//! (`sympy/functions/elementary/trigonometric.py`).

use super::func_util::*;
use crate::assume::{facts, fuzzy_and, fuzzy_not, is_number};
use crate::expr::{Compound, Context, Expr, Func, Node};
use crate::order::sympy_args;
use crate::per_node::PerNode;
use crate::traverse::post_order;

/// Whether `e` has an `exp_polar`, `polar_lift` or `principal_branch`.
pub fn has_polar(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(|x| {
        matches!(
            x.node(),
            Node::Func(Func::ExpPolar | Func::PolarLift | Func::PrincipalBranch, _)
        )
    })
}

/// `e.is_polar`.
pub fn is_polar(e: &Expr) -> bool {
    crate::assume::ask(e, crate::assume::Fact::Polar) == Some(true)
}

/// `getattr(f, 'unbranched', False)` of the built-in functions.
pub(crate) fn unbranched(f: Func) -> bool {
    use Func::*;
    matches!(
        f,
        Gamma
            | Erf
            | Erfc
            | Erfi
            | Fresnels
            | Fresnelc
            | Re
            | Im
            | Abs
            | Exp
            | ExpPolar
            | Sin
            | Cos
            | Tan
            | Cot
            | Sec
            | Csc
            | Sinc
            | Sinh
            | Cosh
            | Tanh
            | Coth
            | Sech
            | Csch
            | Beta
            | Betainc
            | BetaincRegularized
    )
}

impl Context {
    /// `polar_lift(x)`.
    pub fn polar_lift_(&self, x: &Expr) -> Expr {
        self.sf1(Func::PolarLift, x)
    }

    /// `exp_polar(x)`.
    pub fn exp_polar_(&self, x: &Expr) -> Expr {
        self.sf1(Func::ExpPolar, x)
    }

    /// `exp_polar.eval`: none (`ExpBase` has no `eval`).
    pub(crate) fn eval_exp_polar(&self, _x: &Expr) -> Option<Expr> {
        None
    }

    /// `polar_lift.eval(arg)`.
    pub(crate) fn eval_polar_lift(&self, arg: &Expr) -> Option<Expr> {
        if is_number(arg) {
            let ar = self.sf1(Func::Arg, arg);
            let pi2 = self.div_(&self.pi_(), &self.int(2));
            if is_int_zero(&ar) || ar == pi2 || ar == self.neg_(&pi2) || ar == self.pi_() {
                let ia = self.m2(&self.i_unit(), &ar);
                return Some(self.m2(&self.exp_polar_(&ia), &self.sf1(Func::Abs, arg)));
            }
        }
        let args = match arg.node() {
            Node::Mul(_) => sympy_args(arg),
            _ => vec![arg.clone()],
        };
        let (mut included, mut excluded, mut positive) = (vec![], vec![], vec![]);
        for a in &args {
            if is_polar(a) {
                included.push(a.clone());
            } else if facts(a).positive() == Some(true) {
                positive.push(a.clone());
            } else {
                excluded.push(a.clone());
            }
        }
        if excluded.len() < args.len() {
            let mut ip = included.clone();
            ip.extend(positive.clone());
            if !excluded.is_empty() {
                let rest = self.polar_lift_(&self.mul_(excluded));
                return Some(self.m2(&self.mul_(ip), &rest));
            } else if !included.is_empty() {
                return Some(self.mul_(ip));
            } else {
                return Some(self.m2(&self.mul_(positive), &self.exp_polar_(&self.zero())));
            }
        }
        None
    }

    /// `periodic_argument._getunbranched(ar)`.
    #[doc(hidden)]
    pub fn get_unbranched(&self, ar: &Expr) -> Option<Expr> {
        let args = match ar.node() {
            Node::Mul(_) => sympy_args(ar),
            _ => vec![ar.clone()],
        };
        let mut terms = vec![];
        // The factors that are no polar numbers have one principal argument
        // together: that of `-a` for a negative `a` is 0 and not 2*pi, the sum
        // of those of -1 and `a`.
        let known = |a: &Expr| {
            !is_polar(a)
                && (crate::assume::is_number(a)
                    || facts(a).positive() == Some(true)
                    || facts(a).negative() == Some(true))
        };
        let (together, args): (Vec<Expr>, Vec<Expr>) = args.into_iter().partition(known);
        if !together.is_empty() {
            terms.push(self.sf1(Func::Arg, &self.mul_(together)));
        }
        for a in &args {
            if !is_polar(a) {
                terms.push(self.sf1(Func::Arg, a));
            } else if let Some(x) = func_args(a, Func::ExpPolar) {
                terms.push(self.as_real_imag_pub(&x[0]).ok()?.1);
            } else if let Node::Pow([b, x]) = a.node() {
                let (re, im) = self.as_real_imag_pub(x).ok()?;
                let ub = self.sf2(Func::PeriodicArgument, b, &self.oo());
                let l = self.log1(&self.sf1(Func::Abs, b));
                terms.push(self.a2(&self.m2(&re, &ub), &self.m2(&im, &l)));
            } else {
                let x = func_args(a, Func::PolarLift)?;
                terms.push(self.sf1(Func::Arg, &x[0]));
            }
        }
        Some(self.add_(terms))
    }

    /// `period >= 2*pi`, as a truth value (False when undecided).
    fn ge_2pi(&self, period: &Expr) -> bool {
        let d = self.sub_(period, &self.m2(&self.int(2), &self.pi_()));
        facts(&d).extended_nonnegative() == Some(true)
    }

    /// `periodic_argument.eval(ar, period)`.
    pub(crate) fn eval_periodic_argument(&self, ar: &Expr, period: &Expr) -> Option<Expr> {
        if facts(period).extended_positive() != Some(true) {
            return None;
        }
        if is_oo(period) {
            if let Some(a) = func_args(ar, Func::PrincipalBranch) {
                return Some(self.sfn(Func::PeriodicArgument, a));
            }
        }
        if let Some(a) = func_args(ar, Func::PolarLift) {
            if self.ge_2pi(period) {
                return Some(self.sf2(Func::PeriodicArgument, &a[0], period));
            }
        }
        if let Node::Mul(_) = ar.node() {
            let all = sympy_args(ar);
            let newargs: Vec<Expr> = all
                .iter()
                .filter(|x| facts(x).positive() != Some(true))
                .cloned()
                .collect();
            if newargs.len() != all.len() {
                return Some(self.sf2(Func::PeriodicArgument, &self.mul_(newargs), period));
            }
        }
        let unbranched = self.get_unbranched(ar)?;
        if post_order(std::slice::from_ref(&unbranched))
            .iter()
            .any(|x| {
                matches!(
                    x.node(),
                    Node::Func(Func::PeriodicArgument | Func::Atan2 | Func::Atan, _)
                )
            })
        {
            return None;
        }
        if is_oo(period) {
            return Some(unbranched);
        }
        let q = self.sub_(&self.div_(&unbranched, period), &self.half());
        let n = self.m2(&self.sf1(Func::Ceiling, &q), period);
        let has_ceiling = post_order(std::slice::from_ref(&n))
            .iter()
            .any(|x| matches!(x.node(), Node::Func(Func::Ceiling, _)));
        (!has_ceiling).then(|| self.sub_(&unbranched, &n))
    }

    /// `principal_branch.eval(x, period)`.
    pub(crate) fn eval_principal_branch(&self, x: &Expr, period: &Expr) -> Option<Expr> {
        if let Some(a) = func_args(x, Func::PolarLift) {
            return Some(self.sf2(Func::PrincipalBranch, &a[0], period));
        }
        if is_oo(period) {
            return Some(x.clone());
        }
        let has_pa = |e: &Expr| {
            post_order(std::slice::from_ref(e))
                .iter()
                .any(|n| matches!(n.node(), Node::Func(Func::PeriodicArgument, _)))
        };
        let ub = self.sf2(Func::PeriodicArgument, x, &self.oo());
        let barg = self.sf2(Func::PeriodicArgument, x, period);
        if ub != barg && !has_pa(&ub) && !has_pa(&barg) {
            let pl = self.polar_lift_(x);
            // pl.replace(polar_lift, mr): polar_lift(expr) of each
            // non-Symbol argument
            let pl = self.replace_polar_lift_args(&pl);
            let ub = self.sf2(Func::PeriodicArgument, &pl, &self.oo());
            let has_pl = post_order(std::slice::from_ref(&pl))
                .iter()
                .any(|n| matches!(n.node(), Node::Func(Func::PolarLift, _)));
            if !has_pl {
                let mut res = if ub != barg {
                    let d = self.m2(&self.i_unit(), &self.sub_(&barg, &ub));
                    self.m2(&self.exp_polar_(&d), &pl)
                } else {
                    pl
                };
                if !is_polar(&res) && !has_polar(&res) {
                    res = self.m2(&res, &self.exp_polar_(&self.zero()));
                }
                return Some(res);
            }
        }
        let (mut c, m) = if self.free_symbols(x).is_empty() {
            (x.clone(), vec![])
        } else {
            let syms: Vec<Expr> = self.free_symbols(x).into_iter().collect();
            let (c, m) = self.as_independent_syms(x, &syms);
            let m = match m.node() {
                Node::Mul(_) => sympy_args(&m),
                _ if m.is_one() => vec![],
                _ => vec![m],
            };
            (c, m)
        };
        let mut others = vec![];
        for y in m {
            if facts(&y).positive() == Some(true) {
                c = self.m2(&c, &y);
            } else {
                others.push(y);
            }
        }
        let arg = self.sf2(Func::PeriodicArgument, &c, period);
        if has_pa(&arg) {
            return None;
        }
        let mm = self.mul_(others.clone());
        let abs_c = self.sf1(Func::Abs, &c);
        if is_number(&arg) {
            let ua = self.sf2(Func::PeriodicArgument, &c, &self.oo());
            if ua != arg || (is_int_zero(&arg) && !others.is_empty() && !c.is_one()) {
                if is_int_zero(&arg) {
                    return Some(self.m2(&abs_c, &self.sf2(Func::PrincipalBranch, &mm, period)));
                }
                let ea = self.exp_polar_(&self.m2(&self.i_unit(), &arg));
                let pb = self.sf2(Func::PrincipalBranch, &self.m2(&ea, &mm), period);
                return Some(self.m2(&pb, &abs_c));
            }
            let half = self.div_(period, &self.int(2));
            let lt = facts(&self.sub_(&half, &self.sf1(Func::Abs, &arg))).positive() == Some(true);
            if (lt || arg == half) && others.is_empty() {
                let ea = self.exp_polar_(&self.m2(&arg, &self.i_unit()));
                return Some(self.m2(&ea, &abs_c));
            }
        }
        None
    }

    /// `pl.replace(polar_lift, mr)` of `principal_branch.eval`: each
    /// `polar_lift(expr)` becomes `polar_lift(polar_lift(expr))` unless
    /// `expr` is a Symbol, bottom up.
    fn replace_polar_lift_args(&self, e: &Expr) -> Expr {
        self.replace_polar_lift_in(e, &mut PerNode::default())
    }

    fn replace_polar_lift_in(&self, e: &Expr, known: &mut PerNode<Expr>) -> Expr {
        let args = sympy_args(e);
        if args.is_empty() {
            return e.clone();
        }
        if let Some(done) = known.get(e) {
            return done;
        }
        let dummies = crate::expr::dummy_count();
        let new: Vec<Expr> = args
            .iter()
            .map(|a| self.replace_polar_lift_in(a, known))
            .collect();
        let r = if new == args {
            e.clone()
        } else {
            self.rebuild(e.node(), new).unwrap_or_else(|_| e.clone())
        };
        // mr(expr): polar_lift(expr) of a non-Symbol, else the symbol
        let r = match func_args(&r, Func::PolarLift) {
            Some(a) if matches!(a[0].node(), Node::Symbol(_)) => a[0].clone(),
            Some(a) => self.polar_lift_(&a[0]),
            None => r,
        };
        known.keep_pure(e, &r, dummies);
        r
    }

    /// `unpolarify(eq)`.
    pub fn unpolarify_(&self, eq: &Expr) -> Expr {
        self.unpolarify_with(eq, false)
    }

    /// `unpolarify(eq, exponents_only=...)`.
    pub fn unpolarify_with(&self, eq: &Expr, exponents_only: bool) -> Expr {
        // Even without polar nodes, SymPy reconstructs unevaluated children
        // and applies the final substitutions. Both steps can change form.
        let mut eq = eq.clone();
        let mut res;
        loop {
            res = self.unpolarify_rec(&eq, exponents_only, exponents_only);
            if crate::build::deferred_error_pending() {
                return res;
            }
            if res == eq {
                break;
            }
            eq = res.clone();
        }
        // res.subs({exp_polar(0): 1, polar_lift(0): 0})
        let pairs = [
            (self.exp_polar_(&self.zero()), self.one()),
            (self.polar_lift_(&self.zero()), self.zero()),
        ];
        self.subs_map(&res, &pairs).unwrap_or_else(|error| {
            crate::build::defer_error(error);
            res
        })
    }

    /// `_unpolarify(eq, exponents_only, pause)`.
    fn unpolarify_rec(&self, eq: &Expr, exponents_only: bool, pause: bool) -> Expr {
        let args = sympy_args(eq);
        if args.is_empty() {
            return eq.clone();
        }
        let rec = |x: &Expr, p: bool| {
            crate::recursion::nested_or(|| x.clone(), || self.unpolarify_rec(x, exponents_only, p))
        };
        let rebuild = |new: Vec<Expr>| {
            self.rebuild(eq.node(), new).unwrap_or_else(|error| {
                crate::build::defer_error(error);
                eq.clone()
            })
        };
        if !pause {
            match eq.node() {
                Node::Func(Func::ExpPolar, a) => return self.exp1(&rec(&a[0], false)),
                Node::Func(Func::PrincipalBranch, a)
                    if a[1] == self.m2(&self.int(2), &self.pi_()) =>
                {
                    return rec(&a[0], false);
                }
                Node::Add(_) | Node::Mul(_) => {
                    // `eq.func(*args)` re-evaluates even unchanged
                    // arguments: `4*(1 + I/2)/5` (from a power of a
                    // Gaussian number) becomes `4/5 + 2*I/5`.
                    let new: Vec<Expr> = args.iter().map(|x| rec(x, false)).collect();
                    return rebuild(new);
                }
                Node::Compound(k, a) if k.is_boolean() => {
                    let relational = matches!(
                        k,
                        Compound::Equality
                            | Compound::Unequality
                            | Compound::StrictLessThan
                            | Compound::LessThan
                            | Compound::StrictGreaterThan
                            | Compound::GreaterThan
                    );
                    let eq_ne = matches!(k, Compound::Equality | Compound::Unequality);
                    if !relational || !eq_ne || a.iter().any(is_int_zero) {
                        return rebuild(args.iter().map(|x| rec(x, false)).collect());
                    }
                }
                Node::Func(Func::PolarLift, a) => return rec(&a[0], false),
                _ => {}
            }
        }
        if let Node::Pow([b, x]) = eq.node() {
            let expo = rec(x, false);
            let p = !(facts(&expo).integer() == Some(true) && !pause);
            let base = rec(b, p);
            return self.pow_(&base, &expo);
        }
        if let Node::Func(f, _) = eq.node() {
            if unbranched(*f) {
                return rebuild(args.iter().map(|x| rec(x, exponents_only)).collect());
            }
        }
        rebuild(args.iter().map(|x| rec(x, true)).collect())
    }

    /// `e.extract_branch_factor(allow_half)`: `(res, n)` with `e` equal to
    /// `res*exp_polar(2*pi*I*n)`.
    pub fn extract_branch_factor(&self, e: &Expr, allow_half: bool) -> (Expr, Expr) {
        // The incremental product below can distribute a coefficient over
        // an Add even when there is no exp_polar factor to extract.
        let mut n = self.zero();
        let mut res = self.one();
        let mut exps = vec![];
        for arg in self.make_mul_args(e) {
            match func_args(&arg, Func::ExpPolar) {
                Some(a) => exps.push(a[0].clone()),
                None => res = self.m2(&res, &arg),
            }
        }
        let mut piimult = self.zero();
        let mut extras = vec![];
        let ipi = self.m2(&self.pi_(), &self.i_unit());
        while let Some(x) = exps.pop() {
            if let Node::Add(_) = x.node() {
                exps.extend(sympy_args(&x));
                continue;
            }
            if let Node::Mul(_) = x.node() {
                if let Some(coeff) = self.as_coefficient_expr(&x, &ipi) {
                    piimult = self.a2(&piimult, &coeff);
                    continue;
                }
            }
            extras.push(x);
        }
        let (coeff, tail) = if is_number(&piimult) {
            (piimult.clone(), vec![])
        } else {
            let syms: Vec<Expr> = self.free_symbols(&piimult).into_iter().collect();
            let (c, t) = self.as_independent_syms(&piimult, &syms);
            (c, self.make_add_args(&t))
        };
        // round down to nearest multiple of 2
        let q = self.sub_(&self.div_(&coeff, &self.int(2)), &self.half());
        let branchfact = self.m2(&self.sf1(Func::Ceiling, &q), &self.int(2));
        n = self.a2(&n, &self.div_(&branchfact, &self.int(2)));
        let mut c = self.sub_(&coeff, &branchfact);
        if allow_half {
            if let Some(nc) = self.extract_additively(&c, &self.one()) {
                n = self.a2(&n, &self.half());
                c = nc;
            }
        }
        let mut parts = vec![c];
        parts.extend(tail.into_iter().filter(|t| !t.is_zero()));
        let newexp = self.a2(&self.m2(&ipi, &self.add_(parts)), &self.add_(extras));
        if !newexp.is_zero() {
            res = self.m2(&res, &self.exp_polar_(&newexp));
        }
        (res, n)
    }

    /// `e.as_coefficient(c)`: `e/c` when `c` divides `e` and the quotient
    /// has no `c` in it.
    pub(crate) fn as_coefficient_expr(&self, e: &Expr, c: &Expr) -> Option<Expr> {
        let r = self.extract_multiplicatively(e, c)?;
        let has = post_order(std::slice::from_ref(&r)).contains(c);
        (!r.is_zero() && !has).then_some(r)
    }

    /// `sinc.eval(arg)`.
    pub(crate) fn eval_sinc(&self, arg: &Expr) -> Option<Expr> {
        if facts(arg).zero() == Some(true) {
            return Some(self.one());
        }
        if is_number_class(arg) {
            if is_oo(arg) || is_neg_oo(arg) {
                return Some(self.zero());
            } else if is_nan(arg) {
                return Some(self.nan());
            }
        }
        if is_sp(arg, crate::expr::Special::ComplexInfinity) {
            return Some(self.nan());
        }
        if self.could_extract_minus_sign(arg) {
            return Some(self.sf1(Func::Sinc, &self.neg_(arg)));
        }
        let pc = self.pi_coeff_pub(arg)?;
        if facts(&pc).integer() == Some(true) {
            if fuzzy_not(facts(arg).zero()) == Some(true) {
                return Some(self.zero());
            }
        } else if facts(&self.m2(&self.int(2), &pc)).integer() == Some(true) {
            let p = self.pow_(&self.int(-1), &self.sub_(&pc, &self.half()));
            return Some(self.div_(&p, arg));
        }
        None
    }

    /// `sinc.fdiff`: `cos(x)/x - sin(x)/x**2`.
    pub(crate) fn sinc_fdiff(&self, x: &Expr, i: usize) -> Option<Expr> {
        (i == 0).then(|| {
            self.sub_(
                &self.div_(&self.sf1(Func::Cos, x), x),
                &self.div_(&self.sf1(Func::Sin, x), &self.sqr(x)),
            )
        })
    }

    /// `sinc._eval_is_zero`.
    pub(crate) fn sinc_is_zero(&self, x: &Expr) -> Option<bool> {
        if facts(x).infinite() == Some(true) {
            return Some(true);
        }
        let (rest, pi_mult) = self.peeloff_pi_pub(x);
        if facts(&rest).zero() == Some(true) {
            return fuzzy_and([facts(&pi_mult).integer(), facts(&pi_mult).nonzero()]);
        }
        if is_number_class(&rest) && facts(&pi_mult).integer() == Some(true) {
            return Some(false);
        }
        None
    }
}

/// The public entry points, for the bindings.
impl Context {
    /// `unpolarify(e, exponents_only=...)`.
    pub fn unpolarify(&self, e: &Expr, exponents_only: bool) -> crate::Result<Expr> {
        self.check(e)?;
        Ok(self.unpolarify_with(e, exponents_only))
    }

    /// `e.extract_branch_factor(allow_half)`.
    pub fn branch_factor(&self, e: &Expr, allow_half: bool) -> crate::Result<(Expr, Expr)> {
        self.check(e)?;
        Ok(self.extract_branch_factor(e, allow_half))
    }

    /// `e.is_polar`.
    pub fn is_polar(&self, e: &Expr) -> crate::Result<Option<bool>> {
        self.check(e)?;
        Ok(crate::assume::ask(e, crate::assume::Fact::Polar))
    }
}
