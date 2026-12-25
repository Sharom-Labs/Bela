//! Outward-rounded interval evaluation of a [`Tape`] over a box. The
//! enclosure covers every value the expression takes at the points of the
//! box where it is defined and real; `defined` says where that is.
//! Unsupported operations enclose everything, so a result is never too
//! narrow: implicit plots built on it cannot miss a thin feature.

use super::tape::{Cmp, Ins, Tape};
use bela_core::Func;
use std::f64::consts::{FRAC_PI_2, PI};

/// Where in a box an expression is defined.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Defined {
    Nowhere,
    Partly,
    Everywhere,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Iv {
    pub lo: f64,
    pub hi: f64,
    pub defined: Defined,
}

fn down(x: f64) -> f64 {
    if x.is_nan() || x == f64::NEG_INFINITY {
        return x;
    }
    if x == 0.0 {
        return -f64::from_bits(1);
    }
    let b = x.to_bits();
    f64::from_bits(if x > 0.0 { b - 1 } else { b + 1 })
}

fn up(x: f64) -> f64 {
    -down(-x)
}

impl Iv {
    pub const EVERYTHING: Iv = Iv {
        lo: f64::NEG_INFINITY,
        hi: f64::INFINITY,
        defined: Defined::Partly,
    };
    const NOWHERE: Iv = Iv {
        lo: f64::NAN,
        hi: f64::NAN,
        defined: Defined::Nowhere,
    };

    pub fn new(lo: f64, hi: f64) -> Iv {
        Iv {
            lo,
            hi,
            defined: Defined::Everywhere,
        }
    }

    fn point(c: f64) -> Iv {
        if c.is_nan() {
            Iv::NOWHERE
        } else {
            Iv::new(c, c)
        }
    }

    /// `[lo, hi]` rounded outward, keeping `defined`.
    fn wide(lo: f64, hi: f64, defined: Defined) -> Iv {
        if lo.is_nan() || hi.is_nan() {
            return Iv {
                defined: defined.min(Defined::Partly),
                ..Iv::EVERYTHING
            };
        }
        Iv {
            lo: down(lo),
            hi: up(hi),
            defined,
        }
    }

    fn contains(&self, x: f64) -> bool {
        self.lo <= x && x <= self.hi
    }

    pub fn is_true(&self) -> bool {
        self.defined == Defined::Everywhere && self.lo == 1.0 && self.hi == 1.0
    }

    pub fn is_false(&self) -> bool {
        self.defined == Defined::Nowhere || (self.lo == 0.0 && self.hi == 0.0)
    }
}

const TRUE: Iv = Iv {
    lo: 1.0,
    hi: 1.0,
    defined: Defined::Everywhere,
};
const FALSE: Iv = Iv {
    lo: 0.0,
    hi: 0.0,
    defined: Defined::Everywhere,
};
const MAYBE: Iv = Iv {
    lo: 0.0,
    hi: 1.0,
    defined: Defined::Partly,
};

fn both(a: Defined, b: Defined) -> Defined {
    a.min(b)
}

fn add(a: Iv, b: Iv) -> Iv {
    Iv::wide(a.lo + b.lo, a.hi + b.hi, both(a.defined, b.defined))
}

fn mul(a: Iv, b: Iv) -> Iv {
    let d = both(a.defined, b.defined);
    let products = [a.lo * b.lo, a.lo * b.hi, a.hi * b.lo, a.hi * b.hi];
    if products.iter().any(|p| p.is_nan()) {
        // 0 * inf: zero times an unbounded factor.
        return Iv {
            defined: d,
            ..Iv::EVERYTHING
        };
    }
    let lo = products.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = products.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    Iv::wide(lo, hi, d)
}

fn recip(a: Iv) -> Iv {
    if a.lo > 0.0 || a.hi < 0.0 {
        Iv::wide(1.0 / a.hi, 1.0 / a.lo, a.defined)
    } else if a.lo == 0.0 && a.hi == 0.0 {
        Iv::NOWHERE
    } else if a.lo == 0.0 {
        Iv::wide(1.0 / a.hi, f64::INFINITY, a.defined.min(Defined::Partly))
    } else if a.hi == 0.0 {
        Iv::wide(
            f64::NEG_INFINITY,
            1.0 / a.lo,
            a.defined.min(Defined::Partly),
        )
    } else {
        Iv {
            defined: a.defined.min(Defined::Partly),
            ..Iv::EVERYTHING
        }
    }
}

