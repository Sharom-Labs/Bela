//! `MatPow` and `Inverse` (`matpow.py`, `inverse.py`).

use super::{MatClass, as_int, class, is_explicit, is_matrix, is_square, raw};
use crate::build::memo::{DUMMY_GENERATOR, Memo, clear, memoized_if};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

/// `MatPow(base, exp)`, unevaluated.
pub fn new(ctx: &Context, base: &Expr, exp: &Expr) -> Result<Expr> {
    if !is_matrix(base) {
        return Err(Error::Type("MatPow base should be a matrix".into()));
    }
    if is_square(base)? == Some(false) {
        return Err(Error::NonSquare(format!(
            "Power of non-square matrix {}",
            super::py_str(base)
        )));
    }
    Ok(raw(ctx, MatClass::MatPow, vec![base.clone(), exp.clone()]))
}

/// `Inverse(mat)`.
pub fn inverse(ctx: &Context, mat: &Expr, exp: Option<&Expr>) -> Result<Expr> {
    if !is_matrix(mat) {
        return Err(Error::Type("mat should be a matrix".into()));
    }
    if is_square(mat)? == Some(false) {
        return Err(Error::NonSquare(format!(
            "Inverse of non-square matrix {}",
            super::py_str(mat)
        )));
    }
    let exp = exp.cloned().unwrap_or_else(|| ctx.int(-1));
    Ok(raw(ctx, MatClass::Inverse, vec![mat.clone(), exp]))
}

/// `MatPow.doit(deep=False)`: combine nested powers, delegate explicit
/// bases, and handle the exponents 1, 0 and -1 before the base's
/// `_eval_power`.
pub fn doit_shallow(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let (mut base, mut exp) = (e.args()[0].clone(), e.args()[1].clone());
    // (X**a)**b is X**(a*b) for integers b only: (X**2)**(1/2) is not X
    // where X has a negative eigenvalue.
    while matches!(class(&base), Some(MatClass::MatPow | MatClass::Inverse))
        && crate::assume::ask(&exp, crate::assume::Fact::Integer) == Some(true)
    {
        exp = ctx.mul_(vec![exp, base.args()[1].clone()]);
        base = base.args()[0].clone();
    }
    if is_explicit(&base) {
        return super::ops::explicit_pow(&base, &exp);
    }
    if exp.is_one() {
        return Ok(base);
    }
    if exp.is_zero() {
        return super::special::identity(&ctx, &super::shape(&base)?.0);
    }
    if as_int(&exp) == Some(-1) {
        let inv = inverse(&ctx, &base, None)?;
        if !super::doit::inv_expand() {
            // `Inverse(base).doit(inv_expand=False)`
            return Ok(inv);
        }
        return super::doit::inverse(&inv.args()[0]);
    }
    eval_power(&base, &exp)
}

/// `base._eval_power(exp)`.
pub(crate) fn eval_power(base: &Expr, exp: &Expr) -> Result<Expr> {
    if super::is(base, MatClass::PermutationMatrix) {
        return super::permutation::eval_power(base, exp);
    }
    if let Some(r) = super::special::eval_power(base, exp)? {
        return Ok(r);
    }
    new(&base.context(), base, exp)
}

thread_local! {
    static EXPLICIT_POWER: Memo<usize, Result<Expr>> = Default::default();
}

pub(crate) fn clear_memo() {
    clear(&EXPLICIT_POWER);
}

// Start with small products of plain, fixed-size MatrixSymbols. Arbitrary
// matrix entries can call out to the host or contain fresh bound indices.
fn plain_symbol(m: &Expr) -> bool {
    class(m) == Some(MatClass::MatrixSymbol)
        && matches!(m.args()[0].node(), crate::Node::Str(_))
        && m.args()[1..]
            .iter()
            .all(|d| as_int(d).is_some_and(|n| (1..=16).contains(&n)))
}

fn small_symbol_product(m: &Expr) -> bool {
    class(m) == Some(MatClass::MatMul)
        && m.args().len() == 2
        && m.args().iter().all(|factor| {
            plain_symbol(factor)
                || (class(factor) == Some(MatClass::Transpose) && plain_symbol(&factor.args()[0]))
        })
}

fn small_symbolic_power(base: &Expr, exp: &Expr) -> bool {
    // Only the native 2×2 MatrixSymbol and an ordinary, unassumed Symbol.
    // Node identity excludes equal-looking exponents with custom metadata.
    plain_symbol(base)
        && base.args()[1..].iter().all(|d| as_int(d) == Some(2))
        && matches!(exp.node(), crate::Node::Symbol(s)
            if exp.id() == exp.context().symbol(s.name()).id())
}

// Like SymPy's cached MatPow._get_explicit_matrix, reuse the materialized
// matrix, not a different inversion or Jordan algorithm or spelling.
fn materialize_power(e: &Expr) -> Result<Expr> {
    let (base, exp) = (&e.args()[0], &e.args()[1]);
    let compute = || {
        let explicit = super::matexpr::as_explicit(base)?;
        super::ops::explicit_pow(&explicit, exp)
    };
    if !super::doit::inv_expand()
        || DUMMY_GENERATOR.get().is_some()
        || !(as_int(exp) == Some(-1) && small_symbol_product(base)
            || small_symbolic_power(base, exp))
    {
        return compute();
    }
    memoized_if(
        &EXPLICIT_POWER,
        32,
        &e.context(),
        e,
        e.id(),
        compute,
        |result| {
            result.as_ref().is_ok_and(|m| {
            is_explicit(m)
                && !crate::traverse::post_order(std::slice::from_ref(m))
                    .iter()
                    .any(|n| matches!(n.node(), crate::Node::Symbol(s) if s.dummy_index().is_some()))
        })
        },
    )
}

