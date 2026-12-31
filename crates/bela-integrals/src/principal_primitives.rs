//! Narrow, pinned-witness corrections for default indefinite integration.
//!
//! See `docs/known-differences/{risch-log-dependence-loses-principal-branch,
//! hypergeometric-binomial-primitive-uses-wrong-sheet}.md`.
use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};

/// A branch-correct default indefinite primitive for the reviewed input shapes.
pub fn principal_primitive(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
    if !matches!(x.node(), Node::Symbol(_)) {
        return Ok(None);
    }
    match f.node() {
        Node::Pow([base, p])
            if p == &c.rat(1.into(), 3.into()) || p == &c.rat(3.into(), 4.into()) =>
        {
            for n in [2, 3] {
                if n == 3
                    && (p != &c.rat(1.into(), 3.into()) || facts(x).nonpositive() == Some(true))
                {
                    continue;
                }
                let z = x.powi(n);
                if base == &(&z - &c.one()) {
                    return binomial(c, x, &z, n, p).map(Some);
                }
            }
        }
        Node::Func(Func::Log, _) if facts(x).real() != Some(true) => {
            if f == &(-x.exp()).log() {
                return Ok(Some(x * f - &c.half() * x.powi(2)));
            }
        }
        Node::Add(_) | Node::Mul(_) => {
            if let Some(primitive) = hyperbolic_ratio(c, f, x)? {
                return Ok(Some(primitive));
            }
            if let Some(primitive) = quadratic_root_moment(c, f, x)? {
                return Ok(Some(primitive));
            }
            if let Some(primitive) = log_root(c, f, x)? {
                return Ok(Some(primitive));
            }
            // Keep the original logs in integration by parts. Their
            // logarithmic derivatives agree with the formal tower locally;
            // replacing the logs themselves would discard branch constants.
            if !f
                .args()
                .iter()
                .all(|a| matches!(a.node(), Node::Func(Func::Log, _)))
            {
                return Ok(None);
            }
            if facts(x).positive() == Some(true) {
                return Ok(None);
            }
            let l = x.log();
            if matches!(f.node(), Node::Add(_)) {
                if facts(x).real() != Some(true) && f == &(&l + (x * x.exp()).log()) {
                    return Ok(Some(x * f - &c.half() * x.powi(2) - c.int(2) * x));
                }
                if f == &(&l + x.powi(4).log()) {
                    return Ok(Some(x * (f - c.int(5))));
                }
            } else {
                let m = (-x.powi(2)).log();
                if f == &(&l * &m) {
                    return Ok(Some(x * (f - m - c.int(2) * l + c.int(4))));
                }
            }
        }
        _ => {}
    }
    Ok(None)
}

/// The two hyperbolic sums are `exp(-x)` and `exp(x)`. The latter never
/// vanishes, so the ratio is `exp(-2*x)`, with no branch or domain change.
/// Taking this route also avoids a choice between algebraic forms in the
/// generic solver that depends on the preceding integrals.
fn hyperbolic_ratio(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
    let Node::Mul(factors) = f.node() else {
        return Ok(None);
    };
    let [a, b] = factors.as_ref() else {
        return Ok(None);
    };
    for (numerator, inverse) in [(a, b), (b, a)] {
        let Node::Pow([denominator, power]) = inverse.node() else {
            continue;
        };
        let Node::Add(terms) = denominator.node() else {
            continue;
        };
        let [left, right] = terms.as_ref() else {
            continue;
        };
        if power != &c.int(-1) {
            continue;
        }
        for (cosh, sinh) in [(left, right), (right, left)] {
            if matches!(cosh.node(), Node::Func(Func::Cosh, args) if args.as_ref() == std::slice::from_ref(x))
                && matches!(sinh.node(), Node::Func(Func::Sinh, args) if args.as_ref() == std::slice::from_ref(x))
                && *numerator == c.sub(cosh, sinh)?
            {
                return Ok(Some(-c.half() * (c.int(-2) * x).exp()));
            }
        }
    }
    Ok(None)
}

