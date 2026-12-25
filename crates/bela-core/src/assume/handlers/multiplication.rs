use super::*;

// ---------------------------------------------------------------------------
// Mul

/// `Mul._eval_herm_antiherm`.
fn mul_herm_antiherm<'a>(
    e: &Expr,
    args: impl ExactSizeIterator<Item = &'a Expr> + Clone,
    mut herm: bool,
) -> Option<bool> {
    for a in args.clone() {
        let (h, ah) = (is(a, Fact::Hermitian), is(a, Fact::Antihermitian));
        if h.is_none() || ah.is_none() {
            return None;
        }
        if h == Some(true) {
            continue;
        } else if ah == Some(true) {
            herm = !herm;
        } else {
            return None;
        }
    }
    if herm {
        return Some(true);
    }
    // herm is False here: a zero product is still hermitian
    mul(e, Fact::Zero).flatten()
}

pub(super) fn mul(e: &Expr, f: Fact) -> R {
    let args = sympy_args_iter(e);
    Some(match f {
        // Mul._eval_is_polar (Python's `and`/`or`: never None)
        Fact::Polar => {
            let has_polar = args.clone().any(|a| t(a, Fact::Polar));
            Some(
                has_polar
                    && args
                        .clone()
                        .all(|a| t(a, Fact::Polar) || t(a, Fact::Positive)),
            )
        }
        Fact::Algebraic => {
            let r = fuzzy_group(args.clone().map(|a| is(a, Fact::Algebraic)), true);
            match r {
                Some(true) => Some(true),
                Some(false) if args.clone().all(|a| fl(a, Fact::Zero)) => Some(false),
                _ => None,
            }
        }
        Fact::Complex => {
            let comp = fuzzy_group(args.clone().map(|a| is(a, Fact::Complex)), false);
            if comp == Some(false) && args.clone().any(|a| t(a, Fact::Infinite)) {
                if args.clone().any(|a| !fl(a, Fact::Zero)) {
                    return Some(None);
                }
                return Some(Some(false));
            }
            comp
        }
        Fact::Composite => {
            let c = e.context();
            let mut n = 0;
            for a in args.clone() {
                if !(t(a, Fact::Integer) && t(a, Fact::Positive)) {
                    return Some(None);
                }
                if t(&c.sub_(a, &c.one()), Fact::Positive) {
                    n += 1;
                }
            }
            (n > 1).then_some(true)
        }
        Fact::Even => mul_even(e),
        Fact::Hermitian => mul_herm_antiherm(e, args.clone(), true),
        Fact::Antihermitian => mul_herm_antiherm(e, args.clone(), false),
        Fact::Positive | Fact::Negative => finite_scale_sign(args.clone(), f),
        Fact::ExtendedPositive | Fact::ExtendedNegative => {
            let sign = if f == Fact::ExtendedPositive { 1 } else { -1 };
            mul_pos_neg(args.clone(), sign).or_else(|| finite_scale_sign(args.clone(), f))
        }
        Fact::ExtendedReal => mul_real_imag(args.clone(), true),
        Fact::Imaginary => {
            if args
                .clone()
                .all(|a| fl(a, Fact::Zero) && t(a, Fact::Finite))
            {
                mul_real_imag(args.clone(), false)
            } else {
                None
            }
        }
        Fact::Infinite => match zero_infinite(args.clone()) {
            (Some(false), Some(true)) => Some(true),
            (_, Some(false)) => Some(false),
            _ => None,
        },
        Fact::Zero => match zero_infinite(args.clone()) {
            (Some(false), _) => Some(false),
            (Some(true), Some(false)) => Some(true),
            _ => None,
        },
        Fact::Integer => mul_integer(e, args.clone()),
        Fact::Odd => mul_odd(e, args.clone()),
        Fact::Rational => mul_rational(args.clone()),
        Fact::Irrational => {
            for (i, a) in args.clone().enumerate() {
                match is(a, Fact::Irrational) {
                    Some(true) => {
                        let ok = args
                            .clone()
                            .enumerate()
                            .filter(|(j, _)| *j != i)
                            .all(|(_, x)| {
                                fuzzy_and([is(x, Fact::Rational), fuzzy_not(is(x, Fact::Zero))])
                                    == Some(true)
                            });
                        return Some(ok.then_some(true));
                    }
                    None => return Some(None),
                    Some(false) => {}
                }
            }
            args.clone().all(|x| t(x, Fact::Real)).then_some(false)
        }
        _ => return None,
    })
}

