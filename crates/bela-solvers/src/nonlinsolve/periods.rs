//! Periodic values in a system. A value such as `2*n*pi` stands for one
//! value per integer `n`; an equation that mentions `n` selects the integers
//! for which it holds, so it can keep all of them, none, or some.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use crate::assume::{Fact, facts, is_number};
use crate::error::Result;
use crate::expr::{Compound, Expr};
use crate::set_node::{is_finiteset, is_imageset, set_kind};
use crate::solveset::verify::vanishes;
use crate::util::has;
use crate::{Context, Node};

/// An integer parameter of a periodic value and the set it ranges over.
pub(crate) type Period = (Expr, Expr);

/// For which values of the periods an expression vanishes.
pub(crate) enum Zeros {
    Always,
    Never,
    /// Exactly where one of these replacements applies.
    Only(Vec<(Expr, Replacement)>),
    Unknown,
}

pub(crate) struct Replacement {
    pub value: Expr,
    /// The period that takes the place of the replaced one, if any.
    pub period: Option<Period>,
}

/// The body of an `ImageSet` over integers (or one other base set), with
/// fresh parameters: two values never share a parameter by accident.
pub(crate) fn open_image(c: &Context, image: &Expr) -> Result<Option<(Expr, Vec<Period>)>> {
    if !is_imageset(image) {
        return Ok(None);
    }
    let lambda = &image.args()[0];
    let variables = c.lambda_variables(lambda)?;
    let bases: Vec<Expr> = match &image.args()[1..] {
        [base] if variables.len() == 1 => vec![base.clone()],
        [base]
            if set_kind(base) == Some(Compound::ProductSet)
                && base.args().len() == variables.len() =>
        {
            base.args().to_vec()
        }
        bases if bases.len() == variables.len() => bases.to_vec(),
        _ => return Ok(None),
    };
    let mut body = c.lambda_expr(lambda)?;
    let mut periods = vec![];
    for (variable, base) in variables.into_iter().zip(bases) {
        let fresh = if set_kind(&base) == Some(Compound::Integers) {
            c.dummy(Some("n"), &[(Fact::Integer, true)], None)?
        } else {
            c.dummy(Some("n"), &[], None)?
        };
        body = c.subs(&body, &variable, &fresh)?;
        periods.push((fresh, base));
    }
    Ok(Some((body, periods)))
}

/// The set of values `value` takes over the periods it mentions.
pub(crate) fn close_image(c: &Context, value: &Expr, periods: &[Period]) -> Result<Expr> {
    let used: Vec<&Period> = periods.iter().filter(|(n, _)| has(value, n)).collect();
    if used.is_empty() {
        return Ok(value.clone());
    }
    let mut body = value.clone();
    let mut variables = vec![];
    for (i, (n, _)) in used.iter().enumerate() {
        let name = if i == 0 {
            "n".to_string()
        } else {
            format!("k{i}")
        };
        let bound = c.dummy(Some(&name), &[], None)?;
        body = c.xreplace1(&body, n, &bound);
        variables.push(bound);
    }
    if let [(_, base)] = used[..] {
        let lambda = c.lambda1(&variables[0], &body)?;
        return c.imageset_new(&lambda, vec![base.clone()]);
    }
    let signature = c.tuple_(vec![c.tuple_(variables)]);
    let lambda = c.lambda_new(&signature, &body)?;
    let base = c.product_set(used.iter().map(|(_, base)| base.clone()).collect())?;
    c.imageset_new(&lambda, vec![base])
}

/// The values of the periods at which `e` vanishes.
pub(crate) fn zeros(c: &Context, e: &Expr, periods: &[Period]) -> Result<Zeros> {
    let used: Vec<&Period> = periods.iter().filter(|(n, _)| has(e, n)).collect();
    let constant = |zero: Option<bool>| match zero {
        Some(true) => Zeros::Always,
        Some(false) => Zeros::Never,
        None => Zeros::Unknown,
    };
    if used.is_empty() {
        return Ok(constant(vanishes(c, e)?));
    }
    let direct = facts(e).zero().or_else(|| facts(&c.expand_(e)).zero());
    if direct.is_some() {
        return Ok(constant(direct));
    }
    let integers = |p: &Period| set_kind(&p.1) == Some(Compound::Integers);
    if !used.iter().all(|p| integers(p)) {
        return Ok(Zeros::Unknown);
    }
    // a*n + b = 0 fixes n = -b/a, if that is an integer.
    for (n, _) in &used {
        let Some(parts) = c.linear_coeffs(e, std::slice::from_ref(n)) else {
            continue;
        };
        if facts(&parts[0]).zero() != Some(false) {
            continue;
        }
        let root = c.expand_(&c.div_r(&c.neg_(&parts[1]), &parts[0])?);
        match facts(&root).integer() {
            Some(true) => {
                let value = Replacement {
                    value: root,
                    period: None,
                };
                return Ok(Zeros::Only(vec![(n.clone(), value)]));
            }
            Some(false) => return Ok(Zeros::Never),
            None => {}
        }
    }
    let [(n, base)] = used[..] else {
        return Ok(Zeros::Unknown);
    };
    // Trigonometric and exponential residuals repeat: decide each residue
    // class of n for a few small moduli.
    for modulus in [2, 3, 4, 6, 12] {
        let mut kept = vec![];
        let mut decided = true;
        for residue in 0..modulus {
            let k = c.dummy(Some("n"), &[(Fact::Integer, true)], None)?;
            let value = c.add([c.mul([c.int(modulus), k.clone()])?, c.int(residue)])?;
            let at = c.expand_(&c.subs(e, n, &value)?);
            let zero = if has(&at, &k) {
                facts(&at).zero()
            } else {
                vanishes(c, &at)?
            };
            match zero {
                Some(true) => kept.push((
                    n.clone(),
                    Replacement {
                        value,
                        period: Some((k, base.clone())),
                    },
                )),
                Some(false) => {}
                None => {
                    decided = false;
                    break;
                }
            }
        }
        if decided {
            return Ok(match kept.len() {
                0 => Zeros::Never,
                k if k as i64 == modulus => Zeros::Always,
                _ => Zeros::Only(kept),
            });
        }
    }
    if c.free_symbols(e).len() == 1 && c.is_polynomial_in(e, n) {
        let roots = c.solveset(e, n, base)?;
        if set_kind(&roots) == Some(Compound::EmptySet) {
            return Ok(Zeros::Never);
        }
        if is_finiteset(&roots)
            && c.elements(&roots)
                .iter()
                .all(|r| is_number(r) && facts(r).integer() == Some(true))
        {
            let only = c.elements(&roots).iter().map(|r| {
                let value = r.clone();
                (
                    n.clone(),
                    Replacement {
                        value,
                        period: None,
                    },
                )
            });
            return Ok(Zeros::Only(only.collect()));
        }
    }
    Ok(Zeros::Unknown)
}

/// Whether `e` is a set rather than a value an equation can use.
pub(crate) fn is_opaque(e: &Expr) -> bool {
    !crate::build::logic::is_expr(e)
        || matches!(e.node(), Node::Compound(k, _) if k.is_relational())
}