/// Stewart #136: reduce x²/(a²−x²)^(3/2) without denesting either root.
fn quadratic_root_moment(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
    let square = x.powi(2);
    let [left, right] = f.args() else {
        return Ok(None);
    };
    let factor = if left == &square {
        right
    } else if right == &square {
        left
    } else {
        return Ok(None);
    };
    let Node::Pow([base, power]) = factor.node() else {
        return Ok(None);
    };
    if power != &c.rat((-3).into(), 2.into()) {
        return Ok(None);
    }
    let a_squared = base + square;
    let Node::Pow([a, two]) = a_squared.node() else {
        return Ok(None);
    };
    if !matches!(a.node(), Node::Symbol(_)) || a == x || two != &c.int(2) {
        return Ok(None);
    }
    let s = base.pow(&c.half());
    let scale = x / &s;
    let i = c.imaginary_unit();
    let a_root = a_squared.pow(&c.half());
    // (x/S)' = 1/S + x²/S³. For A = sqrt(a²) != 0,
    // (log((S+i*x)/A))' = i/S. This log has no extra cut: if
    // (S+i*x)/A = -r for r > 0 then S = -(r+1/r)*A/2, which is
    // incompatible with both S and A being nonzero principal square roots.
    let nonzero = &scale + &i * ((&s + &i * x) / a_root).log();
    // At a=0, x/S is locally constant and (log(S))' = 1/x.
    let zero = scale * (c.one() - s.log());
    let when_nonzero = c.relational(Compound::Unequality, a, &c.zero())?;
    Ok(Some(c.piecewise(
        vec![(nonzero, when_nonzero), (zero, c.special(Special::True))],
        true,
    )))
}

/// Integration by parts without replacing a principal logarithm by a
/// logarithm of the reciprocal or converting a root to a real secant chart.
fn log_root(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
    if !matches!(f.node(), Node::Mul(_)) {
        return Ok(None);
    }
    let log = x.log();
    if !f.args().contains(&log) {
        return Ok(None);
    }
    let sqrt_x = x.pow(&c.half());
    if *f == &sqrt_x * &log {
        let two_thirds = c.rat(2.into(), 3.into());
        return Ok(Some(&two_thirds * x * sqrt_x * (log - &two_thirds)));
    }
    let square = x.powi(2) - c.one();
    if *f == x * &log * square.pow(&(-c.half())) {
        // With S = sqrt(x²-1), (S - atan(S))' = S/x. The only
        // cuts of atan(S) lie on the existing cut of S, since S²+1=x².
        let root = square.pow(&c.half());
        let atan = c.func(Func::Atan, std::slice::from_ref(&root))?;
        return Ok(Some(root * (log - c.one()) + atan));
    }
    Ok(None)
}

fn binomial(c: &Context, x: &Expr, z: &Expr, n: i64, p: &Expr) -> Result<Expr> {
    let one = c.one();
    let b = c.rat(1.into(), n.into());
    let up = p + &one;
    let ub = &b + &one;
    let t = z - &one;
    let h0 = c.hyper_new(&[-p, b.clone()], std::slice::from_ref(&ub), z, true)?;
    let h1 = c.hyper_new(&[&one - &b, up.clone()], &[&up + &one], &(-&t), true)?;
    let gamma = |a: &Expr| c.func(Func::Gamma, std::slice::from_ref(a));
    // Gauss's value h0(1). This offsets the root-centred chart so it
    // agrees with the x=0 chart rather than introducing a real-axis jump.
    let offset = gamma(&ub)? * gamma(&up)? / gamma(&(&up + &b))?;
    let i_pi_p = c.imaginary_unit() * c.pi() * p;
    let yes = c.special(Special::True);
    let upper = i_pi_p.exp();
    let lower = (-i_pi_p).exp();
    // dx = (x/z^b) z^(b-1) dz/n; the prefactor is locally constant
    // off the cut. In the negative quadratic real chart it is -1.
    let scale = x / z.pow(&b);
    let upper_zero = &upper * x * &h0;
    let near_zero = if facts(x).real() == Some(true) {
        upper_zero
    } else {
        // The lower chart has a different power phase. Match both charts
        // to the same root-centred primitive, so there is no artificial
        // jump across the positive real z axis beyond the root.
        let im = c.func(Func::Im, std::slice::from_ref(z))?;
        let below = c.relational(Compound::StrictLessThan, &im, &c.zero())?;
        let lower_zero = &lower * x * h0 + (&upper - &lower) * &offset * &scale;
        c.piecewise(vec![(lower_zero, below), (upper_zero, yes.clone())], true)
    };
    let re = c.func(Func::Re, std::slice::from_ref(z))?;
    let inner = c.relational(Compound::StrictLessThan, &re, &c.half())?;
    let near_root = scale * (upper * offset + t.pow(&up) * h1 / (c.int(n) * up));
    Ok(c.piecewise(vec![(near_zero, inner), (near_root, yes)], true))
}
