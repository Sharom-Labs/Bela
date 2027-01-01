//! Where the functions of one real variable are singular, and how they behave
//! there. One table for all functions: the points are the zeros of
//! expressions, and near them a function grows like `u**power*log(u)**logs`
//! for the vanishing expression `u`.

#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{facts, is_number};
use crate::error::Result;
use crate::expr::{Context, Expr, Func, Node};
use crate::traverse::has;

/// One singular point, or several, of a function.
pub(super) struct Singularity {
    /// The expression in the variable that is zero there.
    pub(super) vanishing: Expr,
    /// The exponents of `vanishing` and of its logarithm.
    pub(super) power: Expr,
    pub(super) logs: Expr,
    /// Whether the function is as large as that, and not only bounded by it.
    pub(super) exact: bool,
}

/// The singular points of a function in the range, and whether these are all.
pub(super) struct Behavior {
    pub(super) points: Vec<Singularity>,
    pub(super) complete: bool,
}

/// Of infinitely many poles, at most this many are tried.
const MOST_POLES: i64 = 1000;
const MOST_KEPT: usize = 40;

struct Table<'a> {
    c: &'a Context,
    x: &'a Expr,
    ends: [&'a Expr; 2],
    points: Vec<Singularity>,
    complete: bool,
}

impl Table<'_> {
    /// Like `u**power` where `u` is zero.
    fn power(&mut self, u: Expr, power: Expr) {
        self.add(u, power, self.c.zero(), true);
    }

    fn pole(&mut self, u: Expr) {
        self.power(u, self.c.int(-1));
    }

    fn logarithm(&mut self, u: Expr) {
        self.add(u, self.c.zero(), self.c.one(), true);
    }

    /// Finite where `u` is zero, but not smooth, or not defined by the
    /// general formula.
    fn finite(&mut self, u: Expr) {
        self.add(u, self.c.zero(), self.c.zero(), false);
    }

    fn add(&mut self, vanishing: Expr, power: Expr, logs: Expr, exact: bool) {
        if has(&vanishing, self.x) {
            self.points.push(Singularity {
                vanishing,
                power,
                logs,
                exact,
            });
        }
    }

    /// The function in `w` that is finite at `at` for a positive `rest`, has
    /// a logarithm there for `rest = 0`, and is like `(w - at)**rest` else.
    fn by_exponent(&mut self, u: Expr, rest: &Expr) {
        let known = facts(rest);
        if known.positive() == Some(true) {
            self.finite(u);
        } else if known.zero() == Some(true) {
            self.logarithm(u);
        } else if known.negative() == Some(true) {
            self.power(u, rest.clone());
        } else {
            self.complete = false;
        }
    }

    /// Singular at each of `first`, `first - step`, `first - 2*step`, ....
    fn at_each(&mut self, w: &Expr, first: Expr, step: i64, power: Expr, logs: Expr) {
        let c = self.c;
        let linear = c
            .linear_coeffs(w, std::slice::from_ref(self.x))
            .is_some_and(|line| line.iter().all(is_number));
        let mut range = None;
        if linear {
            let ends = self.ends.map(|end| c.subs_(w, self.x, end));
            if let [Ok(a), Ok(b)] = ends {
                range = match c.is_lt(&a, &b) {
                    Some(true) => Some((a, b)),
                    Some(false) => Some((b, a)),
                    None => None,
                };
            }
        }
        self.complete &= range.is_some();
        let mut kept = 0;
        for k in 0..MOST_POLES {
            let at = c.sub_(&first, &c.int(k * step));
            if let Some((low, high)) = &range {
                if c.is_lt(high, &at) == Some(true) {
                    continue;
                }
                if c.is_lt(&at, low) == Some(true) {
                    return;
                }
            }
            if kept == MOST_KEPT {
                break;
            }
            kept += 1;
            self.add(c.sub_(w, &at), power.clone(), logs.clone(), true);
        }
        self.complete = false;
    }

    fn poles_at_each(&mut self, w: &Expr, first: i64, step: i64) {
        let c = self.c;
        self.at_each(w, c.int(first), step, c.int(-1), c.zero());
    }

    /// A Bessel function of the second or third kind: singular at zero.
    fn second_kind(&mut self, order: &Expr, w: &Expr) {
        let known = facts(order);
        if known.zero() == Some(true) {
            self.logarithm(w.clone());
        } else if known.positive() == Some(true) {
            self.power(w.clone(), self.c.neg_(order));
        } else if known.integer() == Some(true) && known.negative() == Some(true) {
            self.power(w.clone(), order.clone());
        } else {
            self.complete = false;
        }
    }

    /// The incomplete elliptic integrals: `m*sin(z)**2 = 1`.
    fn elliptic(&self, z: &Expr, m: &Expr) -> Expr {
        let c = self.c;
        let sine = c.func_(Func::Sin, vec![z.clone()]);
        c.sub_(&c.mul_(vec![m.clone(), c.pow_(&sine, &c.int(2))]), &c.one())
    }

    fn function(&mut self, kind: Func, a: &[Expr], is_real: &dyn Fn(&Expr) -> bool) -> Result<()> {
        let c = self.c;
        let one = c.one();
        let moves: Vec<bool> = a.iter().map(|e| has(e, self.x)).collect();
        // The functions below are given for parameters without the variable.
        let only = |k: usize| {
            moves
                .iter()
                .enumerate()
                .all(|(j, moves)| *moves == (j == k))
        };
        let integer = |e: &Expr| facts(e).integer() == Some(true);
        let natural = |e: &Expr| integer(e) && facts(e).nonnegative() == Some(true);
        let positive = |e: &Expr| facts(e).positive() == Some(true);
        match (kind, a) {
            // Entire functions.
            (
                Func::Exp
                | Func::Sin
                | Func::Cos
                | Func::Sinh
                | Func::Cosh
                | Func::Erf
                | Func::Erfc
                | Func::Erfi
                | Func::Erf2
                | Func::Si
                | Func::Shi
                | Func::Fresnels
                | Func::Fresnelc
                | Func::Airyai
                | Func::Airybi
                | Func::Airyaiprime
                | Func::Airybiprime
                | Func::Fibonacci
                | Func::Lucas
                | Func::DirichletEta,
                _,
            ) if kind != Func::DirichletEta || a.len() == 1 => {}
            (
                Func::Mathieus | Func::Mathieuc | Func::Mathieusprime | Func::Mathieucprime,
                [_, _, _],
            ) if only(2) => {}
            // Entire, but the formula is not: the value there is its limit.
            (Func::Sinc, [w]) => self.finite(w.clone()),
            (Func::RiemannXi, [w]) => {
                self.finite(w.clone());
                self.finite(c.sub_(w, &one));
            }
            // Smooth on the real line.
            (Func::Atan | Func::Asinh | Func::Tanh | Func::Sech, [w]) => {
                self.complete &= is_real(w);
            }
            // Elementary functions.
            (Func::Log, [w]) => self.logarithm(w.clone()),
            (Func::Abs | Func::Sign | Func::Arg | Func::Heaviside, [w, ..]) => {
                self.finite(w.clone());
                self.complete &= is_real(w);
            }
            (Func::Tan | Func::Sec, [w]) => self.pole(c.func_(Func::Cos, vec![w.clone()])),
            (Func::Cot | Func::Csc, [w]) => self.pole(c.func_(Func::Sin, vec![w.clone()])),
            (Func::Coth | Func::Csch, [w]) => {
                self.pole(w.clone());
                self.complete &= is_real(w);
            }
            (Func::Asin | Func::Acos | Func::Acosh, [w]) => {
                self.finite(c.sub_(w, &one));
                self.finite(c.add2_(w, &one));
            }
            (Func::Atanh | Func::Acoth, [w]) => {
                self.logarithm(c.sub_(w, &one));
                self.logarithm(c.add2_(w, &one));
                if kind == Func::Acoth {
                    self.finite(w.clone());
                }
            }
            (Func::Acot, [w]) => {
                self.finite(w.clone());
                self.complete &= is_real(w);
            }
            (Func::Asec | Func::Acsc | Func::Asech, [w]) => {
                self.logarithm(w.clone());
                self.finite(c.sub_(w, &one));
                self.finite(c.add2_(w, &one));
            }
            (Func::Acsch, [w]) => {
                self.logarithm(w.clone());
                self.complete &= is_real(w);
            }
            // The gamma function and its relatives.
            (Func::Gamma, [w]) => self.poles_at_each(w, 0, 1),
            (Func::Factorial, [w]) => self.poles_at_each(w, -1, 1),
            (Func::Factorial2, [w]) => self.poles_at_each(w, -2, 2),
            (Func::Digamma, [w]) => self.poles_at_each(w, 0, 1),
            (Func::Trigamma, [w]) => self.at_each(w, c.zero(), 1, c.int(-2), c.zero()),
            (Func::Harmonic, [w]) => self.poles_at_each(w, -1, 1),
            (Func::Harmonic, [w, m]) if only(0) && integer(m) && positive(m) => {
                self.at_each(w, c.int(-1), 1, c.neg_(m), c.zero());
            }
            (Func::LogGamma, [w]) => self.at_each(w, c.zero(), 1, c.zero(), one),
            (Func::Polygamma, [n, w]) if only(1) && natural(n) => {
                let power = c.neg_(&c.add2_(n, &one));
                self.at_each(w, c.zero(), 1, power, c.zero());
            }
            (Func::Catalan, [w]) => {
                let first = c.div_(&c.int(-1), &c.int(2));
                self.at_each(w, first, 1, c.int(-1), c.zero());
            }
            (Func::Uppergamma, [s, w]) if only(1) => self.by_exponent(w.clone(), s),
            (Func::Uppergamma, [_, w]) if only(0) && positive(w) => {}
            (Func::Lowergamma, [s, w]) if only(1) => {
                if positive(s) {
                    self.finite(w.clone());
                } else if facts(s).negative() == Some(true) && facts(s).integer() == Some(false) {
                    self.power(w.clone(), s.clone());
                } else {
                    self.complete = false;
                }
            }
            (Func::Lowergamma, [s, w]) if only(0) && positive(w) => self.poles_at_each(s, 0, 1),
            // The zeta function and its relatives.
            (Func::Zeta, [s]) => self.pole(c.sub_(s, &one)),
            (Func::Zeta, [s, w]) if only(0) && positive(w) => self.pole(c.sub_(s, &one)),
            (Func::Zeta, [s, w]) if only(1) && integer(s) && positive(&c.sub_(s, &one)) => {
                self.at_each(w, c.zero(), 1, c.neg_(s), c.zero());
            }
            (Func::Polylog, [s, w]) if only(1) => {
                self.by_exponent(c.sub_(w, &one), &c.sub_(s, &one));
            }
            // That of `atan(a)`.
            (Func::OwensT, [_, a]) => {
                self.logarithm(c.add2_(&one, &c.pow_(a, &c.int(2))));
                self.complete &= is_real(a);
            }
            // Exponential integrals.
            (Func::Ei | Func::Ci | Func::Chi, [w]) => self.logarithm(w.clone()),
            (Func::Expint, [n, w]) if only(1) => self.by_exponent(w.clone(), &c.sub_(n, &one)),
            (Func::LogIntegral | Func::OffsetLogIntegral, [w]) => {
                self.finite(w.clone());
                self.logarithm(c.sub_(w, &one));
            }
            // `erfinv(1 - u)` is like `sqrt(-log(u))`.
            (Func::Erfinv | Func::Erfcinv, [w]) => {
                let half = c.div_(&one, &c.int(2));
                let ends = if kind == Func::Erfinv {
                    [-1, 1]
                } else {
                    [0, 2]
                };
                for end in ends {
                    self.add(c.sub_(w, &c.int(end)), c.zero(), half.clone(), true);
                }
            }
            (Func::LambertW, [w]) => {
                self.finite(c.add2_(
                    &c.mul_(vec![c.special(crate::expr::Special::E), w.clone()]),
                    &one,
                ));
            }
            (Func::LambertW, [w, branch]) if only(0) && facts(branch).zero() == Some(false) => {
                self.logarithm(w.clone());
                self.finite(c.add2_(
                    &c.mul_(vec![c.special(crate::expr::Special::E), w.clone()]),
                    &one,
                ));
            }
            // Bessel functions.
            (Func::Besselj | Func::Besseli, [n, w]) if only(1) => {
                if facts(n).nonnegative() == Some(true) || integer(n) {
                    self.finite(w.clone());
                } else if facts(n).negative() == Some(true) {
                    self.power(w.clone(), n.clone());
                } else {
                    self.complete = false;
                }
            }
            (Func::Bessely | Func::Besselk | Func::Hankel1 | Func::Hankel2, [n, w]) if only(1) => {
                self.second_kind(n, w);
            }
            (Func::Jn, [n, w]) if only(1) && integer(n) => {
                if natural(n) {
                    self.finite(w.clone());
                } else {
                    self.power(w.clone(), n.clone());
                }
            }
            (Func::Yn | Func::Hn1 | Func::Hn2, [n, w]) if only(1) && natural(n) => {
                self.power(w.clone(), c.neg_(&c.add2_(n, &one)));
            }
            // Elliptic integrals.
            (Func::EllipticK, [m]) => self.logarithm(c.sub_(m, &one)),
            (Func::EllipticE, [m]) => self.finite(c.sub_(m, &one)),
            (Func::EllipticE, [z, m]) => self.finite(self.elliptic(z, m)),
            (Func::EllipticF, [z, m]) => {
                if *m == one {
                    self.logarithm(c.func_(Func::Cos, vec![z.clone()]));
                } else {
                    self.finite(self.elliptic(z, m));
                }
            }
            (Func::EllipticPi, [n, m]) if only(0) => {
                let half = c.div_(&c.int(-1), &c.int(2));
                self.power(c.sub_(n, &one), half);
            }
            (Func::EllipticPi, [_, m]) if only(1) => self.logarithm(c.sub_(m, &one)),
            (Func::EllipticPi, [n, z, m]) => {
                self.pole(self.elliptic(z, n));
                self.finite(self.elliptic(z, m));
            }
            // Orthogonal functions of a degree that isn't a natural number.
            (Func::Legendre, [n, w]) if only(1) => {
                if !integer(n) {
                    self.logarithm(c.add2_(w, &one));
                }
            }
            (Func::ChebyshevT, [n, w]) if only(1) => {
                if !integer(n) {
                    self.finite(c.add2_(w, &one));
                }
            }
            (Func::ChebyshevU, [n, w]) if only(1) => {
                if !integer(n) {
                    let half = c.div_(&c.int(-1), &c.int(2));
                    self.power(c.add2_(w, &one), half);
                }
            }
            (Func::Betainc | Func::BetaincRegularized, [p, q, u, v])
                if !moves[0] && !moves[1] && positive(p) && positive(q) =>
            {
                for w in [u, v] {
                    self.finite(w.clone());
                    self.finite(c.sub_(w, &one));
                }
            }
            (Func::Hyper, [upper, lower, w]) if only(2) => {
                let (upper, lower) = (upper.args(), lower.args());
                let ends = |e: &Expr| integer(e) && facts(e).nonpositive() == Some(true);
                if upper.iter().any(ends) || upper.len() <= lower.len() {
                } else if upper.len() == lower.len() + 1 {
                    let excess = c.sub_(&c.add_(lower.to_vec()), &c.add_(upper.to_vec()));
                    self.by_exponent(c.sub_(w, &one), &excess);
                } else {
                    self.complete = false;
                }
            }
            _ => self.complete = false,
        }
        Ok(())
    }
}

