//! Small original-column minors can certify a QR residual without expanding
//! its Hermitian norm. Only defined, assumption-valid finite points count.
use super::{DetMethod, Matrix};
use crate::assume::{Fact, ask};
use crate::expr::{Expr, Func, Node, Special};
use crate::hash::{ExprMap, ExprSet};
use crate::number::{Float, Integer, Number};
#[allow(unused_imports)]
use crate::prelude::*;

fn bits(n: &Integer) -> usize {
    match n {
        Integer::Small(n) => (64 - n.unsigned_abs().leading_zeros() as usize).max(1),
        Integer::Big(n) => usize::try_from(n.bits()).unwrap_or(usize::MAX),
    }
}

// Small dyadics can be converted exactly within the existing coefficient
// budget. Astronomical exponents remain opaque fixed atoms instead.
fn bounded_float_bits(f: &Float) -> Option<usize> {
    let exp = f.mpf().exp.to_i64()?;
    if !(-256..=256).contains(&exp) {
        return None;
    }
    Some(
        usize::try_from(f.mpf().bc)
            .ok()?
            .saturating_add(exp.unsigned_abs() as usize)
            .saturating_add(16),
    )
}

fn small_number(n: &Number) -> bool {
    match n {
        Number::Integer(n) => bits(n) <= 256,
        Number::Rational(q) => {
            // Deprecated constructors can retain 0/q. Number::is_zero assumes
            // canonical rationals; decline these before determinant arithmetic.
            !q.numer().is_zero()
                && !q.denom().is_zero()
                && !q.denom().is_negative()
                && bits(q.numer()).max(bits(q.denom())) <= 256
        }
        // Rounded determinant arithmetic is not a nonidentity proof.
        Number::Float(_) => false,
    }
}

// A log of a positive exact rational is a finite real coefficient. Unlike
// a function of a sample symbol it introduces no branch or pole constraints.
fn closed_rational_log(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::Log, args) if args.len() == 1
    && args[0].as_number().is_some_and(|n| {
        small_number(n) && n.as_fraction().is_some_and(|(a, b)| {
            !a.is_zero() && !a.is_negative() && !b.is_zero() && !b.is_negative()
        })
    }))
}

// Closed products of these exact constants cannot vanish. This is not a
// numerical comparison, a test on arbitrary sums, or an assumptions query
// about a sampled transcendental expression.
fn exact_constant_nonzero(e: &Expr) -> bool {
    match e.node() {
        Node::Number(n) if !matches!(n, Number::Float(_)) => n
            .as_fraction()
            .is_some_and(|(num, den)| !num.is_zero() && !den.is_zero()),
        Node::Special(Special::Pi | Special::E | Special::EulerGamma | Special::ImaginaryUnit) => {
            true
        }
        Node::Mul(args) => args.iter().all(exact_constant_nonzero),
        Node::Pow([base, exponent])
            if exponent.as_number().and_then(Number::as_integer).is_some() =>
        {
            exact_constant_nonzero(base)
        }
        _ => false,
    }
}

// Float literals are exact finite dyadics for this proof. Keep them as
// fixed real atoms, never sampled variables: a monomial in nonzero atoms
// is nonzero without materializing 2**abs(exponent) or rounding a minor.
fn exact_dyadic_nonzero(e: &Expr, atoms: &ExprSet) -> bool {
    match e.node() {
        Node::Number(n) if !matches!(n, Number::Float(_)) => n
            .as_fraction()
            .is_some_and(|(a, b)| !a.is_zero() && !b.is_zero()),
        Node::Symbol(_) => atoms.contains(e),
        Node::Mul(args) => args.iter().all(|a| exact_dyadic_nonzero(a, atoms)),
        Node::Pow([base, exponent])
            if exponent.as_number().and_then(Number::as_integer).is_some() =>
        {
            exact_dyadic_nonzero(base, atoms)
        }
        _ => false,
    }
}