fn powi(a: Iv, k: i32) -> Iv {
    if k == 0 {
        return Iv {
            defined: a.defined,
            ..Iv::new(1.0, 1.0)
        };
    }
    if k < 0 {
        return recip(powi(a, -k));
    }
    let (l, h) = (a.lo.powi(k), a.hi.powi(k));
    if k % 2 == 1 {
        Iv::wide(l, h, a.defined)
    } else if a.contains(0.0) {
        Iv::wide(0.0, l.max(h), a.defined)
    } else {
        Iv::wide(l.min(h), l.max(h), a.defined)
    }
}

/// `f` increasing on its domain `[dlo, dhi]`; the argument is clipped to it.
fn increasing(a: Iv, dlo: f64, dhi: f64, f: impl Fn(f64) -> f64) -> Iv {
    clipped(a, dlo, dhi, |lo, hi| (f(lo), f(hi)))
}

fn decreasing(a: Iv, dlo: f64, dhi: f64, f: impl Fn(f64) -> f64) -> Iv {
    clipped(a, dlo, dhi, |lo, hi| (f(hi), f(lo)))
}

fn clipped(a: Iv, dlo: f64, dhi: f64, f: impl Fn(f64, f64) -> (f64, f64)) -> Iv {
    if a.defined == Defined::Nowhere || a.hi < dlo || a.lo > dhi {
        return Iv::NOWHERE;
    }
    let inside = a.lo >= dlo && a.hi <= dhi;
    let (l, h) = f(a.lo.max(dlo), a.hi.min(dhi));
    Iv::wide(
        l,
        h,
        if inside {
            a.defined
        } else {
            a.defined.min(Defined::Partly)
        },
    )
}

/// The power `a**k` for an integer `k` too large for `powi`, given as a
/// float with its parity: real for every base, its sign set by the parity.
fn integral_pow(a: Iv, k: f64, odd: bool) -> Iv {
    if k < 0.0 {
        return recip(integral_pow(a, -k, odd));
    }
    let power = |x: f64| {
        let p = x.abs().powf(k);
        if odd && x < 0.0 { -p } else { p }
    };
    let (l, h) = (power(a.lo), power(a.hi));
    if odd {
        Iv::wide(l, h, a.defined)
    } else if a.contains(0.0) {
        Iv::wide(0.0, l.max(h), a.defined)
    } else {
        Iv::wide(l.min(h), l.max(h), a.defined)
    }
}

/// The power `b**e` for a non-integer exponent: real for `b >= 0`.
fn pow(b: Iv, e: Iv) -> Iv {
    let d = both(b.defined, e.defined);
    if e.lo == e.hi && e.lo.is_finite() {
        let e = e.lo;
        let positive_base = if e > 0.0 { 0.0 } else { f64::MIN_POSITIVE };
        let r = if e > 0.0 {
            increasing(b, 0.0, f64::INFINITY, |x| x.powf(e))
        } else {
            decreasing(b, positive_base, f64::INFINITY, |x| x.powf(e))
        };
        return Iv {
            defined: r.defined.min(d),
            ..r
        };
    }
    if b.lo > 0.0 {
        // exp(e*log(b)), each step enclosed.
        let l = increasing(b, 0.0, f64::INFINITY, f64::ln);
        return increasing(mul(e, l), f64::NEG_INFINITY, f64::INFINITY, f64::exp);
    }
    // A negative base with a varying exponent is real at integer exponents.
    Iv {
        defined: d.min(Defined::Partly),
        ..Iv::EVERYTHING
    }
}

/// Whether `[lo, hi]` contains `offset + k * period` for some integer k.
fn hits(lo: f64, hi: f64, offset: f64, period: f64) -> bool {
    let k = ((lo - offset) / period).ceil();
    // Generous: floating error in k only adds critical points.
    offset + k * period <= hi + 1e-12 * hi.abs().max(1.0)
        || offset + (k - 1.0) * period >= lo - 1e-12 * lo.abs().max(1.0)
}

fn sin_like(a: Iv, f: fn(f64) -> f64, peak: f64) -> Iv {
    if a.hi - a.lo >= 2.0 * PI || !a.lo.is_finite() || !a.hi.is_finite() {
        return Iv::wide(-1.0, 1.0, a.defined);
    }
    let (fl, fh) = (f(a.lo), f(a.hi));
    let mut lo = fl.min(fh);
    let mut hi = fl.max(fh);
    if hits(a.lo, a.hi, peak, 2.0 * PI) {
        hi = 1.0;
    }
    if hits(a.lo, a.hi, peak + PI, 2.0 * PI) {
        lo = -1.0;
    }
    Iv::wide(lo.max(-1.0), hi.min(1.0), a.defined)
}

