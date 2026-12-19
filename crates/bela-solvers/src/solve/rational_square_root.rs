//! Solve one rational equation containing a principal square root of an
//! affine expression. Retain a range guard instead of simplifying the
//! original equation after substituting a large radical into it.

use crate::assume::{Fact, ask, commutes};
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node};
use crate::hash::ExprMap;
use crate::number::Number;
use crate::traverse::{has, has_node, post_order};
use bela_polytools::options::PolyOpts;
use bela_polytools::prelude::{
    OptionsConstructContext as _, PolyApiRepresentationContext as _, RootsContext as _,
    RootsResultsContext as _,
};
use bela_polytools::roots::RootsOpts;

use super::linear::SolveLinearContextInternal as _;
use super::{Sol, SolveFlags};

pub(super) fn solve(
    c: &Context,
    f: &Expr,
    x: &Expr,
    flags: &SolveFlags,
) -> Result<Option<Vec<Sol>>> {
    if !flags.check
        || !flags.cubics
        || flags.simplify == Some(true)
        || flags.implicit
        || !matches!(x.node(), Node::Symbol(s) if s.given().is_empty() && s.subclass().is_none())
        || !matches!(f.node(), Node::Add(_))
        || f.needs_host()
        || f.has_units()
        || !commutes(f)
        || has_node(f, |e| matches!(e.as_number(), Some(Number::Float(_))))
    {
        return Ok(None);
    }
    let mut base = None;
    let mut powers = vec![];
    for e in post_order(std::slice::from_ref(f)) {
        let Node::Pow([b, p]) = e.node() else {
            continue;
        };
        let Some(Number::Rational(r)) = p.as_number() else {
            continue;
        };
        if !has(b, x) {
            continue;
        }
        if r.denom() != &2.into() || base.as_ref().is_some_and(|other| other != b) {
            return Ok(None);
        }
        base = Some(b.clone());
        powers.push((e.clone(), c.integer(r.numer().clone())));
    }
    let Some(base) = base else { return Ok(None) };
    // Single-root expressions already have a cheap inversion path. Here
    // the rational factors also use the affine square root's base.
    if !powers.iter().any(|(_, e)| *e == c.int(-1)) || !powers.iter().any(|(_, e)| e.is_one()) {
        return Ok(None);
    }
    let Some(parts) = c.linear_coeffs(&base, std::slice::from_ref(x)) else {
        return Ok(None);
    };
    let [scale, shift] = parts.as_slice() else {
        return Ok(None);
    };
    // With a homogeneous base, scale=0 is already a pole of the
    // reciprocal square root. An affine shift would require a separate
    // zero-scale equation unless scale is known nonzero.
    if scale.is_zero()
        || !commutes(scale)
        || !commutes(shift)
        || (!shift.is_zero() && ask(scale, Fact::Zero) != Some(false))
    {
        return Ok(None);
    }

    let u = c.dummy(Some("w"), &[], None)?;
    let inverse = c.div(&c.sub(&c.pow_(&u, &c.int(2)), shift)?, scale)?;
    let replacements: ExprMap<Expr> = powers
        .into_iter()
        .map(|(e, p)| (e, c.pow_(&u, &p)))
        .collect();
    let transform = |e: &Expr| c.xreplace1(&c.xreplace_one(e, &replacements), x, &inverse);
    let Node::Add(terms) = f.node() else {
        unreachable!()
    };
    let (dependent, constant): (Vec<_>, Vec<_>) = terms.iter().cloned().partition(|t| has(t, x));
    let constant = c.add_(constant);
    // Treat a composite constant as one coefficient: powers of the
    // coefficients in Cardano must not expand that independent expression.
    let block = if !constant.args().is_empty() {
        Some(c.dummy(Some("C"), &[], None)?)
    } else {
        None
    };
    let transformed = if let Some(block) = &block {
        c.add_(
            dependent
                .iter()
                .map(transform)
                .chain(std::iter::once(block.clone()))
                .collect(),
        )
    } else {
        transform(f)
    };
    let restore = |e: &Expr| {
        block
            .as_ref()
            .map_or_else(|| e.clone(), |d| c.xreplace1(e, d, &constant))
    };
    let (numerator, denominator) = c.as_numer_denom(&c.together_(&transformed));
    if !c.is_polynomial_in(&numerator, &u) || !c.is_polynomial_in(&denominator, &u) {
        return Ok(None);
    }
    let gens = std::slice::from_ref(&u);
    let Ok(poly) = c.poly_new_opts(
        &numerator,
        &PolyOpts {
            composite: Some(true),
            ..PolyOpts::with_gens(gens)
        },
    ) else {
        return Ok(None);
    };
    if c.poly_degree(&poly, 0) != Some(3) || c.free_symbols(&numerator).len() < 3 {
        return Ok(None);
    }
    let opts = RootsOpts {
        auto: true,
        cubics: true,
        trig: false,
        quartics: false,
        quintics: false,
    };
    let Ok(raw) = c.roots_poly(&poly, opts, true) else {
        return Ok(None);
    };
    let roots = c.roots_merge(raw);
    if roots.iter().map(|(_, m)| m).sum::<usize>() != 3 {
        return Ok(None);
    }

    let zero = c.zero();
    let rel = |k, lhs: &Expr| c.logic_unevaluated(k, vec![lhs.clone(), zero.clone()]);
    let mut poles = c
        .simple_dens(f, &[])
        .iter()
        .map(transform)
        .collect::<Vec<_>>();
    if let Some(captured) = &flags.denominators {
        for factor in captured {
            let pole = transform(factor);
            if !poles.contains(&pole) {
                poles.push(pole);
            }
        }
    }
    poles.extend([scale.clone(), denominator, c.poly_lc(&poly)]);
    let mut out = vec![];
    for (root, _) in roots {
        let root = restore(&root);
        let re = c.intern(Node::Func(Func::Re, vec![root.clone()].into()));
        let im = c.intern(Node::Func(Func::Im, vec![root.clone()].into()));
        // sqrt(u^2) = u exactly in the open right half-plane together
        // with the nonnegative imaginary ray. This includes u=0 unless
        // an actual pole rules it out.
        let boundary = c.and_or(
            true,
            vec![
                rel(Compound::Equality, &re)?,
                rel(Compound::GreaterThan, &im)?,
            ],
        )?;
        let range = c.and_or(
            false,
            vec![rel(Compound::StrictGreaterThan, &re)?, boundary],
        )?;
        let mut guards = vec![range];
        for pole in poles.iter().chain(c.simple_dens(&root, &[]).iter()) {
            let value = restore(&c.xreplace1(pole, &u, &root));
            if value.is_zero() {
                guards.push(c.boolean(false));
                break;
            }
            if !value.as_number().is_some_and(|n| n.is_exact()) {
                guards.push(rel(Compound::Unequality, &value)?);
            }
        }
        let condition = c.and_or(true, guards)?;
        if crate::set_node::is_false(&condition) {
            continue;
        }
        let answer = c.xreplace1(&inverse, &u, &root);
        let guarded = c.func(
            Func::Piecewise,
            &[
                c.expr_cond_pair_new(&answer, &condition)?,
                c.expr_cond_pair_new(&c.nan(), &c.boolean(true))?,
            ],
        )?;
        out.push(vec![(x.clone(), guarded)]);
    }
    Ok(Some(out))
}
