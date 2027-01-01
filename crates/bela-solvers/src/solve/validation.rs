//! Candidate-domain checks adopted from SymPy master #30567 and #30775,
//! plus the finite-coefficient safeguard (verified SymPy bug 11).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::RootContext as _;

use super::{Sol, SolveFlags};
use crate::assume::{facts, is_number};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::set_node::is_false;
use crate::solveset::invert_range::real_range;
use crate::util::has_where;
use bela_polytools::prelude::{
    PolyApiContext as _, PolyApiDivisionContext as _, PolyFactorizationContext as _,
    PolyMoreContext as _, RootofContext as _,
};

/// The ordinary finite-list output cannot carry the range condition for
/// a formal inverse of an isolated principal power. For positive real p,
/// nonnegative real a gives a valid principal inverse of x**p = a. If
/// the assumptions do not establish that range for these parameterized
/// equations, leave the equation unsolved rather than publishing a root.
/// The public compatibility check covers real targets whose possible signs
/// disagree about existence. Internal solvers also require a proof for
/// complex targets before treating the inverse as unconditional.
pub(super) fn unproved_principal_power_inverse(
    c: &Context,
    equation: &Expr,
    symbol: &Expr,
    check: bool,
    real_root_only: bool,
) -> bool {
    let (constant, dependent) = c.indep_add(equation, symbol);
    let (coefficient, power) = c.indep_mul(&dependent, symbol);
    let Node::Pow([base, exponent]) = power.node() else {
        return false;
    };
    if base != symbol {
        return false;
    }
    let root = exponent == &c.half();
    if !root
        && !(matches!(exponent.node(), Node::Symbol(_))
            && facts(exponent).positive() == Some(true)
            && facts(exponent).integer() != Some(true))
    {
        return false;
    }
    let rhs = if coefficient == c.int(-1) {
        constant
    } else if coefficient.is_one() {
        c.neg_(&constant)
    } else {
        return false;
    };
    if root && c.free_symbols(&rhs).is_empty() {
        // The existing concrete branch checks already decide this case.
        return false;
    }
    (!real_root_only || (root && facts(&rhs).real() == Some(true)))
        && facts(&rhs).nonnegative() != Some(true)
        // Checked square-root solving already rejects a provably negative
        // real RHS. Keep its empty-set result instead of a refusal.
        && !(root && check && facts(&rhs).negative() == Some(true))
}

/// Reject opposite signs before a hyperbolic rewrite hides the sign of tanh.
pub(super) fn misses_tanh_sign(c: &Context, equation: &Expr, symbol: &Expr) -> Result<bool> {
    let (constant, dependent) = c.indep_add(equation, symbol);
    let (coefficient, main) = c.indep_mul(&dependent, symbol);
    if !matches!(main.node(), Node::Func(crate::expr::Func::Tanh, _))
        || facts(&coefficient).zero() != Some(false)
        || facts(&coefficient).finite() != Some(true)
    {
        return Ok(false);
    }
    let target = c.neg_(&c.div_r(&constant, &coefficient)?);
    let primal = facts(&main);
    let image = facts(&target);
    Ok(
        (primal.positive() == Some(true) && image.nonpositive() == Some(true))
            || (primal.negative() == Some(true) && image.nonnegative() == Some(true)),
    )
}

/// Whether `equation` is `F(g(x)) = target` with a principal root or inverse
/// function `F` and a real target that the assumptions place outside the
/// values of `F`: `asin(x) = 2`, or `sqrt(x) = n` with `n` negative. No `x`
/// solves it. A target that can lie on either side has the generic inverse.
pub(super) fn misses_principal_range(c: &Context, equation: &Expr, symbol: &Expr) -> Result<bool> {
    let (constant, dependent) = c.indep_add(equation, symbol);
    let (coefficient, main) = c.indep_mul(&dependent, symbol);
    let range = match main.node() {
        Node::Func(func, _) => real_range(c, *func)?,
        Node::Pow([_, exponent]) if exponent == &c.half() => {
            Some(c.interval(&c.zero(), &c.oo(), false, true)?)
        }
        _ => None,
    };
    let Some(range) = range else {
        return Ok(false);
    };
    let target = c.neg_(&c.div_r(&constant, &coefficient)?);
    Ok(facts(&target).real() == Some(true) && is_false(&c.contains_new(&target, &range, true)?))
}