fn tan(a: Iv) -> Iv {
    if a.hi - a.lo >= PI || hits(a.lo, a.hi, FRAC_PI_2, PI) {
        return Iv {
            defined: a.defined.min(Defined::Partly),
            ..Iv::EVERYTHING
        };
    }
    Iv::wide(a.lo.tan(), a.hi.tan(), a.defined)
}

fn abs(a: Iv) -> Iv {
    if a.lo >= 0.0 {
        a
    } else if a.hi <= 0.0 {
        Iv::wide(-a.hi, -a.lo, a.defined)
    } else {
        Iv::wide(0.0, (-a.lo).max(a.hi), a.defined)
    }
}

fn func(f: Func, a: &[Iv]) -> Iv {
    let x = a[0];
    let inf = f64::INFINITY;
    match (f, a.len()) {
        (Func::Exp, 1) => increasing(x, -inf, inf, f64::exp),
        (Func::Log, 1) => increasing(x, f64::MIN_POSITIVE, inf, f64::ln),
        (Func::Sin, 1) => sin_like(x, f64::sin, FRAC_PI_2),
        (Func::Cos, 1) => sin_like(x, f64::cos, 0.0),
        (Func::Tan, 1) => tan(x),
        (Func::Atan, 1) => increasing(x, -inf, inf, f64::atan),
        (Func::Asin, 1) => increasing(x, -1.0, 1.0, f64::asin),
        (Func::Acos, 1) => decreasing(x, -1.0, 1.0, f64::acos),
        (Func::Sinh, 1) => increasing(x, -inf, inf, f64::sinh),
        (Func::Tanh, 1) => increasing(x, -inf, inf, f64::tanh),
        (Func::Asinh, 1) => increasing(x, -inf, inf, f64::asinh),
        (Func::Acosh, 1) => increasing(x, 1.0, inf, f64::acosh),
        (Func::Atanh, 1) => increasing(x, -1.0, 1.0, f64::atanh),
        (Func::Cosh, 1) => {
            let m = abs(x);
            increasing(m, 0.0, inf, f64::cosh)
        }
        (Func::Abs, 1) => abs(x),
        (Func::Floor, 1) => increasing(x, -inf, inf, f64::floor),
        (Func::Ceiling, 1) => increasing(x, -inf, inf, f64::ceil),
        (Func::Sign, 1) => increasing(x, -inf, inf, f64::signum),
        (Func::Max, _) => a
            .iter()
            .copied()
            .reduce(|p, q| Iv::wide(p.lo.max(q.lo), p.hi.max(q.hi), both(p.defined, q.defined)))
            .unwrap_or(Iv::EVERYTHING),
        (Func::Min, _) => a
            .iter()
            .copied()
            .reduce(|p, q| Iv::wide(p.lo.min(q.lo), p.hi.min(q.hi), both(p.defined, q.defined)))
            .unwrap_or(Iv::EVERYTHING),
        _ => {
            let d = a.iter().map(|v| v.defined).min().unwrap_or(Defined::Partly);
            if d == Defined::Nowhere {
                Iv::NOWHERE
            } else {
                Iv {
                    defined: Defined::Partly,
                    ..Iv::EVERYTHING
                }
            }
        }
    }
}

fn compare(k: Cmp, a: Iv, b: Iv) -> Iv {
    if a.defined == Defined::Nowhere || b.defined == Defined::Nowhere {
        return Iv::NOWHERE;
    }
    let t = match k {
        Cmp::Lt if a.hi < b.lo => Some(true),
        Cmp::Lt if a.lo >= b.hi => Some(false),
        Cmp::Le if a.hi <= b.lo => Some(true),
        Cmp::Le if a.lo > b.hi => Some(false),
        Cmp::Gt if a.lo > b.hi => Some(true),
        Cmp::Gt if a.hi <= b.lo => Some(false),
        Cmp::Ge if a.lo >= b.hi => Some(true),
        Cmp::Ge if a.hi < b.lo => Some(false),
        Cmp::Eq | Cmp::Ne if a.hi < b.lo || b.hi < a.lo => Some(k == Cmp::Ne),
        _ => None,
    };
    let d = both(a.defined, b.defined);
    match t {
        Some(true) if d == Defined::Everywhere => TRUE,
        Some(false) => Iv {
            defined: d,
            ..FALSE
        },
        _ => MAYBE,
    }
}