/// The behavior of the function call `node` in `x` between the `ends`.
pub(super) fn behavior(
    c: &Context,
    node: &Expr,
    x: &Expr,
    ends: [&Expr; 2],
    is_real: &dyn Fn(&Expr) -> bool,
) -> Result<Behavior> {
    let mut table = Table {
        c,
        x,
        ends,
        points: vec![],
        complete: true,
    };
    match node.node() {
        Node::Func(kind, a) => table.function(*kind, a, is_real)?,
        _ => table.complete = false,
    }
    Ok(Behavior {
        points: table.points,
        complete: table.complete,
    })
}

/// Whether the function has no zero on the real line.
pub(super) fn never_zero(node: &Expr) -> bool {
    matches!(
        node.node(),
        Node::Func(
            Func::Gamma
                | Func::Factorial
                | Func::Exp
                | Func::Cosh
                | Func::Erfc
                | Func::Sec
                | Func::Csc,
            _
        )
    )
}

/// `f` with the functions that are products of gamma functions written so:
/// their poles and zeros cancel as those of the gamma functions do.
pub(super) fn in_gamma_functions(c: &Context, f: &Expr, x: &Expr) -> Expr {
    let mut map = crate::hash::ExprMap::default();
    let gamma = |e: &Expr| c.func_(Func::Gamma, vec![e.clone()]);
    let one = c.one();
    for n in crate::traverse::post_order(std::slice::from_ref(f)) {
        let Node::Func(kind, a) = n.node() else {
            continue;
        };
        let [u, v] = &a[..] else { continue };
        if !has(&n, x) {
            continue;
        }
        let (above, below) = match kind {
            Func::Beta => (vec![gamma(u), gamma(v)], vec![gamma(&c.add2_(u, v))]),
            Func::Binomial => {
                let rest = c.add2_(&c.sub_(u, v), &one);
                (
                    vec![gamma(&c.add2_(u, &one))],
                    vec![gamma(&c.add2_(v, &one)), gamma(&rest)],
                )
            }
            Func::RisingFactorial => (vec![gamma(&c.add2_(u, v))], vec![gamma(u)]),
            Func::FallingFactorial => {
                let rest = c.add2_(&c.sub_(u, v), &one);
                (vec![gamma(&c.add2_(u, &one))], vec![gamma(&rest)])
            }
            _ => continue,
        };
        map.insert(n.clone(), c.div_(&c.mul_(above), &c.mul_(below)));
    }
    if map.is_empty() {
        f.clone()
    } else {
        c.xreplace_one(f, &map)
    }
}
