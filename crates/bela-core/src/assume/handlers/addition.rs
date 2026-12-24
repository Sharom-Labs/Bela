use super::*;

#[cfg(test)]
#[path = "addition_positive_tests.rs"]
mod positive_tests;

// A deliberately closed subset on which the existing termwise sign handler
// proves positivity without polynomial differentiation/root isolation. Inspect
// immutable symbol assumptions, not queries, so declining has no side effects.
fn native_positive_terms(e: &Expr) -> bool {
    fn monomial(e: &Expr, depth: u8) -> bool {
        if depth >= 32 {
            return false;
        }
        match e.node() {
            Node::Number(Number::Integer(_) | Number::Rational(_)) => {
                Coeff::of(e).is_some_and(|c| !c.is_zero() && !c.is_negative())
            }
            Node::Symbol(s) => {
                s.subclass().is_none() && s.assumptions().contains(&(Fact::Positive, true))
            }
            Node::Mul(a) => !a.is_empty() && a.iter().all(|x| monomial(x, depth + 1)),
            Node::Pow([b, p]) => {
                matches!(b.node(), Node::Symbol(_))
                    && monomial(b, depth + 1)
                    && matches!(p.as_number(), Some(Number::Integer(i))
                    if i.to_i64().is_some_and(|k| (0..=256).contains(&k)))
            }
            _ => false,
        }
    }
    !e.needs_host()
        && !e.has_impure_opaque()
        && !e.maybe_nc()
        && matches!(e.node(), Node::Add(a) if !a.is_empty() && a.iter().all(|x| monomial(x, 0)))
}

// ---------------------------------------------------------------------------
// Add

pub(super) fn add(e: &Expr, f: Fact) -> R {
    let args = sympy_args_iter(e);
    let group = |fact: Fact| fuzzy_group(args.clone().map(|a| is(a, fact)), true);
    Some(match f {
        Fact::Algebraic => group(Fact::Algebraic),
        Fact::Antihermitian => group(Fact::Antihermitian),
        Fact::Complex => group(Fact::Complex),
        // `oo + -oo` is nan: extended reals sum to an extended real only
        // when infinities of both signs cannot meet.
        Fact::ExtendedReal => match group(Fact::ExtendedReal) {
            Some(true)
                if args.clone().filter(|a| !t(a, Fact::Finite)).count() > 1
                    && !args.clone().all(|a| fl(a, Fact::ExtendedNegative))
                    && !args.clone().all(|a| fl(a, Fact::ExtendedPositive)) =>
            {
                None
            }
            r => r,
        },
        Fact::Hermitian => group(Fact::Hermitian),
        Fact::Finite => group(Fact::Finite),
        Fact::Integer => group(Fact::Integer),
        Fact::Rational => group(Fact::Rational),
        Fact::Real => group(Fact::Real),
        Fact::ExtendedPositive => {
            // Return only the original fallback's affirmative answer. Unknown,
            // negative, host and other forms retain the original query order.
            if native_positive_terms(e) && add_pos_neg(e, args.clone(), true) == Some(true) {
                Some(true)
            } else if monotonic_says(e, Fact::ExtendedPositive, true) {
                Some(true)
            } else {
                add_pos_neg(e, args.clone(), true)
            }
        }
        Fact::ExtendedNegative => {
            if monotonic_says(e, Fact::ExtendedNegative, true) {
                Some(true)
            } else {
                add_pos_neg(e, args.clone(), false)
            }
        }
        Fact::ExtendedNonnegative => {
            monotonic_says(e, Fact::ExtendedNonnegative, false).then_some(true)
        }
        Fact::ExtendedNonpositive => {
            monotonic_says(e, Fact::ExtendedNonpositive, false).then_some(true)
        }
        Fact::Imaginary => add_imaginary(e, args.clone()),
        Fact::Infinite => {
            let mut sawinf = false;
            for a in args.clone() {
                match is(a, Fact::Infinite) {
                    None => return Some(None),
                    Some(true) => {
                        if sawinf {
                            return Some(None);
                        }
                        sawinf = true;
                    }
                    Some(false) => {}
                }
            }
            Some(sawinf)
        }
        Fact::Irrational => {
            for (i, a) in args.clone().enumerate() {
                match is(a, Fact::Irrational) {
                    Some(true) => {
                        let others = args.clone().enumerate().filter(|(j, _)| *j != i);
                        return Some(
                            others
                                .map(|(_, x)| x)
                                .all(|x| t(x, Fact::Rational))
                                .then_some(true),
                        );
                    }
                    None => return Some(None),
                    Some(false) => {}
                }
            }
            // Of numbers that aren't real the sum may be any number.
            args.clone().all(|a| t(a, Fact::Rational)).then_some(false)
        }
        Fact::Odd => {
            let l: Vec<&Expr> = args.clone().filter(|a| !t(a, Fact::Even)).collect();
            if l.is_empty() {
                return Some(Some(false));
            }
            if t(l[0], Fact::Odd) {
                let rest = e
                    .context()
                    .raw_add(l[1..].iter().map(|x| (*x).clone()).collect());
                return Some(is(&rest, Fact::Even));
            }
            None
        }
        Fact::Zero => add_zero(e, args.clone()),
        _ => return None,
    })
}