fn logic(values: impl Iterator<Item = Iv>, all: bool) -> Iv {
    let mut unknown = false;
    for v in values {
        let decided = if all { v.is_false() } else { v.is_true() };
        if decided {
            return if all { FALSE } else { TRUE };
        }
        if !(if all { v.is_true() } else { v.is_false() }) {
            unknown = true;
        }
    }
    match (unknown, all) {
        (true, _) => MAYBE,
        (false, true) => TRUE,
        (false, false) => FALSE,
    }
}

fn hull(a: Iv, b: Iv) -> Iv {
    if a.defined == Defined::Nowhere {
        return Iv {
            defined: b.defined.min(Defined::Partly),
            ..b
        };
    }
    if b.defined == Defined::Nowhere {
        return Iv {
            defined: a.defined.min(Defined::Partly),
            ..a
        };
    }
    Iv {
        lo: a.lo.min(b.lo),
        hi: a.hi.max(b.hi),
        defined: a.defined.min(b.defined),
    }
}

/// Whether a value enclosure is finite and defined on the whole box.
fn bounded(v: Iv) -> bool {
    v.defined == Defined::Everywhere && v.lo.is_finite() && v.hi.is_finite()
}

/// The functions whose continuity interval arithmetic can decide.
fn provable(f: Func) -> bool {
    matches!(
        f,
        Func::Exp
            | Func::Sin
            | Func::Cos
            | Func::Atan
            | Func::Sinh
            | Func::Cosh
            | Func::Tanh
            | Func::Asinh
            | Func::Abs
            | Func::Max
            | Func::Min
            | Func::Log
            | Func::Tan
            | Func::Asin
            | Func::Acos
            | Func::Acosh
            | Func::Atanh
            | Func::Floor
            | Func::Ceiling
            | Func::Sign
    )
}

/// Whether `f`, applied to arguments continuous on the box with
/// enclosures `a`, is continuous there with value `v`. The functions of
/// [`provable`] other than the steps are continuous on their whole
/// (closed) domains, which a value defined everywhere on the box stays
/// inside; `tan` and `log` enclose everything around a pole.
fn func_continuous(f: Func, a: &[Iv], v: Iv) -> bool {
    if !bounded(v) || !provable(f) {
        return false;
    }
    let x = a[0];
    match f {
        Func::Floor => x.lo.floor() == x.hi.floor(),
        Func::Ceiling => x.lo.ceil() == x.hi.ceil(),
        Func::Sign => x.lo > 0.0 || x.hi < 0.0 || (x.lo == 0.0 && x.hi == 0.0),
        _ => true,
    }
}

impl Tape {
    /// An enclosure of the values over the box `x` (one interval per
    /// variable).
    pub fn eval_box(&self, x: &[Iv], regs: &mut Vec<Iv>) -> Iv {
        self.eval_box_tracking(x, regs, None)
    }

    /// Whether the expression is proved continuous (and finite and
    /// defined) on the whole box `x`: every operation is continuous on the
    /// enclosure of its arguments, e.g. `floor` only where its argument
    /// stays between two integers, a comparison only where it is decided.
    /// `false` means not proved, not discontinuous.
    pub fn continuous_on(&self, x: &[Iv], regs: &mut Vec<Iv>, flags: &mut Vec<bool>) -> bool {
        let v = self.eval_box_tracking(x, regs, Some(flags));
        bounded(v) && flags.last().copied().unwrap_or(false)
    }

    /// Whether [`Self::continuous_on`] can prove every operation of the
    /// expression continuous on a small enough box away from its breaks:
    /// false when an operation (an unsupported function) is never proved.
    pub fn proves_continuity(&self) -> bool {
        self.ins.iter().all(|op| match op {
            Ins::Func(f, _) => provable(*f),
            // A varying exponent of a base that may be negative.
            Ins::Pow(..) => false,
            _ => true,
        })
    }