/// `MatPow._entry(i, j)`.
pub fn entry(e: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let a = super::doit::doit(e, true)?;
    if matches!(class(&a), Some(MatClass::MatPow | MatClass::Inverse)) {
        let (base, exp) = (&a.args()[0], &a.args()[1]);
        if let Some(k) = as_int(exp).filter(|k| *k > 0) {
            let prod = raw(&ctx, MatClass::MatMul, vec![base.clone(); k as usize]);
            return super::matexpr::getitem(&prod, i, j);
        }
        if !super::matexpr::is_shape_symbolic(e)? {
            let m = materialize_power(&a)?;
            return super::matexpr::getitem(&m, i, j);
        }
        return Ok(raw(
            &ctx,
            MatClass::MatrixElement,
            vec![e.clone(), i.clone(), j.clone()],
        ));
    }
    super::matexpr::getitem(&a, i, j)
}

/// Materialize an exact negative power once for a bulk entry request.
/// This follows _entry's evaluation path, but shares its full-matrix result
/// across all entries of as_explicit instead of recomputing it per cell.
/// Never change the number/order of evaluations of user-defined callbacks.
pub(crate) fn explicit_negative_power(e: &Expr) -> Result<Option<Expr>> {
    if !matches!(class(e), Some(MatClass::MatPow | MatClass::Inverse))
        || !e.args()[1]
            .as_number()
            .and_then(crate::Number::as_integer)
            .is_some_and(crate::Integer::is_negative)
        || e.has_opaque()
    {
        return Ok(None);
    }
    if crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| {
            matches!(n.node(), crate::Node::Apply(..))
                || matches!(n.node(), crate::Node::Symbol(s)
                if s.subclass().is_some() || s.is_wild() || s.is_wild_function())
        })
    {
        return Ok(None);
    }
    let done = super::doit::doit(e, true)?;
    if !matches!(class(&done), Some(MatClass::MatPow | MatClass::Inverse)) {
        return super::matexpr::as_explicit(&done).map(Some);
    }
    let exp = &done.args()[1];
    // Combining nested powers can make the exponent positive or symbolic.
    // Preserve _entry's distinct MatMul/symbolic-power construction there.
    if !exp
        .as_number()
        .and_then(crate::Number::as_integer)
        .is_some_and(crate::Integer::is_negative)
    {
        return Ok(None);
    }
    let result = materialize_power(&done)?;
    Ok(is_explicit(&result).then_some(result))
}

/// `Inverse.doit()`: the inverse of the (done) argument.
pub fn inverse_doit(e: &Expr) -> Result<Expr> {
    super::doit::inverse(&e.args()[0])
}

#[cfg(test)]
mod bulk_entry_tests {
    use super::*;
    use crate::expressions::matexpr;
    use crate::matrix_node as immutable;

    #[test]
    fn bulk_negative_powers_match_the_original_entry_path() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let base = immutable::new(&c, 2, 2, vec![c.int(1), c.int(2), c.int(3), c.int(5)]).unwrap();
        for exponent in [-1, -2, -3] {
            let power = new(&c, &base, &c.int(exponent)).unwrap();
            let bulk = explicit_negative_power(&power).unwrap().unwrap();
            let data = (0..2)
                .flat_map(|i| (0..2).map(move |j| (i, j)))
                .map(|(i, j)| entry(&power, &c.int(i), &c.int(j)).unwrap())
                .collect();
            assert_eq!(bulk, immutable::new(&c, 2, 2, data).unwrap());
            assert_eq!(matexpr::as_explicit(&power).unwrap(), bulk);
        }
        let inner = new(&c, &base, &c.int(-1)).unwrap();
        let outer = new(&c, &inner, &c.int(-2)).unwrap();
        // Its evaluated exponent is positive; that distinct entry path is
        // still used (or doit already returned a complete explicit matrix).
        let full = matexpr::as_explicit(&outer).unwrap();
        for i in 0..2 {
            for j in 0..2 {
                assert_eq!(
                    matexpr::getitem(&full, &c.int(i), &c.int(j)).unwrap(),
                    entry(&outer, &c.int(i), &c.int(j)).unwrap()
                );
            }
        }
    }

    #[test]
    fn applied_functions_and_wild_properties_are_not_bulk_evaluated() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let head = crate::function::FunctionHead::undefined("f", &[]).unwrap();
        let applied = c.apply(&head, &[c.symbol("x")]).unwrap();
        let wild = c.wild("w", &[], vec![], vec![]).unwrap();
        for value in [applied, wild] {
            let matrix = immutable::new(&c, 1, 1, vec![value]).unwrap();
            let power = inverse(&c, &matrix, None).unwrap();
            assert!(explicit_negative_power(&power).unwrap().is_none());
        }
        let symbol = matexpr::symbol(
            &c,
            &c.intern(crate::Node::Str("A".into())),
            &c.int(2),
            &c.int(2),
        )
        .unwrap();
        let inner = new(&c, &symbol, &c.int(-1)).unwrap();
        let outer = new(&c, &inner, &c.int(-2)).unwrap();
        assert!(explicit_negative_power(&outer).unwrap().is_none());
    }
}
