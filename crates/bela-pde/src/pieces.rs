//! A function with `Abs`, `Heaviside`, `sign`, `Min`, `Max`, or `Piecewise`
//! on an interval, as plain functions on its parts.

use bela_core::{Compound, Context, Expr, Func, Node, Result};
use bela_ode::ode::util::*;

use crate::algebra::ratio;

/// A part of the interval with the function there.
pub struct Piece {
    pub from: Expr,
    pub to: Expr,
    pub body: Expr,
}

/// The parts in order; `None` for a plain function, for a place that is not
/// a known part of the interval, and where the length has no sign.
pub fn pieces(
    c: &Context,
    f: &Expr,
    x: &Expr,
    from: &Expr,
    length: &Expr,
) -> Result<Option<Vec<Piece>>> {
    if sign(length) != Some(true) {
        return Ok(None);
    }
    let mut turns: Vec<Expr> = vec![];
    for e in atoms_where(f, |e| switch(e) && has(e, x)) {
        match e.node() {
            Node::Func(Func::Min | Func::Max, a) => {
                for i in 0..a.len() {
                    turns.extend(a[i + 1..].iter().map(|b| sub(c, &a[i], b)));
                }
            }
            Node::Func(Func::Piecewise, arms) => {
                for arm in arms {
                    let Some(found) = borders(c, &arm.args()[1]) else {
                        return Ok(None);
                    };
                    turns.extend(found);
                }
            }
            _ => turns.push(e.args()[0].clone()),
        }
    }
    if turns.is_empty() {
        return Ok(None);
    }
    let mut places = vec![c.zero(), c.one()];
    for e in turns.iter().filter(|e| has(e, x)) {
        let slope = expand(c, &diff(c, e, x)?)?;
        if has(&slope, x) || slope.is_zero() {
            return Ok(None);
        }
        let root = neg(c, &div(c, &subs(c, e, x, &c.zero())?, &slope));
        let part = ratio(c, &sub(c, &root, from), length)?;
        if !c.free_symbols(&part).is_empty() || sign(&part).is_none() {
            return Ok(None);
        }
        let inside = sign(&part) == Some(true) && sign(&sub(c, &c.one(), &part)) == Some(true);
        if inside && !places.contains(&part) {
            places.push(part);
        }
    }
    let Some(places) = in_order(c, places) else {
        return Ok(None);
    };
    let at = |part: &Expr| expand(c, &a2(c, from, &m2(c, part, length)));
    let mut out = vec![];
    for pair in places.windows(2) {
        let middle = at(&m2(c, &rat(c, 1, 2), &a2(c, &pair[0], &pair[1])))?;
        let Some(body) = plain(c, f, x, &middle)? else {
            return Ok(None);
        };
        out.push(Piece {
            from: at(&pair[0])?,
            to: at(&pair[1])?,
            body,
        });
    }
    Ok(Some(out))
}

fn switch(e: &Expr) -> bool {
    [
        Func::Abs,
        Func::Sign,
        Func::Heaviside,
        Func::Min,
        Func::Max,
        Func::Piecewise,
    ]
    .iter()
    .any(|f| is_func(e, *f))
}

/// Whether a real number is positive: `Some(false)` for zero too, `None` for
/// a number that isn't known as real.
fn sign(e: &Expr) -> Option<bool> {
    let known = bela_core::assume::facts(e);
    if known.extended_real() == Some(true) {
        known.positive()
    } else {
        None
    }
}

/// The places from left to right; `None` where the order of two is unknown.
fn in_order(c: &Context, places: Vec<Expr>) -> Option<Vec<Expr>> {
    let mut out: Vec<Expr> = vec![];
    for p in places {
        let mut at = out.len();
        for (i, q) in out.iter().enumerate() {
            if sign(&sub(c, q, &p))? {
                at = i;
                break;
            }
        }
        out.insert(at, p);
    }
    Some(out)
}