fn mul_rational<'a>(args: impl ExactSizeIterator<Item = &'a Expr> + Clone) -> Option<bool> {
    let r = fuzzy_group(args.clone().map(|a| is(a, Fact::Rational)), true);
    match r {
        Some(true) => Some(true),
        Some(false) if args.clone().all(|a| fl(a, Fact::Zero)) => Some(false),
        _ => None,
    }
}

fn zero_infinite<'a>(
    args: impl ExactSizeIterator<Item = &'a Expr> + Clone,
) -> (Option<bool>, Option<bool>) {
    let (mut seen_zero, mut seen_inf) = (Some(false), Some(false));
    for a in args.clone() {
        if t(a, Fact::Zero) {
            if seen_inf != Some(false) {
                return (None, None);
            }
            seen_zero = Some(true);
        } else if t(a, Fact::Infinite) {
            if seen_zero != Some(false) {
                return (None, None);
            }
            seen_inf = Some(true);
        } else {
            if seen_zero == Some(false) && is(a, Fact::Zero).is_none() {
                if seen_inf != Some(false) {
                    return (None, None);
                }
                seen_zero = None;
            }
            if seen_inf == Some(false) && is(a, Fact::Infinite).is_none() {
                if seen_zero != Some(false) {
                    return (None, None);
                }
                seen_inf = None;
            }
        }
    }
    (seen_zero, seen_inf)
}

/// A finite, nonzero real scale preserves or reverses both truth values of
/// a sign predicate. This also works for a nonreal or infinite remaining
/// factor: finite scaling cannot make such a value finite and real.
fn finite_scale_sign<'a>(args: impl Iterator<Item = &'a Expr>, mut fact: Fact) -> Option<bool> {
    let mut unscaled = None;
    let mut scaled = false;
    for a in args {
        // This rule propagates signs through a known scale. Do not run a
        // backend numerical probe to try to make an arbitrary compound
        // factor into a scale (it may have no implemented numerical value).
        let scalar = matches!(
            a.node(),
            Node::Number(_) | Node::Symbol(_) | Node::Special(_)
        );
        if scalar && t(a, Fact::Positive) {
            scaled = true;
        } else if scalar && t(a, Fact::Negative) {
            scaled = true;
            fact = match fact {
                Fact::Positive => Fact::Negative,
                Fact::Negative => Fact::Positive,
                Fact::ExtendedPositive => Fact::ExtendedNegative,
                Fact::ExtendedNegative => Fact::ExtendedPositive,
                _ => unreachable!("sign predicate"),
            };
        } else if unscaled.replace(a).is_some() {
            return None;
        }
    }
    if !scaled {
        return None;
    }
    match unscaled {
        Some(a) => is(a, fact),
        None => Some(matches!(fact, Fact::Positive | Fact::ExtendedPositive)),
    }
}

