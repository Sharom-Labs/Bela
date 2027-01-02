//! A solution of `P(D_x, D_y) u = r` for a homogeneous polynomial `P` and a
//! sum `r` of functions of one linear form each, such as `f(x) + g(x + y)`:
//! a repeated integral by that form, divided by the value of `P`.

use bela_core::{Context, Expr, Result};
use bela_ode::ode::util::*;

use crate::algebra::{antiderivative, degree, terms};

/// `None` when the operator or the right side has another form.
pub fn by_linear_forms(
    c: &Context,
    operator: &Expr,
    symbols: &[Expr; 2],
    right: &Expr,
    x: &Expr,
    y: &Expr,
) -> Result<Option<Expr>> {
    let [p, q] = symbols;
    let scale = dummy(c, "s");
    let scaled = c.subs_dict(
        operator,
        &[(p.clone(), m2(c, p, &scale)), (q.clone(), m2(c, q, &scale))],
    )?;
    let scaled = expand(c, &scaled)?;
    let Some(order) = degree(c, &scaled, &scale) else {
        return Ok(None);
    };
    let power = powi(c, &scale, order as i64);
    let rest = sub(c, &scaled, &m2(c, operator, &power));
    if order == 0 || !expand(c, &rest)?.is_zero() {
        return Ok(None);
    }
    let mut out = vec![];
    for t in terms(c, &expand(c, right)?) {
        let (by_x, by_y) = (diff(c, &t, x)?, diff(c, &t, y)?);
        let zero = c.zero();
        let (a, b) = if by_y.is_zero() {
            (c.one(), zero.clone())
        } else if by_x.is_zero() {
            (zero.clone(), c.one())
        } else {
            let k = simplify(c, &div(c, &by_y, &by_x))?;
            if has(&k, x) || has(&k, y) {
                return Ok(None);
            }
            (c.one(), k)
        };
        let value = c.subs_dict(operator, &[(p.clone(), a.clone()), (q.clone(), b.clone())])?;
        let mut value = factor(c, &value)?;
        // P(D)(x*H(s)) = P_p(a, b)*H^(order - 1) where P(a, b) is zero.
        let mut front = c.one();
        let mut times = order;
        if value.is_zero() {
            let places = [(p.clone(), a.clone()), (q.clone(), b.clone())];
            for (v, name) in [(x, p), (y, q)] {
                let slope = c.subs_dict(&diff(c, operator, name)?, &places)?;
                value = factor(c, &slope)?;
                front = v.clone();
                if !value.is_zero() {
                    break;
                }
            }
            times = order - 1;
        }
        if value.is_zero() {
            return Ok(None);
        }
        // t = h(s) for the form s = a*x + b*y
        let form = a2(c, &m2(c, &a, x), &m2(c, &b, y));
        let s = if is_symbol(&form) {
            form.clone()
        } else {
            integration_variable(c, &t)
        };
        let h = if a.is_zero() {
            subs(c, &t, y, &s)?
        } else {
            subs(c, &subs(c, &t, y, &zero)?, x, &s)?
        };
        let whole = repeated(c, &h, &s, times)?;
        let whole = subs_form(c, &whole, &s, &form)?;
        out.push(m2(c, &front, &div(c, &whole, &value)));
    }
    Ok(Some(add(c, out)))
}

fn integration_variable(c: &Context, e: &Expr) -> Expr {
    let taken = c.free_symbols(e);
    ["xi", "eta", "zeta", "tau", "sigma"]
        .iter()
        .map(|n| symbol(c, n))
        .find(|s| !taken.contains(s))
        .unwrap_or_else(|| dummy(c, "xi"))
}

/// The integral of `h` by `s`, `order` times: for an unknown `h` with the
/// integrals of `s**k*h` only.
fn repeated(c: &Context, h: &Expr, s: &Expr, order: usize) -> Result<Expr> {
    let mut whole = h.clone();
    for _ in 0..order {
        whole = antiderivative(c, &whole, s, &[])?;
        if has_integral(&whole) {
            break;
        }
    }
    if !has_integral(&whole) {
        return Ok(whole);
    }
    let (front, h) = as_independent(c, h, std::slice::from_ref(s), Some(false));
    let mut out = vec![];
    let inverse_factorial = |n: usize| mul(c, (1..=n as i64).map(|i| rat(c, 1, i)).collect());
    for k in 0..order {
        let rest = order - 1 - k;
        let sign = if k % 2 == 0 { 1 } else { -1 };
        out.push(mul(
            c,
            vec![
                int(c, sign),
                inverse_factorial(k),
                inverse_factorial(rest),
                powi(c, s, rest as i64),
                integral(c, &m2(c, &powi(c, s, k as i64), &h), s)?,
            ],
        ));
    }
    Ok(m2(c, &front, &add(c, out)))
}

/// The form for its variable, also as the upper end of integrals.
fn subs_form(c: &Context, e: &Expr, s: &Expr, form: &Expr) -> Result<Expr> {
    if s == form {
        return Ok(e.clone());
    }
    let mut names = vec![];
    for whole in atoms_where(e, is_integral) {
        let body = &whole.args()[0];
        names.push((
            dummy(c, "J"),
            whole.clone(),
            integral_lim(c, body, s, None, Some(form))?,
        ));
    }
    let hide: Vec<(Expr, Expr)> = names
        .iter()
        .map(|(j, e, _)| (e.clone(), j.clone()))
        .collect();
    let show: Vec<(Expr, Expr)> = names
        .iter()
        .map(|(j, _, e)| (j.clone(), e.clone()))
        .collect();
    xreplace(&subs(c, &xreplace(e, &hide)?, s, form)?, &show)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_high_order_has_exact_factorials() {
        bela_engine::install_all();
        let c = Context::new();
        let read = |text: &str| {
            bela_parsing::sympy::parse_expr(&c, text)
                .unwrap_or_else(|_| panic!("cannot read {text}"))
        };
        let (s, h) = (read("s"), read("h(s)"));
        let whole = repeated(&c, &h, &s, 23).expect("an integral");
        // Cauchy's formula: the integral of (s - r)**22*h(r)/22! over r. The
        // part with r**0 has the factor 1/22!.
        let factor = read("s**22/1124000727777607680000");
        let integral = c.integral_indef(&h, &s).expect("an integral");
        let part = c.mul([factor, integral]).expect("a product");
        assert!(terms(&c, &whole).contains(&part), "{whole}");
    }
}