/// The differences whose signs decide a condition.
fn borders(c: &Context, condition: &Expr) -> Option<Vec<Expr>> {
    if is_true(condition) || is_false(condition) {
        return Some(vec![]);
    }
    match condition.node() {
        Node::Compound(Compound::And | Compound::Or, a) => {
            let parts: Option<Vec<Vec<Expr>>> = a.iter().map(|e| borders(c, e)).collect();
            Some(parts?.concat())
        }
        Node::Compound(
            Compound::StrictLessThan
            | Compound::LessThan
            | Compound::StrictGreaterThan
            | Compound::GreaterThan,
            a,
        ) => Some(vec![sub(c, &a[0], &a[1])]),
        _ => None,
    }
}

/// The function near `middle`, where no difference is zero.
fn plain(c: &Context, f: &Expr, x: &Expr, middle: &Expr) -> Result<Option<Expr>> {
    let mut f = f.clone();
    for _ in 0..16 {
        let found = atoms_where(&f, |e| switch(e) && has(e, x));
        let Some(e) = found
            .iter()
            .find(|e| !found.iter().any(|o| o != *e && has(e, o)))
        else {
            return Ok(Some(f));
        };
        let up = |e: &Expr| -> Result<Option<bool>> {
            let value = subs(c, e, x, middle)?;
            Ok(sign(&expand(c, &value)?))
        };
        let Node::Func(kind, a) = e.node() else {
            return Ok(None);
        };
        let new = match kind {
            Func::Abs => up(&a[0])?.map(|s| if s { a[0].clone() } else { neg(c, &a[0]) }),
            Func::Sign => up(&a[0])?.map(|s| int(c, if s { 1 } else { -1 })),
            Func::Heaviside => up(&a[0])?.map(|s| int(c, i64::from(s))),
            Func::Min | Func::Max => {
                let mut best = a[0].clone();
                for b in &a[1..] {
                    let Some(above) = up(&sub(c, b, &best))? else {
                        return Ok(None);
                    };
                    if above == (*kind == Func::Max) {
                        best = b.clone();
                    }
                }
                Some(best)
            }
            Func::Piecewise => {
                let mut value = None;
                for arm in a {
                    match decide(c, &arm.args()[1], &up)? {
                        Some(true) => {
                            value = Some(arm.args()[0].clone());
                            break;
                        }
                        Some(false) => {}
                        None => return Ok(None),
                    }
                }
                value
            }
            _ => None,
        };
        let Some(new) = new else {
            return Ok(None);
        };
        f = xreplace(&f, &[(e.clone(), new)])?;
    }
    Ok(None)
}

fn decide(
    c: &Context,
    condition: &Expr,
    up: &impl Fn(&Expr) -> Result<Option<bool>>,
) -> Result<Option<bool>> {
    if is_true(condition) || is_false(condition) {
        return Ok(Some(is_true(condition)));
    }
    let Node::Compound(kind, a) = condition.node() else {
        return Ok(None);
    };
    Ok(match kind {
        Compound::StrictLessThan | Compound::LessThan => up(&sub(c, &a[1], &a[0]))?,
        Compound::StrictGreaterThan | Compound::GreaterThan => up(&sub(c, &a[0], &a[1]))?,
        Compound::And | Compound::Or => {
            let all = *kind == Compound::And;
            let mut out = Some(all);
            for e in a {
                match decide(c, e, up)? {
                    Some(v) if v == all => {}
                    other => {
                        out = other;
                        break;
                    }
                }
            }
            out
        }
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The functions on the parts of the interval from 0 to 1.
    fn bodies(text: &str) -> Option<Vec<String>> {
        bela_engine::install_all();
        let c = Context::new();
        let read = |text: &str| {
            bela_parsing::sympy::parse_expr(&c, text)
                .unwrap_or_else(|_| panic!("cannot read {text}"))
        };
        let found = pieces(&c, &read(text), &read("x"), &c.zero(), &c.one()).expect("no error");
        found.map(|all| all.iter().map(|p| p.body.to_string()).collect())
    }

    #[test]
    fn a_number_that_is_not_real_has_no_side() {
        for text in ["Abs(x - I)", "Abs(x + I*(1 - x))", "sign(x - I)"] {
            assert_eq!(bodies(text), None, "{text}");
        }
    }

    #[test]
    fn parts_come_from_left_to_right() {
        let found = bodies("Heaviside(x - 2/3) + 2*Heaviside(x - 1/3)");
        let expected = ["0", "2", "3"].map(String::from).to_vec();
        assert_eq!(found, Some(expected));
    }
}
