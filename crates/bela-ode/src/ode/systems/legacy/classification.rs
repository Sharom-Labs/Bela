use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `classify_sysode(eq, funcs)`.
pub fn classify_sysode_match(
    c: &Context,
    eqs: &[Expr],
    funcs: Option<&[Expr]>,
) -> Result<SysMatch> {
    let mut eq: Vec<Expr> = eqs
        .iter()
        .map(|e| {
            if is_eq(e) {
                sub(c, &lhs(e), &rhs(e))
            } else {
                e.clone()
            }
        })
        .collect();
    let t = first_t(c, &eq[0])?;
    let n = eq.len();
    if n == 1 {
        return value_err(
            "classify_sysode() works for systems of ODEs. For scalar ODEs, classify_ode should be used",
        );
    }
    let funcs: Vec<Expr> = match funcs {
        Some(f) => f.to_vec(),
        None => extract_funcs(&eq),
    };
    let mut uniq: Vec<Expr> = vec![];
    for f in funcs {
        if !uniq.contains(&f) {
            uniq.push(f);
        }
    }
    let funcs = uniq;
    if funcs.len() != eq.len() {
        return value_err(format!(
            "Number of functions given is not equal to the number of equations {}",
            list_str(&funcs)
        ));
    }
    let mut order: Vec<(Expr, usize)> = vec![];
    let mut func_dict: Vec<(usize, FuncEntry)> = vec![];
    let mut eq_no = 0usize;
    for func in &funcs {
        let mut max_order = 0;
        for (i, e) in eq.iter().enumerate() {
            let o = ode_order(e, func);
            if max_order < o {
                max_order = o;
                eq_no = i;
            }
        }
        match func_dict.iter_mut().find(|(k, _)| *k == eq_no) {
            Some(e) => e.1.push(func.clone()),
            None => func_dict.push((eq_no, vec![func.clone()])),
        }
        order.push((func.clone(), max_order));
    }
    let mut fl: Vec<FuncEntry> = vec![];
    for i in 0..func_dict.len() {
        let e = func_dict
            .iter()
            .find(|(k, _)| *k == i)
            .ok_or_else(|| Error::Key(i.to_string()))?;
        fl.push(e.1.clone());
    }
    for f in fl.iter().flatten() {
        if f.args().len() != 1 {
            return value_err(format!(
                "dsolve() and classify_sysode() work with functions of one variable only, not {}",
                sstr(f)
            ));
        }
    }
    let ord_of = |f: &Expr| {
        order
            .iter()
            .find(|(k, _)| k == f)
            .map(|(_, o)| *o)
            .unwrap_or(0)
    };
    let all_funcs: Vec<Expr> = fl.iter().flatten().cloned().collect();
    let mut func_coef: FuncCoeff = vec![];
    let mut is_linear = true;
    for (j, e) in eq.iter().enumerate() {
        for func in &all_funcs {
            // linearity_check(eqs, j, func, is_linear)
            for k in 0..=ord_of(func) {
                let dk = diffn(c, func, &t, k)?;
                let co = coeff(
                    c,
                    &collect(c, &expand(c, e)?, std::slice::from_ref(&dk), None)?,
                    &dk,
                );
                match func_coef
                    .iter_mut()
                    .find(|((a, b, cc), _)| *a == j && b == func && *cc == k)
                {
                    Some(en) => en.1 = co.clone(),
                    None => func_coef.push(((j, func.clone(), k), co.clone())),
                }
                if is_linear {
                    if co.is_zero() {
                        if k == 0 {
                            let mut cf =
                                as_independent(c, e, std::slice::from_ref(func), Some(true)).1;
                            for xr in 1..=ode_order(e, func) {
                                let dx = diffn(c, func, &t, xr)?;
                                cf = sub(c, &cf, &as_independent(c, e, &[dx], Some(true)).1);
                            }
                            if !cf.is_zero() {
                                is_linear = false;
                            }
                        } else if !as_independent(c, e, &[dk], Some(true)).1.is_zero() {
                            is_linear = false;
                        }
                    } else {
                        for f2 in &all_funcs {
                            let dep =
                                as_independent(c, &co, std::slice::from_ref(f2), Some(true)).1;
                            if !dep.is_zero() {
                                is_linear = false;
                            }
                        }
                    }
                }
            }
        }
    }
    let orders: Vec<usize> = order.iter().map(|(_, o)| *o).collect();
    let same_order = orders.iter().all(|o| *o == orders[0]);
    let type_of_equation = if same_order {
        let order_eq = orders[0];
        if is_linear {
            if n == 2 && order_eq == 1 {
                check_linear_2eq_order1(c, &eq, &fl, &func_coef)?
            } else {
                None
            }
        } else if n == 2 && order_eq == 1 {
            check_nonlinear_2eq_order1(c, &mut eq, &fl, &func_coef)?
        } else if n == 3 && order_eq == 1 {
            check_nonlinear_3eq_order1(c, &mut eq, &fl, &func_coef)?
        } else {
            None
        }
    } else {
        None
    };
    Ok(SysMatch {
        no_of_equation: n,
        eq,
        func: fl,
        order,
        func_coeff: func_coef,
        is_linear,
        type_of_equation,
    })
}

fn list_str(v: &[Expr]) -> String {
    format!("[{}]", v.iter().map(sstr).collect::<Vec<_>>().join(", "))
}

/// `classify_sysode(eq, funcs)` as its dict.
pub fn classify_sysode(c: &Context, eqs: &[Expr], funcs: Option<&[Expr]>) -> Result<Dict> {
    let m = classify_sysode_match(c, eqs, funcs)?;
    let mut d = Dict::new();
    d.set("no_of_equation", Val::Int(m.no_of_equation as i64));
    d.set("eq", Val::Exprs(m.eq));
    d.set("func", Val::Systems(m.func));
    d.set("order", Val::Order(m.order));
    let mut fcs = vec![];
    for ((j, f, k), v) in m.func_coeff {
        fcs.push(tuple(
            c,
            vec![c.integer(j as i64), f, c.integer(k as i64), v],
        ));
    }
    d.set("func_coeff", Val::Exprs(fcs));
    d.set("is_linear", Val::Bool(m.is_linear));
    d.set(
        "type_of_equation",
        m.type_of_equation.map_or(Val::None, Val::Str),
    );
    Ok(d)
}
