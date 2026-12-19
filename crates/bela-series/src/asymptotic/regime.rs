//! Embed one small ratio in a one-parameter family without changing any
//! exact assumptions. The caller orients the held relation (small, scale).
use bela_core::assume::facts;
use bela_core::build::expr_series_support::{has_order, is_order, order_expr};
use bela_core::{Compound, Context, Error, Expr, Node, Result};

use crate::differential_operator::spectrum;
use crate::summation::power;

pub mod accuracy;
pub mod multiple;

/// Resource limit shared by symbolic approximation and numeric certification.
pub const MAX_DEGREE: usize = 64;

pub struct Family {
    pub expression: Expr,
    source: Expr,
    pub parameter: Expr,
    pub small: Expr,
    pub scale: Expr,
    pub ratio: Expr,
}

#[derive(Clone)]
pub struct Expansion {
    /// Kept terms in the original quantities.
    pub terms: Expr,
    /// Asymptotic order, not a bound at any particular ratio.
    pub big_o: Option<Expr>,
    pub up_to: usize,
    /// Kept terms in the fresh expansion parameter (for certification).
    pub polynomial: Expr,
    pub parameter: Expr,
    pub ratio: Expr,
    pub scale: Expr,
    pub germ: Option<Expr>,
    pub entire: bool,
    multivariate: bool,
    borel_source: Option<std::sync::Arc<Expansion>>,
}

impl Expansion {
    pub fn require_univariate(&self) -> Result<()> {
        if self.multivariate {
            Err(Error::Unsupported(
                "this series operation needs one small ratio, not a joint expansion".into(),
            ))
        } else {
            Ok(())
        }
    }

    pub fn radius(&self, c: &Context) -> Result<Expr> {
        self.require_univariate()?;
        if self.entire {
            return Ok(c.oo());
        }
        let germ = self.germ.as_ref().ok_or_else(|| Error::Unsupported(
            "a finite prefix does not determine the convergence radius; keep the source germ, or use an approximant".into()))?;
        if spectrum::is_held(germ) {
            return Ok(c.zero());
        }
        power::radius(c, germ, &self.parameter)
    }

    pub fn borel(&self, c: &Context) -> Result<Self> {
        self.require_univariate()?;
        let polynomial = power::borel_transform(c, &self.polynomial, &self.parameter, self.up_to)?;
        let germ = self
            .germ
            .as_ref()
            .and_then(|e| power::factorial_ratio(c, e, &self.parameter))
            .map(|q| {
                let a = c.rational(
                    crate::Integer::from_big(q.numer().clone()),
                    crate::Integer::from_big(q.denom().clone()),
                )?;
                c.div(
                    &c.one(),
                    &c.sub(&c.one(), &c.mul([a, self.parameter.clone()])?)?,
                )
            })
            .transpose()?;
        // A power series with a positive radius (in particular an entire
        // one) becomes entire under division by n!, by the root test.
        let entire = self
            .radius(c)
            .is_ok_and(|r| r == c.oo() || facts(&r).positive() == Some(true));
        let terms = c.replace_free(&polynomial, &[(self.parameter.clone(), self.ratio.clone())])?;
        Ok(Self {
            terms,
            polynomial,
            germ,
            entire,
            multivariate: false,
            borel_source: Some(std::sync::Arc::new(self.clone())),
            big_o: self.big_o.clone(),
            up_to: self.up_to,
            parameter: self.parameter.clone(),
            ratio: self.ratio.clone(),
            scale: self.scale.clone(),
        })
    }

    /// Multiply each known coefficient by its factorial. Unless the forward
    /// transform retained the complete source, make no convergence claim.
    pub fn inverse_borel(&self, c: &Context) -> Result<Self> {
        self.require_univariate()?;
        if let Some(source) = &self.borel_source {
            return Ok((**source).clone());
        }
        let mut factorial = num_bigint::BigInt::from(1u8);
        let coefficients = power::coefficients(c, &self.polynomial, &self.parameter, self.up_to)?;
        let scaled = coefficients
            .into_iter()
            .enumerate()
            .map(|(n, a)| {
                if n > 0 {
                    factorial *= n;
                }
                c.mul([a, c.integer(crate::Integer::from_big(factorial.clone()))])
            })
            .collect::<Result<Vec<_>>>()?;
        let polynomial = power::polynomial(c, &scaled, &self.parameter)?;
        let terms = c.replace_free(&polynomial, &[(self.parameter.clone(), self.ratio.clone())])?;
        Ok(Self {
            polynomial,
            terms,
            germ: None,
            entire: false,
            borel_source: None,
            ..self.clone()
        })
    }
}

/// Substitute arithmetic inputs without canonicalizing the changed DAG.
fn raw_embedding(c: &Context, source: &Expr, replacements: &[(Expr, Expr)]) -> Result<Expr> {
    let mut map = std::collections::HashMap::<usize, Expr>::new();
    for e in bela_core::traverse::post_order_objects(std::slice::from_ref(source)) {
        let next = if let Some((_, substitution)) = replacements.iter().find(|(from, _)| *from == e)
        {
            substitution.clone()
        } else {
            let args: Vec<_> = e.args().iter().map(|a| map[&a.id()].clone()).collect();
            if args.iter().zip(e.args()).all(|(a, b)| a.id() == b.id()) {
                e.clone()
            } else if matches!(
                e.node(),
                Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(_, _)
            ) {
                c.rebuild_raw(e.node(), args)
            } else {
                return Err(Error::Unsupported(
                    "cannot certify an embedded relation through this expression head".into(),
                ));
            }
        };
        map.insert(e.id(), next);
    }
    Ok(map.remove(&source.id()).expect("source visited"))
}