/// Whether `residual`, which is not zero for all values of its symbols, is zero
/// at some of a few points, and so probably on a whole region of them:
/// `sqrt(a**2) + a` is zero where the real part of `a` is negative.
pub(super) fn vanishes_on_region(c: &Context, residual: &Expr) -> Result<bool> {
    let relational = matches!(residual.node(), Node::Compound(k, _) if k.is_relational());
    if relational || has_where(residual, nonfinite_literal) {
        return Ok(false);
    }
    c.zero_at_some_point(residual)
}

/// The error for solutions that `solve` has no form for.
pub(super) fn holds_on_region() -> Error {
    Error::NotImplemented(
        "an equation holds on a region, or for some values of the parameters only, which solve \
         cannot represent; use solveset"
            .into(),
    )
}

fn nonfinite_literal(value: &Expr) -> bool {
    matches!(
        value.node(),
        Node::Special(
            Special::NaN | Special::ComplexInfinity | Special::Infinity | Special::NegativeInfinity
        )
    )
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolveValidationContextInternal {
    /// A captured denominator must not become zero or definitely non-finite.
    /// Unknown symbolic finiteness is not evidence for discarding a solution.
    fn solve_reject_denominator(
        &self,
        denominator: &Expr,
        solution: &mut Sol,
        flags: &SolveFlags,
    ) -> Result<bool>;
    /// Do not run full product checksol on costly polynomial algebraic roots.
    /// Substitute non-polynomial factors and polynomials containing nonfinite
    /// literals. Select Piecewise branches before asking about finiteness
    /// (an inactive infinity is valid).
    fn solve_reject_factor(&self, factor: &Expr, solution: &Sol) -> Result<bool>;
}

impl SolveValidationContextInternal for crate::Context {
    fn solve_reject_denominator(
        &self,
        denominator: &Expr,
        solution: &mut Sol,
        flags: &SolveFlags,
    ) -> Result<bool> {
        // Certify a pole at an indexed algebraic root by reducing the
        // original polynomial denominator modulo its defining polynomial.
        // Approximate evaluation of a CRootOf must not decide this case.
        if let [(symbol, root)] = solution.as_slice()
            && matches!(root.node(), Node::Compound(Compound::CRootOf, _))
            && let Ok((defining, _)) = self.rootof_parts(root)
        {
            use bela_polys::domain::Dom;
            let gens = std::slice::from_ref(symbol);
            if let Ok(d) = self.poly_new_dom(denominator, gens, &Dom::QQ)
                && let Ok(p) = self.poly_to_field(&defining)
            {
                // Both representations are univariate; only their
                // coefficients matter, not the names of their generators.
                let p = bela_polytools::poly::Poly {
                    gens: gens.to_vec(),
                    ..p
                };
                if let Ok(remainder) = self.poly_rem(&d, &p) {
                    let constant = self.poly_as_expr(&remainder);
                    if constant.is_zero() {
                        return Ok(true);
                    }
                    if constant.as_number().is_some() {
                        return Ok(false);
                    }
                }
            }
        }
        let value = self.subs_dict(denominator, solution)?;
        // solve() handles these parameters generically. A finite nonzero
        // point disproves an identically vanishing denominator, not the
        // existence of poles on particular parameter fibers.
        if flags.numerical
            && !value.args().is_empty()
            && (bela_core::ext::simplify_residual::exact_rational_nonzero_witness(self, &value)
                || bela_result_checkers::refutes_zero_identity(&value))
        {
            return Ok(false);
        }
        let proof = crate::checksol::CheckOpts {
            // A small denominator is not a pole. This check may discard a
            // candidate only after an exact simplification to zero.
            numerical: false,
            force: false,
            ..flags.check_opts()
        };
        if self.checksol_mut(denominator, solution, proof)? == Some(true) {
            return Ok(true);
        }
        let value = self.subs_dict(denominator, solution)?;
        Ok(is_number(&value) && facts(&value).finite() == Some(false))
    }
    fn solve_reject_factor(&self, factor: &Expr, solution: &Sol) -> Result<bool> {
        if solution
            .iter()
            .all(|(symbol, _)| self.is_polynomial_in(factor, symbol))
            // Polynomial in the solved symbols does not imply finite
            // coefficients: (zoo - x)*x is undefined at both formal roots.
            // Retain the algebraic-root shortcut only without these literals.
            && !has_where(factor, nonfinite_literal)
        {
            return Ok(false);
        }
        let value = self.subs_dict(factor, solution)?;
        Ok(facts(&value).finite() == Some(false) || nonfinite_literal(&value))
    }
}