fn mul_pos_neg<'a>(
    args: impl ExactSizeIterator<Item = &'a Expr> + Clone,
    mut sign: i32,
) -> Option<bool> {
    let (mut saw_non, mut saw_not) = (false, false);
    for a in args.clone() {
        if t(a, Fact::ExtendedPositive) {
            continue;
        } else if t(a, Fact::ExtendedNegative) {
            sign = -sign;
        } else if t(a, Fact::Zero) {
            if args.clone().all(|x| t(x, Fact::Finite)) {
                return Some(false);
            }
            return None;
        } else if t(a, Fact::ExtendedNonpositive) {
            sign = -sign;
            saw_non = true;
        } else if t(a, Fact::ExtendedNonnegative) {
            saw_non = true;
        // Not `Positive`/`Negative`: those are also false for oo and -oo.
        } else if fl(a, Fact::ExtendedPositive) {
            sign = -sign;
            if saw_not {
                return None;
            }
            saw_not = true;
        } else if fl(a, Fact::ExtendedNegative) {
            if saw_not {
                return None;
            }
            saw_not = true;
        } else {
            return None;
        }
    }
    if sign == 1 && !saw_non && !saw_not {
        return Some(true);
    }
    if sign < 0 {
        return Some(false);
    }
    None
}

fn mul_real_imag<'a>(
    args: impl ExactSizeIterator<Item = &'a Expr> + Clone,
    mut real: bool,
) -> Option<bool> {
    let mut zero = Some(false);
    let mut t_not_re_im: Option<&Expr> = None;
    for a in args.clone() {
        let complex_or_inf = fuzzy_or([is(a, Fact::Complex), is(a, Fact::Infinite)]);
        if complex_or_inf == Some(false) && fl(a, Fact::ExtendedReal) {
            return Some(false);
        } else if t(a, Fact::Imaginary) {
            real = !real;
        } else if t(a, Fact::ExtendedReal) {
            if zero != Some(true) {
                let z = is(a, Fact::Zero);
                if z != Some(true) && zero == Some(false) {
                    zero = z;
                } else if z == Some(true) {
                    if args.clone().all(|x| t(x, Fact::Finite)) {
                        return Some(true);
                    }
                    return None;
                }
            }
        } else if fl(a, Fact::ExtendedReal) || fl(a, Fact::Imaginary) {
            if t_not_re_im.is_some() {
                return None;
            }
            t_not_re_im = Some(a);
        } else {
            return None;
        }
    }
    if let Some(tn) = t_not_re_im {
        // It may be zero itself.
        if zero == Some(false) {
            zero = is(tn, Fact::Zero);
        }
        if fl(tn, Fact::ExtendedReal) && real {
            return zero;
        }
        // An infinite multiple of I is not `Imaginary` either.
        if fl(tn, Fact::Imaginary) && !real && !may_be_infinite(tn) {
            return zero;
        }
        None
    } else if zero == Some(false) || (real && no_zero_times_infinity(args.clone())) {
        // A factor that may be zero times another that may be infinite may
        // be nan (`r*oo` with real `r`).
        Some(real)
    } else {
        None
    }
}

/// Whether no factor that may be zero meets a different factor that may
/// be infinite (`0*oo` is nan; `-x` alone is fine).
fn no_zero_times_infinity<'a>(args: impl Iterator<Item = &'a Expr>) -> bool {
    let (mut maybe_zero, mut maybe_infinite) = (vec![], vec![]);
    for (i, a) in args.enumerate() {
        if !fl(a, Fact::Zero) {
            maybe_zero.push(i);
        }
        if !t(a, Fact::Finite) {
            maybe_infinite.push(i);
        }
    }
    maybe_zero.is_empty()
        || maybe_infinite.is_empty()
        || (maybe_zero.len() == 1 && maybe_zero == maybe_infinite)
}

/// `fraction(e)[0]` when it can be an integer: `None` when the numerator
/// keeps one of `e`'s symbolic factors as it is (with only numbers
/// besides, the product of canonical factors stays symbolic).
fn fraction_integer_numer(e: &Expr) -> Option<Expr> {
    let c = e.context();
    let mut numer = Vec::new();
    let mut kept_symbolic = false;
    let mut derived = false;
    for term in c.make_mul_args(e) {
        match term.node() {
            Node::Pow(_) | Node::Func(Func::Exp, _) => {
                let (_, ex) = c.as_base_exp(&term);
                if t(&ex, Fact::Negative) {
                } else if t(&ex, Fact::Positive) {
                    kept_symbolic = true;
                    numer.push(term.clone());
                } else if let Node::Mul(_) = ex.node() {
                    let (n, _) = c.as_numer_denom(&term);
                    if !n.is_one() {
                        derived = true;
                        numer.push(n);
                    }
                } else {
                    kept_symbolic = true;
                    numer.push(term.clone());
                }
            }
            Node::Number(Number::Rational(r)) => {
                if !r.numer().is_one() {
                    numer.push(c.number(Number::Integer(r.numer().clone())));
                }
            }
            Node::Number(_) => numer.push(term.clone()),
            _ => {
                kept_symbolic = true;
                numer.push(term.clone());
            }
        }
    }
    if kept_symbolic && !derived {
        return None;
    }
    Some(c.mul_(numer))
}

