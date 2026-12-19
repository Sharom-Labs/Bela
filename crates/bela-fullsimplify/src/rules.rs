use bela_assumptions_checked::rewrite_guards::{Goal, Proof, comparison, prove, rational};
use bela_core::{Compound, Context, Expr, Func, Node, Special};

pub struct Edge {
    pub rule: &'static str,
    pub value: Expr,
    pub(crate) proofs: Vec<Proof>,
}
impl Edge {
    pub fn replay(&self, c: &Context, input: &Expr) -> bool {
        self.proofs.iter().all(Proof::replay)
            && if self.rule.starts_with("trans.") {
                crate::transcendental::candidate(c, input)
            } else {
                candidate(c, input)
            }
            .is_some_and(|e| e.rule == self.rule && e.value == self.value)
    }
}
fn total(e: &Expr) -> Option<Proof> {
    prove(Goal::TotalReal(e.clone()))
}
fn pair(e: &Expr) -> Option<(&Expr, &Expr)> {
    if let Node::Compound(Compound::ExprCondPair, a) = e.node()
        && let [v, p] = &**a
    {
        Some((v, p))
    } else {
        None
    }
}
fn branches(e: &Expr) -> Option<&[Expr]> {
    if let Node::Func(Func::Piecewise, a) = e.node() {
        Some(a)
    } else {
        None
    }
}
fn order(e: &Expr, weak: bool) -> Option<(&Expr, &Expr)> {
    let Node::Compound(k, a) = e.node() else {
        return None;
    };
    let [a, b] = &**a else { return None };
    match (k, weak) {
        (Compound::StrictLessThan, false) | (Compound::LessThan, true) => Some((a, b)),
        (Compound::StrictGreaterThan, false) | (Compound::GreaterThan, true) => Some((b, a)),
        _ => None,
    }
}
fn piecewise(c: &Context, e: &Expr) -> Option<Edge> {
    let arms = branches(e)?;
    let (last, default) = pair(arms.last()?)?;
    if !matches!(default.node(), Node::Special(Special::True)) {
        return None;
    }
    if arms[..arms.len() - 1]
        .iter()
        .all(|a| pair(a).is_some_and(|(v, _)| v == last))
    {
        let mut proofs = vec![];
        for a in &arms[..arms.len() - 1] {
            proofs.extend(comparison(pair(a)?.1)?);
        }
        return Some(Edge {
            rule: "piecewise.same-arms",
            value: last.clone(),
            proofs,
        });
    }
    if let [first, _, _] = arms {
        let (lo, p) = pair(first)?;
        let (hi, q) = pair(&arms[1])?;
        let (x, a) = order(p, false)?;
        let (b, y) = order(q, false)?;
        if x == last && y == last && a == lo && b == hi {
            let mut proofs = comparison(p)?.to_vec();
            proofs.extend(comparison(q)?);
            proofs.push(prove(Goal::Ordered(lo.clone(), hi.clone()))?);
            let max = c.func(Func::Max, &[lo.clone(), x.clone()]).ok()?;
            return Some(Edge {
                rule: "piecewise.clamp",
                value: c.func(Func::Min, &[hi.clone(), max]).ok()?,
                proofs,
            });
        }
    }
    if let [first, _] = arms {
        let (inner, p) = pair(first)?;
        if let Some([a, b]) = branches(inner) {
            let (_, q) = pair(a)?;
            let (z, r) = pair(b)?;
            let (x, upper) = order(p, true)?;
            let (y, lower) = order(q, false)?;
            if x == y && z == last && matches!(r.node(), Node::Special(Special::True)) {
                let mut proofs = comparison(p)?.to_vec();
                proofs.extend(comparison(q)?);
                proofs.push(prove(Goal::Ordered(lower.clone(), upper.clone()))?);
                return Some(Edge {
                    rule: "piecewise.dominated",
                    value: inner.clone(),
                    proofs,
                });
            }
        }
    }
    None
}
fn int(e: &Expr) -> Option<i64> {
    let (n, d) = rational(e)?;
    (d == 1 && n.unsigned_abs() <= 1_000_000).then_some(n)
}
fn sqrt_int(e: &Expr) -> Option<i64> {
    let Node::Pow([base, p]) = e.node() else {
        return None;
    };
    let n = int(base)?;
    (rational(p) == Some((1, 2)) && n > 0).then_some(n)
}
fn coeff_term(e: &Expr) -> Option<(i64, &Expr)> {
    if let Node::Mul(a) = e.node() {
        if let [k, x] = &**a {
            return Some((int(k)?, x));
        }
    }
    Some((1, e))
}
fn sqrt(c: &Context, n: i64, d: i64) -> Option<Expr> {
    c.pow(&c.rational(n, d).ok()?, &c.half()).ok()
}
fn radicals(c: &Context, e: &Expr) -> Option<Edge> {
    let Node::Pow([base, p]) = e.node() else {
        return None;
    };
    if rational(p) == Some((1, 2))
        && let Node::Pow([x, ex]) = base.node()
        && int(ex) == Some(2)
    {
        return Some(Edge {
            rule: "radical.principal-square",
            value: c.func(Func::Abs, &[x.clone()]).ok()?,
            proofs: vec![total(x)?],
        });
    }
    let Node::Add(a) = base.node() else {
        return None;
    };
    let [constant, term] = &**a else {
        return nested(c, e, base, p);
    };
    let a = int(constant)?;
    let (b, rad) = coeff_term(term)?;
    let n = sqrt_int(rad)?;
    let (value, rule) = match rational(p)? {
        (1, 2) => {
            let d = a
                .checked_mul(a)?
                .checked_sub(b.checked_mul(b)?.checked_mul(n)?)?;
            if a <= 0 || d <= 0 || b == 0 {
                return None;
            }
            let r = d.isqrt();
            if r * r != d || a < r {
                return None;
            }
            let u = sqrt(c, a + r, 2)?;
            let v = sqrt(c, a - r, 2)?;
            let v = if b < 0 {
                c.mul([c.integer(-1), v]).ok()?
            } else {
                v
            };
            (c.add([u, v]).ok()?, "radical.quadratic")
        }
        (1, 3) => {
            let k = (1i64..=32).find(|&k| a == k.pow(3) + 3 * k * n && b == 3 * k * k + n)?;
            (c.add([c.integer(k), rad.clone()]).ok()?, "radical.cubic")
        }
        _ => return None,
    };
    // The signed quadratic uses a>0 and a²-b²n>0 to prove that its
    // original radicand is positive, including the b<0 case.
    let proofs = if b < 0 {
        vec![
            prove(Goal::Ordered(c.one(), c.integer(a)))?,
            prove(Goal::Ordered(c.one(), c.integer(a * a - b * b * n)))?,
        ]
    } else {
        vec![total(e)?]
    };
    Some(Edge {
        rule,
        value,
        proofs,
    })
}

