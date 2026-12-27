use super::*;

// ---------------------------------------------------------------------------
// Expr fallback

/// What the numerical probe of `Expr._eval_is_extended_positive_negative`
/// found: the same evaluation answers both `positive=True` and `False`.
#[derive(Clone, Copy)]
enum SignProbe {
    Unknown,
    /// Both queries answer this (a nonreal value, or zero by its minimal
    /// polynomial).
    Both(bool),
    /// A significant value: whether its imaginary part is zero, and the
    /// sign of its real part.
    Signed(bool, std::cmp::Ordering),
}

thread_local! {
    /// Numbers whose sign was probed: SymPy repeats the probe for each
    /// polarity and each rebuilt copy of the number (an `evalf` with
    /// precision escalation, sometimes a minimal polynomial). Pure: kept
    /// only when nothing cut the evaluation short; emptied by `clear_cache`.
    static SIGN_PROBES: crate::build::memo::Memo<(), SignProbe> = Default::default();
}

pub(crate) fn clear_memo() {
    crate::build::memo::clear(&SIGN_PROBES);
}

/// `Expr._eval_is_extended_positive_negative`: decide the sign of a number
/// numerically, as SymPy does with `evalf(2)`, and for values that
/// evaluate without significance with `minimal_polynomial`.
pub(super) fn positive_negative(e: &Expr, positive: bool) -> Option<bool> {
    if !is_number(e) {
        return None;
    }
    let probe = crate::build::memo::memoized(&SIGN_PROBES, 4096, &e.context(), e, (), || {
        // Inference only needs a cheap sign. Numerical evaluation of a
        // candidate (for example a radical substituted into a trig
        // equation) can otherwise dominate the entire caller.
        if crate::build::deferred_error_pending() {
            return SignProbe::Unknown;
        }
        let (probe, used) = bela_par::work::limited(16_384, || sign_probe(e));
        if used.is_some() {
            probe
        } else {
            let _ = crate::build::take_pending_error();
            SignProbe::Unknown
        }
    });
    match probe {
        SignProbe::Unknown => None,
        SignProbe::Both(b) => Some(b),
        SignProbe::Signed(i_zero, sign) => {
            let want = if positive {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Less
            };
            Some(i_zero && sign == want)
        }
    }
}

fn sign_probe(e: &Expr) -> SignProbe {
    let c = e.context();
    // Expr catches ValueError from this first low-precision probe, but lets
    // TypeError/ZeroDivisionError/NoConvergence escape. Preserve any error
    // that was already pending in the caller before the caught attempt.
    let previous = crate::build::take_deferred_error();
    if let Some(error) = previous {
        // SymPy has already raised: don't start another (possibly costly,
        // possibly failing again) evaluation.
        crate::build::defer_error(error);
        return SignProbe::Unknown;
    }
    let n2 = c.eval_evalf_at(e, 2);
    let failure = crate::build::take_deferred_error();
    if let Some(error) = failure {
        if !matches!(error, crate::Error::InvalidArgument(_)) {
            crate::build::defer_error(error);
        }
        return SignProbe::Unknown;
    }
    let Some(n2) = n2 else {
        return SignProbe::Unknown;
    };
    // getattr(n2, '_prec', 1) == 1: only numbers have a precision
    match n2.node() {
        Node::Number(n) if n.prec() != 1 => {}
        Node::Special(s) if *s != Special::NaN && s.is_number_class() => {}
        _ => return SignProbe::Unknown,
    }
    let Ok(f) = c.evalf(e, 2, &crate::EvalfOptions::default()) else {
        return SignProbe::Unknown;
    };
    // A rounded evaluation never proves an exact zero or an infinity:
    // evalf rounds function arguments, so `acosh(1 + 10**-30)` lands on the
    // branch point and comes out as a "significant" 0, and
    // `atanh(1 - 10**-30)` as oo. Ask the certified ball evaluator, and stay
    // undecided when it cannot separate the value from zero. (Arithmetic
    // alone evaluates with enough precision: only function applications
    // round their arguments.)
    let certified = || {
        use crate::ext::certified_sign::{CertifiedSign, certified_sign};
        match certified_sign(e) {
            CertifiedSign::Positive => SignProbe::Signed(true, std::cmp::Ordering::Greater),
            CertifiedSign::Negative => SignProbe::Signed(true, std::cmp::Ordering::Less),
            CertifiedSign::Unknown if minpoly_zero(e) => SignProbe::Both(false),
            CertifiedSign::Unknown => SignProbe::Unknown,
        }
    };
    let distrust = || crate::ext::certified_sign::applies_function(e);
    if crate::ext::certified_sign::untrusted_evaluation(e, &f) {
        return certified();
    }
    // A finite, significant Float has zero imaginary part. Its stored
    // sign suffices; cloning it and comparing as a rational would multiply
    // the mantissa by one twice. Retain the zero/branch-point certification
    // check and the one-bit fallback below.
    if let Some(Number::Float(r)) = f.as_number()
        && r.prec() != 1
    {
        let sign = if r.is_zero() {
            if distrust() {
                return certified();
            }
            std::cmp::Ordering::Equal
        } else if r.is_negative() {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
        };
        return SignProbe::Signed(true, sign);
    }
    let (r, i) = match f.as_number() {
        Some(n @ Number::Float(_)) => (Coeff::Num(n.clone()), Coeff::int(0)),
        _ => match c.pure_complex(&f) {
            Some(m) => m,
            None => return SignProbe::Both(false),
        },
    };
    let prec = |c: &Coeff| c.as_number().map_or(-1, Number::prec);
    if prec(&r) != 1 && prec(&i) != 1 {
        let rounded_zero = matches!(&r, Coeff::Num(n @ Number::Float(_))
            if n.cmp_value(&Number::zero()) == std::cmp::Ordering::Equal);
        let infinite = |c: &Coeff| matches!(c, Coeff::Inf | Coeff::NegInf);
        if (rounded_zero || infinite(&r) || infinite(&i)) && distrust() {
            return certified();
        }
        let sign = match &r {
            Coeff::Num(n) => n.cmp_value(&Number::zero()),
            Coeff::Inf => std::cmp::Ordering::Greater,
            Coeff::NegInf => std::cmp::Ordering::Less,
            Coeff::NaN | Coeff::Zoo | Coeff::Foreign(_) => return SignProbe::Unknown,
        };
        return SignProbe::Signed(i.is_zero(), sign);
    }
    // The last resort: a number that is algebraic, without functions, and
    // whose minimal polynomial is `x` is zero.
    if prec(&r) == 1 && (i.is_zero() || prec(&i) == 1) && minpoly_zero(e) {
        return SignProbe::Both(false);
    }
    SignProbe::Unknown
}

/// Whether `e` is algebraic, without functions, and its minimal polynomial
/// is `x`: a proof that it is zero.
fn minpoly_zero(e: &Expr) -> bool {
    handler(e, Fact::Algebraic) == Some(Some(true))
        && !crate::ext::certified_sign::applies_function(e)
        && crate::ext::polys::polys().minpoly_is_zero(&e.context(), e) == Some(true)
}