    fn eval_box_tracking(
        &self,
        x: &[Iv],
        regs: &mut Vec<Iv>,
        mut flags: Option<&mut Vec<bool>>,
    ) -> Iv {
        regs.clear();
        if let Some(flags) = flags.as_deref_mut() {
            flags.clear();
        }
        for op in &self.ins {
            if let Some(flags) = flags.as_deref_mut() {
                let continuous = self.op_continuous(op, regs, flags);
                flags.push(continuous);
            }
            let r = |i: &u32| regs[*i as usize];
            let v = match op {
                Ins::Const(c) => Iv::point(*c),
                Ins::Var(i) => x[*i],
                Ins::Add(a) => a.iter().map(r).reduce(add).unwrap_or(FALSE),
                Ins::Mul(a) => a.iter().map(r).reduce(mul).unwrap_or(TRUE),
                Ins::PowI(b, k) => powi(r(b), *k),
                Ins::Pow(b, e) => pow(r(b), r(e)),
                Ins::PowN(b, k, odd) => integral_pow(r(b), *k, *odd),
                Ins::Func(f, a) => {
                    let a: Vec<Iv> = a.iter().map(r).collect();
                    if a.iter().any(|v| v.defined == Defined::Nowhere) {
                        Iv::NOWHERE
                    } else {
                        func(*f, &a)
                    }
                }
                Ins::Pair(..) => Iv::NOWHERE,
                Ins::Piecewise(pairs) => {
                    let mut out: Option<Iv> = None;
                    let mut covered = false;
                    for p in pairs.iter() {
                        let Ins::Pair(v, c) = &self.ins[*p as usize] else {
                            break;
                        };
                        let c = r(c);
                        if c.is_false() {
                            continue;
                        }
                        let v = r(v);
                        out = Some(out.map_or(v, |o| hull(o, v)));
                        if c.is_true() {
                            covered = true;
                            break;
                        }
                    }
                    match out {
                        None => Iv::NOWHERE,
                        Some(v) if covered => v,
                        Some(v) => Iv {
                            defined: v.defined.min(Defined::Partly),
                            ..v
                        },
                    }
                }
                Ins::Cmp(k, a, b) => compare(*k, r(a), r(b)),
                Ins::And(a) => logic(a.iter().map(r), true),
                Ins::Or(a) => logic(a.iter().map(r), false),
                Ins::Not(a) => {
                    let a = r(a);
                    if a.is_true() {
                        FALSE
                    } else if a.is_false() && a.defined == Defined::Everywhere {
                        TRUE
                    } else {
                        MAYBE
                    }
                }
            };
            regs.push(v);
            if let Some(flags) = flags.as_deref_mut() {
                // Values must stay finite and defined; a decided truth value
                // is a constant.
                let last = flags.len() - 1;
                flags[last] = flags[last]
                    && match op {
                        Ins::Cmp(..) | Ins::And(_) | Ins::Or(_) | Ins::Not(_) => {
                            v.is_true() || (v.defined == Defined::Everywhere && v.is_false())
                        }
                        Ins::Pair(..) => false,
                        _ => bounded(v),
                    };
            }
        }
        regs.last().copied().unwrap_or(Iv::EVERYTHING)
    }

    /// Whether `op` is continuous on the box, given the enclosures `regs`
    /// and continuity `flags` of the earlier registers (its own value is
    /// checked by the caller).
    fn op_continuous(&self, op: &Ins, regs: &[Iv], flags: &[bool]) -> bool {
        let c = |i: &u32| flags[*i as usize];
        let r = |i: &u32| regs[*i as usize];
        match op {
            Ins::Const(_) | Ins::Var(_) => true,
            Ins::Add(a) | Ins::Mul(a) => a.iter().all(c),
            Ins::PowI(b, k) => c(b) && (*k >= 0 || !r(b).contains(0.0)),
            Ins::PowN(b, k, _) => c(b) && (*k >= 0.0 || !r(b).contains(0.0)),
            Ins::Pow(b, e) => {
                let (bv, ev) = (r(b), r(e));
                c(b) && c(e) && (bv.lo > 0.0 || (ev.lo == ev.hi && ev.lo > 0.0 && bv.lo >= 0.0))
            }
            Ins::Func(f, a) => {
                if !a.iter().all(c) {
                    return false;
                }
                let args: Vec<Iv> = a.iter().map(r).collect();
                if args.iter().any(|v| v.defined == Defined::Nowhere) {
                    return false;
                }
                func_continuous(*f, &args, func(*f, &args))
            }
            Ins::Pair(..) => false,
            // One branch is chosen on the whole box, and it is continuous.
            Ins::Piecewise(pairs) => {
                for p in pairs.iter() {
                    let Ins::Pair(v, cond) = &self.ins[*p as usize] else {
                        return false;
                    };
                    let cv = r(cond);
                    if cv.is_false() && cv.defined == Defined::Everywhere {
                        continue;
                    }
                    return cv.is_true() && c(cond) && c(v);
                }
                false
            }
            Ins::Cmp(_, a, b) => c(a) && c(b),
            Ins::And(a) | Ins::Or(a) => a.iter().all(c),
            Ins::Not(a) => c(a),
        }
    }
}