/// `fraction(e)`: numerator and denominator of a product.
fn fraction(e: &Expr) -> (Expr, Expr) {
    let c = e.context();
    let mut numer = Vec::new();
    let mut denom = Vec::new();
    for term in c.make_mul_args(e) {
        match term.node() {
            Node::Pow(_) | Node::Func(Func::Exp, _) => {
                let (b, ex) = c.as_base_exp(&term);
                if t(&ex, Fact::Negative) {
                    if ex.as_number().is_some_and(Number::is_minus_one) {
                        denom.push(b);
                    } else {
                        denom.push(c.pow_(&b, &c.neg_(&ex)));
                    }
                } else if t(&ex, Fact::Positive) {
                    numer.push(term.clone());
                } else if let Node::Mul(_) = ex.node() {
                    let (n, d) = c.as_numer_denom(&term);
                    if !n.is_one() {
                        numer.push(n);
                    }
                    denom.push(d);
                } else {
                    numer.push(term.clone());
                }
            }
            Node::Number(Number::Rational(r)) => {
                if !r.numer().is_one() {
                    numer.push(c.number(Number::Integer(r.numer().clone())));
                }
                denom.push(c.number(Number::Integer(r.denom().clone())));
            }
            _ => numer.push(term.clone()),
        }
    }
    (c.mul_(numer), c.mul_(denom))
}

/// Number of trailing zero bits.
fn trailing(n: &Integer) -> i64 {
    if n.is_zero() {
        return 0;
    }
    n.to_big().trailing_zeros().map_or(0, |z| z as i64)
}

/// `Add(*[i.as_base_exp()[1] for i in Mul.make_args(d) if i.is_even]) - trailing(n)`.
fn even_exponent_excess(c: &Context, factors: &Expr, n: &Integer) -> Expr {
    let exps: Vec<Expr> = c
        .make_mul_args(factors)
        .iter()
        .filter(|i| t(i, Fact::Even))
        .map(|i| c.as_base_exp(i).1)
        .collect();
    c.sub_(&c.add_(exps), &c.int(trailing(n)))
}

fn mul_even(e: &Expr) -> Option<bool> {
    let c = e.context();
    // Most products have a symbolic numerator: build the denominator only
    // for an even one.
    let n = fraction_integer_numer(e)?;
    if !matches!(n.as_number(), Some(Number::Integer(ni)) if !ni.is_zero() && ni.is_even()) {
        return None;
    }
    let (n, d) = fraction(e);
    if let Some(Number::Integer(ni)) = n.as_number() {
        // SymPy also applies this to a zero numerator (`trailing(0)` is 0),
        // calling an unevaluated `0*x` odd-or-noninteger; see
        // docs/known-differences-index.md.
        if !ni.is_zero() && ni.is_even() && t(&even_exponent_excess(&c, &d, ni), Fact::Nonnegative)
        {
            return Some(false);
        }
    }
    None
}