// sqrt(k²+a+b+2 sqrt(ab)+2k sqrt(a+b+2 sqrt(ab))) = k + sqrt(a) + sqrt(b).
fn nested(c: &Context, e: &Expr, base: &Expr, p: &Expr) -> Option<Edge> {
    if rational(p) != Some((1, 2)) {
        return None;
    }
    let [constant, r, s] = base.args() else {
        return None;
    };
    let constant = int(constant)?;
    for (term, cross) in [(r, s), (s, r)] {
        let Some((factor, root)) = coeff_term(term) else {
            continue;
        };
        if factor <= 0 || factor % 2 != 0 {
            continue;
        }
        let k = factor / 2;
        let Node::Pow([inner, exp]) = root.node() else {
            continue;
        };
        if rational(exp) != Some((1, 2)) {
            continue;
        }
        let [i, j] = inner.args() else { continue };
        if !matches!(inner.node(), Node::Add(_))
            || j != cross
            || int(i)?.checked_add(k * k)? != constant
        {
            continue;
        }
        let inner_edge = radicals(c, root)?;
        return Some(Edge {
            rule: "radical.nested-square",
            value: c.add([c.integer(k), inner_edge.value]).ok()?,
            proofs: vec![total(e)?],
        });
    }
    None
}

pub fn candidate(c: &Context, e: &Expr) -> Option<Edge> {
    piecewise(c, e)
        .or_else(|| radicals(c, e))
        .or_else(|| square_three(c, e))
        .or_else(|| conjugate(c, e))
        .or_else(|| opposite_max(c, e))
        .or_else(|| {
            let Node::Add(a) = e.node() else {
                return None;
            };
            let [x, y] = &**a else {
                return None;
            };
            for (min, max) in [(x, y), (y, x)] {
                if let (Node::Func(Func::Min, m), Node::Func(Func::Max, n)) =
                    (min.node(), max.node())
                    && m.len() == 2
                    && (m == n || n.len() == 2 && m[0] == n[1] && m[1] == n[0])
                {
                    return Some(Edge {
                        rule: "piecewise.minmax-sum",
                        value: c.add(m.iter().cloned()).ok()?,
                        proofs: vec![total(&m[0])?, total(&m[1])?],
                    });
                }
            }
            None
        })
}

