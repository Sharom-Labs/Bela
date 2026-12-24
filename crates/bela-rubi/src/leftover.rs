//! Sums with integrals that no rule could do. A rule often leaves one that
//! another term has with the opposite sign: `x*sech(x)**(-5/2)` leaves `3/5` of
//! the integral of `x*sech(x)**(-1/2)`, which has no elementary form.
use bela_core::Expr;
use bela_language::{Session, Value};

/// `v` as `closed + sum(factor*left)`, where `left` are the integrals and
/// whatever holds one. `false` if some factor isn't an expression.
pub(crate) fn collect(
    s: &mut Session,
    v: &Value,
    factor: &Expr,
    closed: &mut Vec<Expr>,
    left: &mut Vec<(Value, Vec<Expr>)>,
) -> Result<bool, String> {
    let product =
        |s: &Session, factors: Vec<Expr>| s.context.mul(factors).map_err(|e| e.to_string());
    if !crate::shared::contains_int(s, v) {
        let Ok(e) = s.native_expression(v) else {
            return Ok(false);
        };
        closed.push(product(s, vec![factor.clone(), e])?);
        return Ok(true);
    }
    if let Value::Call(head, args) = v {
        let head = s.held_term(head);
        match head.sym() {
            Some("Plus") => {
                for a in args {
                    if !collect(s, a, factor, closed, left)? {
                        return Ok(false);
                    }
                }
                return Ok(true);
            }
            Some("Times" | "Star") => {
                let (mut inside, mut front) = (None, vec![factor.clone()]);
                for a in args {
                    if !crate::shared::contains_int(s, a) {
                        let Ok(e) = s.native_expression(a) else {
                            return Ok(false);
                        };
                        front.push(e);
                    } else if inside.replace(a).is_some() {
                        return Ok(false);
                    }
                }
                let Some(inside) = inside else {
                    return Ok(false);
                };
                let factor = product(s, front)?;
                return collect(s, inside, &factor, closed, left);
            }
            _ => (),
        }
    }
    match left.iter_mut().find(|(known, _)| known == v) {
        Some((_, factors)) => factors.push(factor.clone()),
        None => left.push((v.clone(), vec![factor.clone()])),
    }
    Ok(true)
}

/// The sum of the `parts`, without the integrals that cancel.
pub(crate) fn sum(s: &mut Session, parts: Vec<Value>) -> Result<Value, String> {
    let open = parts
        .iter()
        .filter(|v| crate::shared::contains_int(s, v))
        .count();
    if open > 1 {
        let (mut closed, mut left) = (vec![], vec![]);
        let one = s.context.one();
        let mut fits = true;
        for part in &parts {
            fits = fits && collect(s, part, &one, &mut closed, &mut left)?;
        }
        if fits {
            let mut cancel = true;
            for (_, factors) in left {
                let factor = s.context.add(factors).map_err(|e| e.to_string())?;
                cancel = cancel
                    && crate::eval::is_zero(&s.context, &factor).map_err(|e| e.to_string())?;
            }
            if cancel {
                let total = s.context.add(closed).map_err(|e| e.to_string())?;
                return Ok(Value::Expr(total));
            }
        }
    }
    s.evaluate_value(s.call_value("Plus", parts))
}
