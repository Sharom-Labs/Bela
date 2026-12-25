use super::*;

/// `fastlog(x)`: about `log2(|x|)`.
pub(super) fn fastlog(x: Option<&Mpf>) -> bela_mp::exponent::Exponent {
    match x {
        Some(m) if *m != Mpf::zero() => m.exp.clone() + m.bc,
        _ => bela_mp::exponent::Exponent::from(MINUS_INF),
    }
}

// Accuracy is metadata bounded by the evaluator's infinity sentinels. Compute
// exponent differences exactly before clamping; stored numeric values never clamp.
pub(super) fn accuracy_bound(n: &bela_mp::exponent::Exponent) -> i64 {
    n.clone()
        .max(bela_mp::exponent::Exponent::from(MINUS_INF))
        .min(bela_mp::exponent::Exponent::from(INF))
        .to_i64()
        .expect("clamped accuracy")
}

/// The accuracy of a function's value, at most `prec`, from that of its
/// argument: `loss` is log2 of the condition number. -1 is a value without
/// an accurate bit, like a sum that cancels.
pub(super) fn carried_accuracy(
    argument: i64,
    loss: &bela_mp::exponent::Exponent,
    prec: i64,
) -> i64 {
    let known = accuracy_bound(&(bela_mp::exponent::Exponent::from(argument) - loss.clone()));
    if known < 1 { -1 } else { known.min(prec) }
}

pub(super) fn evalf_workprec(n: &bela_mp::exponent::Exponent) -> Result<i64, Fail> {
    mp::precision(n).map_err(|e| {
        kernel::build::defer_error(e.into());
        Fail::NotImpl
    })
}

pub(super) fn complex_accuracy(r: &Res) -> i64 {
    let Res::Val(q) = r else { return INF };
    match (&q.re, &q.im) {
        (None, None) => INF,
        (Some(_), None) => q.re_acc,
        (None, Some(_)) => q.im_acc,
        (re, im) => {
            let (re_size, im_size) = (fastlog(re.as_ref()), fastlog(im.as_ref()));
            let absolute_error = (&re_size - q.re_acc).max(&im_size - q.im_acc);
            accuracy_bound(&-(absolute_error - re_size.max(im_size)))
        }
    }
}

pub(super) fn finalize_complex(re: Mpf, im: Mpf, prec: i64) -> R {
    let z = Mpf::zero();
    if re == z && im == z {
        return Err(EvalfError::Value("got complex zero with unknown accuracy".into()).into());
    }
    if re == z {
        return Ok(imag(im, prec));
    }
    if im == z {
        return Ok(real(re, prec));
    }
    let (size_re, size_im) = (fastlog(Some(&re)), fastlog(Some(&im)));
    let (real_dominant, loss) = relative_accuracy_loss(&size_re, &size_im);
    let smaller_accuracy = accuracy_bound(&(prec + loss));
    let (re_acc, im_acc) = if real_dominant {
        (prec, smaller_accuracy)
    } else {
        (smaller_accuracy, prec)
    };
    Ok(val(Some(re), Some(im), re_acc, im_acc))
}

/// `check_target`'s `PrecisionExhausted`. Its message is built at the raise,
/// by `"...%s..." % expr`: `str(expr)` under the host's integer-string
/// limit, so an oversized integer in `expr` (or a failing printer test)
/// raises that error instead.
pub(super) fn precision_exhausted(expr: &Expr) -> EvalfError {
    let pending = kernel::build::deferred_error_pending();
    let text = {
        let _limit = kernel::display::digits::DecimalDigitsGuard::for_host();
        kernel::display::to_str_checked(expr)
    };
    let raised = if pending {
        None
    } else {
        kernel::build::take_deferred_error()
    };
    match (text, raised) {
        (_, Some(e)) | (Err(e), None) => match e {
            kernel::Error::Type(m) => EvalfError::Type(m),
            kernel::Error::InvalidArgument(m) => EvalfError::Value(m),
            e => {
                // Raised as itself when the result reaches the caller.
                let m = e.to_string();
                kernel::build::defer_error(e);
                EvalfError::Value(m)
            }
        },
        (Ok(text), None) => EvalfError::PrecisionExhausted(format!(
            "Failed to distinguish the expression: \n\n{text}\n\nfrom zero. Try simplifying the \
             input, using chop=True, or providing a higher maxn for evalf"
        )),
    }
}

/// `_infs_nan`.
pub(super) fn is_inf_nan(m: &Mpf) -> bool {
    m.is_special()
}

/// How many bits a part of `r` with hardly a correct one is above the size that
/// `chop_parts` drops.
pub(super) fn unknown_above(r: &Res, prec: i64) -> i64 {
    let Res::Val(q) = r else { return 0 };
    let above = |m: &Option<Mpf>, acc: i64| match m {
        Some(m) if acc <= OUTPUT_GUARD_BITS && !is_inf_nan(m) && !m.is_zero() => {
            accuracy_bound(&(fastlog(Some(m)) + prec))
        }
        _ => 0,
    };
    above(&q.re, q.re_acc).max(above(&q.im, q.im_acc))
}

pub(super) fn chop_parts(r: Res, prec: i64) -> Res {
    let Res::Val(mut q) = r else { return r };
    let p = bela_mp::exponent::Exponent::from(prec);
    if q.re
        .as_ref()
        .is_some_and(|re| !is_inf_nan(re) && chop_absolute_size(&fastlog(Some(re)), &p))
    {
        q.re = None;
    }
    if q.im
        .as_ref()
        .is_some_and(|im| !is_inf_nan(im) && chop_absolute_size(&fastlog(Some(im)), &p))
    {
        q.im = None;
    }
    if q.re.is_some() && q.im.is_some() {
        let delta = fastlog(q.re.as_ref()) - fastlog(q.im.as_ref());
        if chop_relative_size(
            &delta,
            &bela_mp::exponent::Exponent::from(q.re_acc),
            &p,
            false,
        ) {
            q.re = None;
        }
        if chop_relative_size(
            &delta,
            &bela_mp::exponent::Exponent::from(q.im_acc),
            &p,
            true,
        ) {
            q.im = None;
        }
    }
    Res::Val(q)
}