/// The `_monotonic_sign` part of `Add._eval_is_extended_<fact>` for sums
/// with free symbols: whether it proves `fact`. For the strict facts (`strict`)
/// the rest `a` must also be of matching sign, for the others it is checked
/// first.
fn monotonic_says(e: &Expr, fact: Fact, strict: bool) -> bool {
    use super::super::monotonic::monotonic_sign;
    if e.is_constant() {
        return false;
    }
    let c = e.context();
    let (co, a) = c.as_coeff_add(e);
    if co.is_zero() {
        return false;
    }
    let a_fact = match fact {
        Fact::ExtendedPositive | Fact::ExtendedNonnegative => Fact::ExtendedNonnegative,
        _ => Fact::ExtendedNonpositive,
    };
    if !strict && !t(&a, a_fact) {
        return false;
    }
    if let Some(v) = monotonic_sign(&a) {
        let s = c.add_(vec![v, co.expr(&c)]);
        if s != *e && t(&s, fact) && (!strict || t(&a, a_fact)) {
            return true;
        }
        let free: Vec<Expr> = crate::traverse::post_order(std::slice::from_ref(e))
            .into_iter()
            .filter(|n| matches!(n.node(), Node::Symbol(_)))
            .collect();
        // `monotonic_sign(e)` asks whether `e` is extended real. Enter it only
        // when the terms alone answer that: otherwise the question comes
        // back to this handler (`y - oo` with `y >= 0` possibly infinite).
        if free.len() == 1 && add(e, Fact::ExtendedReal) == Some(Some(true)) {
            if let Some(v) = monotonic_sign(e) {
                if v != *e && t(&v, fact) {
                    return true;
                }
            }
        }
    }
    false
}

fn add_pos_neg<'a>(
    e: &Expr,
    args: impl ExactSizeIterator<Item = &'a Expr> + Clone,
    positive: bool,
) -> Option<bool> {
    if is_number(e) {
        return positive_negative(e, positive);
    }
    let (same, nonsame, other) = if positive {
        (
            Fact::ExtendedPositive,
            Fact::ExtendedNonnegative,
            Fact::ExtendedNonpositive,
        )
    } else {
        (
            Fact::ExtendedNegative,
            Fact::ExtendedNonpositive,
            Fact::ExtendedNonnegative,
        )
    };
    let (mut pos, mut nonneg, mut nonpos, mut unknown_sign) = (false, false, false, false);
    let mut saw_inf: Vec<Option<bool>> = Vec::new();
    let args: Vec<&Expr> = args.clone().filter(|a| !t(a, Fact::Zero)).collect();
    if args.is_empty() {
        return Some(false);
    }
    for a in &args {
        let ispos = is(a, same);
        let infinite = is(a, Fact::Infinite);
        if infinite == Some(true) {
            let v = fuzzy_or([ispos, is(a, nonsame)]);
            if !saw_inf.contains(&v) {
                saw_inf.push(v);
            }
            if saw_inf.contains(&Some(true)) && saw_inf.contains(&Some(false)) {
                return None;
            }
        }
        if ispos == Some(true) {
            pos = true;
            continue;
        } else if t(a, nonsame) {
            nonneg = true;
            continue;
        } else if t(a, other) {
            nonpos = true;
            continue;
        }
        infinite?;
        unknown_sign = true;
    }
    if !saw_inf.is_empty() {
        // Preserve the pinned signed-infinity rule for finite terms of
        // unknown realness. Abstain only for a definitely non-real addend.
        if saw_inf.len() > 1
            || (unknown_sign
                && args
                    .iter()
                    .any(|a| is(a, Fact::ExtendedReal) == Some(false)))
        {
            return None;
        }
        return saw_inf[0];
    }
    if unknown_sign {
        return None;
    }
    if !nonpos && pos {
        return Some(true);
    }
    if !pos && !nonneg {
        return Some(false);
    }
    None
}