#[cfg(test)]
#[path = "qr_witness/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QrWitnessContextInternal {
    /// A nonzero minor of the original columns proves their independence,
    /// hence a nonzero Gram-Schmidt residual, on a generic defined domain.
    /// This is a nonidentity certificate, never a test for equality to zero.
    fn matrix_qr_minor_witness(&self, m: &Matrix, columns: &[usize]) -> bool;
    /// A bounded closed scalar grammar is finite on its generic defined
    /// domain. Verify a same-point finite value for EVERY entry; never infer
    /// this for Piecewise, host expressions, or arbitrary unknown functions.
    fn matrix_qr_column_defined_witness(&self, m: &Matrix, column: usize) -> bool;
    fn matrix_qr_witness(&self, m: &Matrix, columns: &[usize], require_minor: bool) -> bool;
}

impl QrWitnessContextInternal for crate::Context {
    fn matrix_qr_minor_witness(&self, m: &Matrix, columns: &[usize]) -> bool {
        self.matrix_qr_witness(m, columns, true)
    }
    fn matrix_qr_column_defined_witness(&self, m: &Matrix, column: usize) -> bool {
        self.matrix_qr_witness(m, &[column], false)
    }
    fn matrix_qr_witness(&self, m: &Matrix, columns: &[usize], require_minor: bool) -> bool {
        let n = columns.len();
        // The witness only visits the chosen columns, not the whole matrix.
        // Wide inputs need this proof most: otherwise roundoff can invent a
        // fourth independent column in three dimensions.
        if !(2..=3).contains(&m.rows) || n == 0 || n > m.rows {
            return false;
        }
        let entries = columns
            .iter()
            .flat_map(|&j| (0..m.rows).map(move |i| m.get(i, j).clone()))
            .collect::<Vec<_>>();
        // Extend the old rational-component certificate only for Laurent
        // polynomials in the symbols. Branch-sensitive functions/powers must
        // not acquire a new rank proof merely from a constant product sample.
        let mut constant_products = true;
        let mut dyadic_points_safe = true;
        let mut has_closed_log = false;
        let mut seen = ExprSet::default();
        let mut symbols = Vec::new();
        let mut floats = Vec::new();
        let mut nodes = Vec::new();
        let mut stack = entries
            .iter()
            .cloned()
            .map(|e| (e, false))
            .collect::<Vec<_>>();
        while let Some((e, ready)) = stack.pop() {
            if ready {
                nodes.push(e);
                continue;
            }
            if !seen.insert(e.clone()) {
                continue;
            }
            if seen.len() > 128 || e.args().len() > 16 {
                return false;
            }
            let closed_log = closed_rational_log(&e);
            has_closed_log |= closed_log;
            if matches!(e.node(), Node::Func(_, _))
                || matches!(e.node(), Node::Pow([_, exponent])
                    if exponent.as_number().and_then(Number::as_integer).is_none())
            {
                constant_products = false;
            }
            // Fixed dyadics may use Laurent-polynomial samples, conjugates,
            // and positive constant-base exponentials. Do not extend this to
            // branch-sensitive expressions (e.g. Abs(x)-x vanishes on a half
            // line), even when one sampled minor is an exact dyadic monomial.
            match e.node() {
                Node::Func(f, _) if !matches!(f, Func::Conjugate) && !closed_log => {
                    dyadic_points_safe = false;
                }
                Node::Pow([base, exponent])
                    if exponent.as_number().and_then(Number::as_integer).is_none()
                        && !(matches!(base.node(), Node::Number(_) | Node::Special(_))
                            && ask(base, Fact::Positive) == Some(true)
                            && (matches!(exponent.node(), Node::Symbol(_))
                                || matches!(
                                    exponent.as_number(),
                                    Some(Number::Integer(_) | Number::Rational(_))
                                ))) =>
                {
                    dyadic_points_safe = false;
                }
                _ => {}
            }
            // A finite sample of 0**a does NOT prove generic finiteness:
            // an open set of exponents can instead give infinity. Ordinary
            // nonzero-base powers have only the excluded pole/branch loci.
            if !require_minor
                && let Node::Pow([base, _]) = e.node()
                && matches!(
                    base.node(),
                    Node::Number(_) | Node::Symbol(_) | Node::Special(_)
                )
                && ask(base, Fact::Zero) == Some(true)
            {
                return false;
            }
            match e.node() {
                Node::Number(n) if small_number(n) => {}
                Node::Number(Number::Float(f)) if f.prec() <= 256 => {
                    floats.push(e.clone());
                }
                Node::Special(
                    Special::Pi | Special::E | Special::EulerGamma | Special::ImaginaryUnit,
                ) => {}
                Node::Symbol(s)
                    if !s.is_wild()
                        && !s.is_wild_function()
                        && s.subclass().is_none()
                        && s.custom_assumptions().is_empty()
                        && ask(&e, Fact::Commutative) == Some(true) =>
                {
                    symbols.push(e.clone());
                }
                Node::Add(_) | Node::Mul(_) => {}
                Node::Pow([base, exponent])
                    if matches!(
                        base.node(),
                        Node::Number(_) | Node::Symbol(_) | Node::Special(_)
                    ) && (matches!(exponent.node(), Node::Symbol(_))
                        || exponent
                            .as_number()
                            .and_then(Number::as_fraction)
                            .is_some_and(|(a, b)| {
                                a.to_i64().is_some_and(|a| (-16..=16).contains(&a))
                                    && b.to_i64().is_some_and(|b| (1..=6).contains(&b))
                            })) => {}
                Node::Func(Func::Log, _) if closed_log => {}
                Node::Func(f, args)
                    if args.len() == 1
                        && (matches!(f, Func::Abs | Func::Conjugate)
                            || matches!(args[0].node(), Node::Symbol(_))
                            || (matches!(f, Func::Sin | Func::Cos)
                                && args[0]
                                    .as_number()
                                    .and_then(Number::as_integer)
                                    .and_then(Integer::to_i64)
                                    .is_some_and(|n| (-16..=16).contains(&n))))
                        && matches!(
                            f,
                            Func::Abs
                                | Func::Conjugate
                                | Func::Sin
                                | Func::Cos
                                | Func::Tan
                                | Func::Exp
                                | Func::Log
                                | Func::Sinh
                                | Func::Cosh
                                | Func::Tanh
                        ) => {}
                _ => return false,
            }
            stack.push((e.clone(), true));
            stack.extend(e.args().iter().cloned().map(|a| (a, false)));
        }
        if symbols.len() > 6 {
            return false;
        }
        // A finite complex vector with a literal exact nonzero coordinate
        // cannot vanish. This needs no sampled determinant or norm expansion.
        if require_minor
            && n == 1
            && entries.iter().all(|e| {
                ask(e, Fact::Finite) == Some(true)
                    && ask(e, Fact::Commutative) == Some(true)
                    && !e.has_accum()
                    && !e.needs_host()
            })
            && entries.iter().any(|e| {
                e.as_number().is_some_and(|v| {
                    small_number(v)
                        && v.as_fraction()
                            .is_some_and(|(a, b)| !a.is_zero() && !b.is_zero())
                })
            })
        {
            return true;
        }
        // Bound arithmetic growth even for shared DAGs. Use actual bounded
        // coefficient sizes for the new fixed-dyadic grammar, so 4**r is not
        // charged as a 768-bit coefficient raised to the sixteenth power.
        // Keep the old certificate's budget unchanged for Float-free inputs.
        let mut budgets: ExprMap<usize> = ExprMap::default();
        for e in nodes {
            let size = match e.node() {
                Node::Number(_) if floats.is_empty() => 768,
                Node::Number(Number::Integer(n)) => bits(n).saturating_add(16),
                Node::Number(Number::Rational(q)) => bits(q.numer())
                    .saturating_add(bits(q.denom()))
                    .saturating_add(16),
                Node::Number(Number::Float(f)) => bounded_float_bits(f).unwrap_or(4),
                Node::Symbol(_) | Node::Special(_) => 4,
                Node::Pow([base, _]) => budgets[base].saturating_mul(16),
                _ => e
                    .args()
                    .iter()
                    .fold(16usize, |sum, a| sum.saturating_add(budgets[a])),
            };
            if size > 4096 {
                return false;
            }
            budgets.insert(e, size);
        }
        if require_minor && !floats.is_empty() && !dyadic_points_safe {
            return false;
        }
        let mut float_map = ExprMap::default();
        let mut float_atoms = ExprSet::default();
        for (index, e) in floats.iter().enumerate() {
            let Node::Number(Number::Float(f)) = e.node() else {
                unreachable!()
            };
            let atom = if f.is_zero() {
                self.zero()
            } else if bounded_float_bits(f).is_some() {
                let Ok((a, b)) = bela_mp::mpf::to_rational(f.mpf()) else {
                    return false;
                };
                let Ok(value) = self.rational(Integer::from_big(a), Integer::from_big(b)) else {
                    return false;
                };
                value
            } else {
                let Ok(atom) = self.dummy(
                    Some("_qr_fixed_dyadic"),
                    &[(Fact::Real, true), (Fact::Zero, false)],
                    Some(index as u64),
                ) else {
                    return false;
                };
                // Explicit indices do not advance the public Dummy counter.
                // An adversarial input using the same atom is not eligible.
                if seen.contains(&atom) {
                    return false;
                }
                float_atoms.insert(atom.clone());
                atom
            };
            float_map.insert(e.clone(), atom);
        }
        let Ok(entries) = crate::subs::xreplace(&entries, &float_map) else {
            return false;
        };
        // Constant inputs use their actual values, never fictitious values for
        // unevaluated functions. A constant rational real/imaginary component
        // of a minor can certify nonzero even if another component is symbolic.
        // Uniform points plus independent zero coordinates reach exact special
        // values such as tan(0), without correlating every pair of variables.
        let trials = if symbols.is_empty() {
            1
        } else {
            4 + symbols.len() + usize::from(!floats.is_empty())
        };
        for trial in 0..trials {
            let mut map = ExprMap::default();
            let mut valid = true;
            for (i, e) in symbols.iter().enumerate() {
                let Node::Symbol(symbol) = e.node() else {
                    unreachable!()
                };
                let value = match trial {
                    0 => 1,
                    1 => 2,
                    2 => -1,
                    3 => 3,
                    _ if trial - 4 == i => 0,
                    _ => 1,
                };
                let mut candidates = vec![self.integer(value), self.integer(-value)];
                if !floats.is_empty() && trial == 4 + symbols.len() {
                    candidates.insert(0, self.imaginary_unit());
                }
                let choice = candidates.into_iter().find(|point| {
                    symbol
                        .assumptions()
                        .iter()
                        .all(|&(fact, expected)| ask(point, fact) == Some(expected))
                });
                if let Some(value) = choice {
                    map.insert(e.clone(), value);
                } else {
                    valid = false;
                    break;
                }
            }
            if !valid {
                continue;
            }
            let Ok(values) = crate::subs::xreplace(&entries, &map) else {
                continue;
            };
            // Even entries absent from the final minor after cancellation must
            // be defined at this SAME point. Never certify through 0*oo/poles.
            if values.iter().any(|e| ask(e, Fact::Finite) != Some(true)) {
                continue;
            }
            if !require_minor {
                return true;
            }
            let row_sets: &[&[usize]] = match (m.rows, n) {
                (2, 1) => &[&[0], &[1]],
                (3, 1) => &[&[0], &[1], &[2]],
                (2, 2) => &[&[0, 1]],
                (3, 2) => &[&[0, 1], &[0, 2], &[1, 2]],
                (3, 3) => &[&[0, 1, 2]],
                _ => unreachable!(),
            };
            for rows in row_sets {
                let data = rows
                    .iter()
                    .flat_map(|&row| (0..n).map(move |col| (row, col)))
                    .map(|(row, col)| values[col * m.rows + row].clone())
                    .collect();
                let minor = Matrix::new(n, n, data);
                let Ok(det) = self.matrix_det(&minor, DetMethod::Laplace) else {
                    continue;
                };
                let nonzero = |e: &Expr| {
                    e.as_number().is_some_and(|n| {
                        !matches!(n, Number::Float(_))
                            && n.as_fraction()
                                .is_some_and(|(num, den)| !num.is_zero() && !den.is_zero())
                    }) || (!float_atoms.is_empty() && exact_dyadic_nonzero(e, &float_atoms))
                        || (constant_products && exact_constant_nonzero(e))
                };
                if nonzero(&det) || nonzero(&self.re_(&det)) || nonzero(&self.im_(&det)) {
                    return true;
                }
                // All sample coordinates are now exact. Enclose the actual
                // determinant, not an approximation or a fictitious value
                // for the logarithm. Never evaluate the opaque dyadic atoms.
                if has_closed_log
                    && dyadic_points_safe
                    && float_atoms.is_empty()
                    && bela_core::ext::simplify_residual::exact_interval_nonzero_witness(
                        self, &det,
                    )
                {
                    return true;
                }
            }
        }
        false
    }
}