// Closed square of a positive constant and two distinct positive square roots.
fn square_three(c: &Context, e: &Expr) -> Option<Edge> {
    let Node::Pow([base, power]) = e.node() else {
        return None;
    };
    if rational(power) != Some((1, 2)) {
        return None;
    }
    let Node::Add(terms) = base.node() else {
        return None;
    };
    let [constant, a, b, d] = &**terms else {
        return None;
    };
    let constant = int(constant)?;
    for (x, y, z) in [(a, b, d), (a, d, b), (b, d, a)] {
        let xy = (|| {
            let (n, x) = coeff_term(x)?;
            let (m, y) = coeff_term(y)?;
            if n != m || n <= 0 || n % 2 != 0 {
                return None;
            }
            let k = n / 2;
            let i = sqrt_int(x)?;
            let j = sqrt_int(y)?;
            if k * k + i + j != constant {
                return None;
            }
            let cross = c.mul([c.integer(2), sqrt(c, i * j, 1)?]).ok()?;
            if &cross != z {
                return None;
            }
            Some(c.add([c.integer(k), x.clone(), y.clone()]).ok()?)
        })();
        if let Some(value) = xy {
            return Some(Edge {
                rule: "radical.three-term-square",
                value,
                proofs: vec![total(e)?],
            });
        }
    }
    None
}

fn conjugate(c: &Context, e: &Expr) -> Option<Edge> {
    let Node::Pow([base, power]) = e.node() else {
        return None;
    };
    if int(power) != Some(-1) {
        return None;
    }
    let Node::Add(terms) = base.node() else {
        return None;
    };
    let [a, b] = &**terms else {
        return None;
    };
    for (positive, negative) in [(a, b), (b, a)] {
        let attempt = (|| {
            let hi = sqrt_int(positive)?;
            let (sign, negative) = coeff_term(negative)?;
            let lo = sqrt_int(negative)?;
            if sign != -1 {
                return None;
            }
            // Strict order of positive integer radicands proves both
            // denominators nonzero, by strict monotonicity of sqrt.
            let proof = prove(Goal::Ordered(c.integer(lo + 1), c.integer(hi)))?;
            let sum = c.add([positive.clone(), negative.clone()]).ok()?;
            Some(Edge {
                rule: "radical.conjugate",
                value: c.mul([sum, c.rational(1, hi - lo).ok()?]).ok()?,
                proofs: vec![proof, total(positive)?, total(negative)?],
            })
        })();
        if attempt.is_some() {
            return attempt;
        }
    }
    None
}

// Expand at most one constant-times-sum before comparing opposites. This
// witness is exact distributivity over the finite-real fragment.
fn opposite_max(c: &Context, e: &Expr) -> Option<Edge> {
    let Node::Func(Func::Max, args) = e.node() else {
        return None;
    };
    let [a, b] = &**args else {
        return None;
    };
    let proofs = vec![total(a)?, total(b)?];
    fn summands(c: &Context, e: &Expr) -> Option<Vec<Expr>> {
        let (k, term) = coeff_term(e)?;
        if let Node::Add(args) = term.node()
            && args.len() <= 8
        {
            args.iter()
                .map(|a| c.mul([c.integer(k), a.clone()]).ok())
                .collect()
        } else {
            Some(vec![e.clone()])
        }
    }
    if c.add(summands(c, a)?.into_iter().chain(summands(c, b)?))
        .ok()?
        != c.zero()
    {
        return None;
    }
    let (k, term) = coeff_term(a)?;
    let absolute = c.func(Func::Abs, &[term.clone()]).ok()?;
    Some(Edge {
        rule: "piecewise.max-opposites",
        value: c.mul([c.integer(k.abs()), absolute]).ok()?,
        proofs,
    })
}