impl Family {
    pub fn new(c: &Context, expression: &Expr, small: &Expr, scale: &Expr) -> Result<Self> {
        if small == scale || facts(scale).zero() == Some(true) {
            return Err(Error::InvalidArgument(
                "a small ratio needs a nonzero fixed reference distinct from the numerator".into(),
            ));
        }
        // The reference must remain unchanged by the embedding.
        let parameter = c.real_dummy("ratio");
        if c.replace_free(scale, &[(small.clone(), parameter.clone())])? != *scale {
            return Err(Error::InvalidArgument(
                "the reference depends on the small quantity; state the ratio directly against 1"
                    .into(),
            ));
        }
        let ratio = c.div(small, scale)?;
        let replacement = c.mul([parameter.clone(), scale.clone()])?;
        let family = c.replace_free(expression, &[(small.clone(), replacement)])?;
        if family == *expression && !matches!(small.node(), Node::Symbol(_)) {
            return Err(Error::InvalidArgument(
                "the small quantity is not present as a subexpression; expand before substituting its value or rewriting it".into(),
            ));
        }
        Ok(Self {
            expression: family,
            source: expression.clone(),
            parameter,
            small: small.clone(),
            scale: scale.clone(),
            ratio,
        })
    }

    /// The evaluator must see the original arithmetic DAG: canonicalizing
    /// the embedding may round Floats, erase a singularity, or select a
    /// branch using a symbol's exact assumptions. The ball path declines
    /// changed nodes whose domain/scope it cannot interpret mechanically.
    fn numeric_embedding(&self, c: &Context, source: &Expr) -> Result<Expr> {
        let substitution = c.raw_mul(vec![self.parameter.clone(), self.scale.clone()]);
        raw_embedding(c, source, &[(self.small.clone(), substitution)])
    }

    fn cut(&self, c: &Context, up_to: usize, side: &str) -> Result<(Expr, Option<Expr>)> {
        let terms = c.series(
            &self.expression,
            Some(&self.parameter),
            &c.zero(),
            (up_to + 1) as i64,
            side,
            None,
            &c.zero(),
        )?;
        let (orders, kept): (Vec<_>, Vec<_>) =
            c.make_add_args(&terms).into_iter().partition(is_order);
        if orders.len() > 1 || kept.iter().any(has_order) {
            return Err(Error::Unsupported(
                "could not isolate the series remainder".into(),
            ));
        }
        Ok((c.add(kept)?, orders.into_iter().next()))
    }

    pub fn expand(&self, c: &Context, up_to: usize) -> Result<Expansion> {
        if up_to > MAX_DEGREE {
            return Err(Error::InvalidArgument(format!(
                "up_to= must be between 0 and {MAX_DEGREE}"
            )));
        }
        let right = facts(&self.ratio).positive() == Some(true);
        let left = facts(&self.ratio).negative() == Some(true);
        let side = if left { "-" } else { "+" };
        let formal = power::factorial_ratio(c, &self.expression, &self.parameter);
        let quartic = spectrum::is_held(&self.expression);
        let (polynomial, mut order) = if quartic {
            if !right {
                return Err(Error::Unsupported(
                    "quartic perturbation requires a positive small ratio".into(),
                ));
            }
            let kept = spectrum::cut(c, &self.expression, &self.parameter, up_to)?;
            let next = c.pow(&self.parameter, &c.int_((up_to + 1) as i64))?;
            (kept, Some(c.order_x(&next, &self.parameter)?))
        } else if let Some(a) = &formal {
            let kept = power::factorial_cut(c, a, &self.parameter, up_to)?;
            let next = c.pow(&self.parameter, &c.int_((up_to + 1) as i64))?;
            (kept, Some(c.order_x(&next, &self.parameter)?))
        } else {
            self.cut(c, up_to, side)?
        };
        if !quartic
            && formal.is_none()
            && !right
            && !left
            && self.cut(c, up_to, "-")? != (polynomial.clone(), order.clone())
        {
            return Err(Error::Unsupported(
                "the two real approaches give different series; use a quantity with a known sign"
                    .into(),
            ));
        }
        // Recover a skipped parity slot (e.g. the relativistic expansion at
        // degree 4 has order 6). Never keep any terms beyond `up_to`.
        if !quartic
            && formal.is_none()
            && order.is_some()
            && let Ok((extra_terms, Some(extra_order))) = self.cut(c, up_to + 1, side)
            && extra_terms == polynomial
            && (right
                || left
                || self
                    .cut(c, up_to + 1, "-")
                    .is_ok_and(|r| r == (extra_terms, Some(extra_order.clone()))))
        {
            order = Some(extra_order);
        }
        let show = |e| c.replace_free(e, &[(self.parameter.clone(), self.ratio.clone())]);
        let terms = show(&polynomial)?;
        let big_o = match order {
            Some(o) if matches!(self.small.node(), Node::Symbol(_)) => {
                // Keep the ratio explicit in the held bound rather than
                // canonicalizing away the constant scale. The limit variable
                // is the original small quantity, not the fixed reference.
                Some(
                    c.intern(Node::Compound(
                        Compound::Order,
                        vec![
                            show(order_expr(&o)?)?,
                            c.tuple_(vec![self.small.clone(), c.zero()]),
                        ]
                        .into(),
                    )),
                )
            }
            // A compound or numeric small quantity is not a valid Order
            // variable. Keep the asymptotic error in the formal ratio instead
            // of substituting its actual value into the limit specification.
            order => order,
        };
        Ok(Expansion {
            terms,
            big_o,
            up_to,
            polynomial,
            parameter: self.parameter.clone(),
            ratio: self.ratio.clone(),
            scale: self.scale.clone(),
            germ: Some(self.expression.clone()),
            entire: false,
            multivariate: false,
            borel_source: None,
        })
    }
}

#[cfg(test)]
mod tests;