/// Whether `a` is `c*I` with `c` extended-real, returning `c`.
fn i_times_real(a: &Expr) -> Option<Option<Expr>> {
    let Node::Mul(xs) = a.node() else { return None };
    if !xs
        .iter()
        .any(|x| matches!(x.node(), Node::Special(Special::ImaginaryUnit)))
    {
        return None;
    }
    let c = a.context();
    let i = xs
        .iter()
        .position(|x| matches!(x.node(), Node::Special(Special::ImaginaryUnit)))
        .unwrap();
    let mut rest = xs.to_vec();
    rest.remove(i);
    let coeff = c.mul_(rest);
    if rest_has_i(&coeff) || !t(&coeff, Fact::ExtendedReal) {
        return Some(None);
    }
    Some(Some(coeff))
}

fn rest_has_i(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Special(Special::ImaginaryUnit)))
}

fn add_imaginary<'a>(
    e: &Expr,
    args: impl ExactSizeIterator<Item = &'a Expr> + Clone,
) -> Option<bool> {
    let c = e.context();
    let mut nz = Vec::new();
    let mut im_i = Vec::new();
    for a in args.clone() {
        if t(a, Fact::ExtendedReal) {
            match is(a, Fact::Zero) {
                Some(true) => {}
                Some(false) => nz.push(a.clone()),
                None => return None,
            }
        } else if t(a, Fact::Imaginary) {
            im_i.push(c.mul_(vec![a.clone(), c.imaginary_unit()]));
        } else {
            im_i.push(c.neg_(&i_times_real(a)??));
        }
    }
    let b = c.add_(nz);
    if b != *e {
        if t(&b, Fact::Zero) {
            return fuzzy_not(is(&c.add_(im_i), Fact::Zero));
        } else if fl(&b, Fact::Zero) {
            return Some(false);
        }
    }
    None
}

fn add_zero<'a>(e: &Expr, args: impl ExactSizeIterator<Item = &'a Expr> + Clone) -> Option<bool> {
    // There's no way to know if a noncommutative sum is zero.
    if e.maybe_nc() && fl(e, Fact::Commutative) {
        return None;
    }
    let c = e.context();
    let mut nz = Vec::new();
    let mut z = 0;
    let mut im_or_z = false;
    let mut im = 0;
    for a in args.clone() {
        if t(a, Fact::ExtendedReal) {
            match is(a, Fact::Zero) {
                Some(true) => z += 1,
                Some(false) => nz.push(a.clone()),
                None => return None,
            }
        } else if t(a, Fact::Imaginary) {
            im += 1;
        } else {
            i_times_real(a)??;
            im_or_z = true;
        }
    }
    if z == args.len() {
        return Some(true);
    }
    if nz.is_empty() || nz.len() == args.len() {
        return None;
    }
    let b = c.add_(nz);
    if t(&b, Fact::Zero) && !im_or_z {
        if im == 0 {
            return Some(true);
        } else if im == 1 {
            return Some(false);
        }
    }
    if fl(&b, Fact::Zero) {
        return Some(false);
    }
    None
}