fn mul_odd<'a>(e: &Expr, args: impl ExactSizeIterator<Item = &'a Expr> + Clone) -> Option<bool> {
    let c = e.context();
    let is_integer = mul_integer(e, args.clone());
    if is_integer != Some(true) {
        return is_integer;
    }
    let (n, d) = fraction(e);
    if let Some(Number::Integer(di)) = d.as_number() {
        if di.is_even() {
            if t(&even_exponent_excess(&c, &n, di), Fact::Positive) {
                return Some(false);
            }
            return None;
        }
    }
    let mut r = Some(true);
    let mut acc = c.one();
    for a in args.clone() {
        if c.func_(Func::Abs, vec![a.clone()]).is_one() {
            continue;
        }
        if t(a, Fact::Even) {
            return Some(false);
        }
        if r == Some(false) {
        } else if !acc.is_one() && t(&c.add_(vec![acc.clone(), a.clone()]), Fact::Odd) {
            r = Some(false);
        } else if is(a, Fact::Even).is_none() {
            r = None;
        }
        acc = a.clone();
    }
    r
}

fn mul_integer<'a>(
    e: &Expr,
    args: impl ExactSizeIterator<Item = &'a Expr> + Clone,
) -> Option<bool> {
    let c = e.context();
    if mul_rational(args.clone()) == Some(false) {
        return Some(false);
    }
    let mut numerators: Vec<Expr> = Vec::new();
    let mut denominators: Vec<Expr> = Vec::new();
    let mut unknown = false;
    let abs_is_one = |x: &Expr| c.func_(Func::Abs, vec![x.clone()]).is_one();
    for a in args.clone() {
        let mut hit = false;
        if t(a, Fact::Integer) {
            if !abs_is_one(a) {
                numerators.push(a.clone());
            }
        } else if let Some(Number::Rational(r)) = a.as_number() {
            let n = c.number(Number::Integer(r.numer().clone()));
            if !abs_is_one(&n) {
                numerators.push(n);
            }
            denominators.push(c.number(Number::Integer(r.denom().clone())));
        } else if let Node::Pow(_) = a.node() {
            let (b, ex) = c.as_base_exp(a);
            if !t(&b, Fact::Integer) || !t(&ex, Fact::Integer) {
                hit = true;
                unknown = true;
            }
            if t(&ex, Fact::Negative) {
                denominators.push(c.pow_(a, &c.int(-1)));
            } else if !hit {
                return None;
            } else {
                return None;
            }
        } else {
            return None;
        }
    }
    if denominators.is_empty() && !unknown {
        return Some(true);
    }
    let all_odd = |x: &[Expr]| x.iter().all(|i| t(i, Fact::Odd));
    let any_even = |x: &[Expr]| x.iter().any(|i| t(i, Fact::Even));
    let gt_one = |x: &Expr| c.is_gt(x, &c.one()) == Some(true);
    if numerators.is_empty() && !denominators.is_empty() && denominators.iter().all(gt_one) {
        return Some(false);
    } else if unknown {
        return None;
    } else if all_odd(&numerators) && any_even(&denominators) {
        return Some(false);
    } else if any_even(&numerators) && denominators.len() == 1 && denominators[0] == c.int(2) {
        return Some(true);
    }
    if denominators.len() == 1 {
        if let Some(Number::Integer(d)) = denominators[0].as_number() {
            // Counting powers of two only proves divisibility when no odd
            // factors remain in the denominator (SymPy #28442).
            let is_power_of_two = match d {
                Integer::Small(n) => *n > 0 && n.unsigned_abs().is_power_of_two(),
                Integer::Big(n) => {
                    n.sign() == num_bigint::Sign::Plus && n.magnitude().count_ones() == 1
                }
            };
            if is_power_of_two {
                let nums = c.raw_mul(numerators.clone());
                let ex = even_exponent_excess(&c, &nums, d);
                if t(&ex, Fact::Nonnegative) {
                    return Some(true);
                }
            }
        }
    }
    if numerators.len() == 1 {
        if let Some(Number::Integer(n)) = numerators[0].as_number() {
            if n.is_even() {
                let dens = c.raw_mul(denominators.clone());
                if t(&even_exponent_excess(&c, &dens, n), Fact::Positive) {
                    return Some(false);
                }
            }
        }
    }
    None
}
