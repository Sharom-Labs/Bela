use super::*;
use kernel::build::func::{raise_eval, take_eval_error};
use kernel::build::{defer_error, take_deferred_error};

/// The work that finding an integer part may take. Bits can't tell an integer
/// from a number that is one without a proof, and each doubling of the bits
/// costs four times as much: this is some hundred evaluations at 30,000 bits.
const ROUNDING_WORK: u64 = 1 << 21;

/// The bits up to which the difference from an integer is followed, when it
/// isn't shown to be zero: `1 - tanh(300)` is about 2**-865.
const DIFFERENCE_BITS: i64 = 4_096;

impl Evaluator<'_> {
    // -- floor and ceiling ----------------------------------------------------

    /// `get_integer_part(expr, no, {}, return_ints=True)`: the real and
    /// imaginary parts of `ceiling(expr)` (`no = 1`) or `floor(expr)`
    /// (`no = -1`), or `None` where SymPy raises `PrecisionExhausted` or
    /// `NotImplementedError`.
    /// A `ValueError` (e.g. for an infinite part) is an error.
    pub(crate) fn integer_part_ints(
        self,
        expr: &Expr,
        no: i64,
    ) -> Result<Option<(Int, Int)>, EvalfError> {
        let (re, im, _, _) = match self.get_integer_part(expr, no, &mut Opts::default()) {
            Ok(r) => r,
            Err(Fail::Err(e @ EvalfError::Value(_))) => return Err(e),
            Err(_) => return Ok(None),
        };
        let int = |m: Option<Mpf>| m.map_or(Some(Int::zero()), |m| mp::to_int(&m, None).ok());
        Ok(int(re).zip(int(im)))
    }

    /// `get_integer_part(expr, no, options)`, which gives up as with too few
    /// digits when that takes too much work.
    #[allow(clippy::type_complexity)]
    pub(super) fn get_integer_part(
        self,
        expr: &Expr,
        no: i64,
        o: &mut Opts,
    ) -> Result<(Option<Mpf>, Option<Mpf>, i64, i64), Fail> {
        let (deferred, raised) = (take_deferred_error(), take_eval_error());
        let maxprec = o.maxprec;
        let find = || self.find_integer_part(expr, no, o);
        let found = bela_par::work::limited(ROUNDING_WORK, find);
        o.maxprec = maxprec;
        if found.is_none() {
            // Errors for want of digits are not those of the expression.
            let _ = (take_deferred_error(), take_eval_error());
        }
        if let Some(error) = deferred {
            defer_error(error);
        }
        if let Some(error) = raised {
            raise_eval(error);
        }
        match found {
            Some((found, _)) => found,
            None => Err(precision_exhausted(expr).into()),
        }
    }

    #[allow(clippy::type_complexity)]
    fn find_integer_part(
        self,
        expr: &Expr,
        no: i64,
        o: &mut Opts,
    ) -> Result<(Option<Mpf>, Option<Mpf>, i64, i64), Fail> {
        if let Some(n @ (Number::Integer(_) | Number::Rational(_))) = expr.as_number() {
            let x = n.to_big_rational().expect("exact");
            let n = if no > 0 { x.ceil() } else { x.floor() }.to_integer();
            let value = (!n.is_zero()).then(|| mp::from_int(n, 0, FAST));
            return Ok((value, None, INF, 0));
        }
        // The expression is likely less than 2^30 or so.
        let assumed_size = 30;
        let Res::Val(q) = self.evalf_(expr, assumed_size, o)? else {
            return Err(
                EvalfError::Value("Cannot get integer part of Complex Infinity".into()).into(),
            );
        };
        let (mut ire, mut iim) = (q.re, q.im);
        let (ire_acc, iim_acc) = (q.re_acc, q.im_acc);
        // How much extra precision is needed to get within the nearest integer.
        let gap = match (&ire, &iim) {
            (Some(r), Some(i)) => (fastlog(Some(r)) - ire_acc).max(fastlog(Some(i)) - iim_acc),
            (Some(r), None) => fastlog(Some(r)) - ire_acc,
            (None, Some(i)) => fastlog(Some(i)) - iim_acc,
            (None, None) => return Ok((None, None, 0, 0)),
        };
        let margin = 10;
        let prec = if gap >= -margin {
            let prec = evalf_workprec(&(margin + assumed_size + gap))?;
            let Res::Val(q) = self.evalf_(expr, prec, o)? else {
                return Err(Fail::NotImpl);
            };
            ire = q.re;
            iim = q.im;
            prec
        } else {
            assumed_size
        };
        let known = std::cell::OnceCell::new();
        let parts = [ire.clone(), iim.clone()];
        let proved = |i: usize, n: &Int| {
            known.get_or_init(|| self.proved_integers(expr, &parts))[i].as_ref() == Some(n)
        };
        if prec > DEFAULT_MAXPREC / 3 {
            // The digits before the point come on top of the usual ones.
            o.maxprec = Some(o.maxprec().max(DEFAULT_MAXPREC.saturating_add(prec)));
        }
        let mut re_ = None;
        let mut im_ = None;
        let (mut re_acc, mut im_acc) = (0, 0);
        if let Some(r) = ire.filter(|r| *r != Mpf::zero()) {
            let part = self.func_unevaluated_raw(Func::Re, expr);
            re_ = Some(self.calc_integer_part(&part, r, no, prec, o, &|n| proved(0, n))?);
            re_acc = INF;
        }
        if let Some(i) = iim.filter(|i| *i != Mpf::zero()) {
            let part = self.func_unevaluated_raw(Func::Im, expr);
            im_ = Some(self.calc_integer_part(&part, i, no, prec, o, &|n| proved(1, n))?);
            im_acc = INF;
        }
        Ok((re_, im_, re_acc, im_acc))
    }

    /// The parts of `expr`, with the values `parts`, that are proved to be
    /// integers. More digits never show that.
    fn proved_integers(self, expr: &Expr, parts: &[Option<Mpf>; 2]) -> [Option<Int>; 2] {
        let near = parts.each_ref().map(|part| {
            let Some(x) = part else {
                return Some(Int::zero());
            };
            let n = mp::to_int(x, Some(RND)).ok()?;
            let rest = mp::mpf_sub(x, &mp::from_int(n.clone(), 0, FAST), 53, FAST);
            (rest.is_zero() || fastlog(Some(&rest)) < -8).then_some(n)
        });
        let vanishes = |e: &Expr, n: Expr| {
            let difference = self.sub_(e, &n);
            kernel::ext::certified_sign::algebraic_zero(&difference) == Ok(Some(true))
        };
        let integer = |n: &Int| self.number(Number::Integer(Integer::from_big(n.clone())));
        // The number itself takes fewer digits than one of its parts.
        if let [Some(re), Some(im)] = &near {
            let i = self.mul_(vec![integer(im), self.imaginary_unit()]);
            if vanishes(expr, self.add_(vec![integer(re), i])) {
                return near;
            }
        }
        let [re, im] = near;
        let proved = |f: Func, n: Option<Int>, part: &Option<Mpf>| {
            n.filter(|n| {
                part.is_none() || vanishes(&self.func_unevaluated_raw(f, expr), integer(n))
            })
        };
        [
            proved(Func::Re, re, &parts[0]),
            proved(Func::Im, im, &parts[1]),
        ]
    }

    /// `re(e, evaluate=False)` or `im(e, evaluate=False)`.
    fn func_unevaluated_raw(self, f: Func, e: &Expr) -> Expr {
        self.intern(Node::Func(f, Box::new([e.clone()])))
    }

    /// `calc_part(re_im, nexpr)` of `get_integer_part`.
    fn calc_integer_part(
        self,
        re_im: &Expr,
        nexpr: Mpf,
        no: i64,
        prec: i64,
        o: &mut Opts,
        proved: &dyn Fn(&Int) -> bool,
    ) -> Result<Mpf, Fail> {
        let to_int = |m: &Mpf| {
            mp::to_int(m, Some(RND)).map_err(|_| {
                Fail::Err(EvalfError::Value("cannot convert inf or nan to int".into()))
            })
        };
        if mp::to_int(&nexpr, Some(RND)).is_err() {
            // An argument without a finite value has no integer part: the
            // floor or ceiling stays as written.
            return Err(Fail::NotImpl);
        }
        let mut is_int = nexpr.exp.clone() == 0;
        let mut nexpr = nexpr;
        let mut nint = to_int(&nexpr)?;
        let mut re_im = re_im.clone();
        let mut no_digits = false;
        if is_int {
            // Make sure there was enough precision to tell nint from re_im.
            let d = self.sub_(
                &re_im,
                &self.number(Number::Integer(Integer::from_big(nint.clone()))),
            );
            let Res::Val(q) = self.evalf_(&d, 10, o)? else {
                return Err(Fail::NotImpl);
            };
            let mut ire = q.re;
            if ire.is_none() {
                // The difference is exactly zero.
                return Ok(mp::from_int(nint, 0, FAST));
            }
            // Without any digit of the difference, it may as well not be zero.
            let known = q.re_acc >= 3;
            let size = -fastlog(ire.as_ref()) + 2;
            if known && size > prec {
                let Res::Val(q) = self.evalf_(&re_im, evalf_workprec(&size)?, o)? else {
                    return Err(Fail::NotImpl);
                };
                ire = q.re;
                nexpr = ire.clone().ok_or(Fail::NotImpl)?;
            }
            nint = to_int(&nexpr)?;
            // `_, _, new_exp, _ = ire` (a TypeError in SymPy when ire is None)
            let new_exp = ire.as_ref().ok_or(Fail::NotImpl)?.exp.clone();
            is_int = known && new_exp == 0;
            no_digits = !known && o.subs.is_none();
        }
        if !is_int {
            // With subs whose values all have integer real and imaginary
            // parts, substitute them into the expression.
            if let Some(subs) = o.subs.clone() {
                let int_reim = |v: &Expr| {
                    let int_valued = |p: &Expr| match p.as_number() {
                        Some(Number::Integer(_)) => true,
                        Some(Number::Float(f)) => f.is_integer_valued(),
                        _ => false,
                    };
                    int_valued(v) || {
                        let (a, b) = self.as_real_imag_full(v, true);
                        int_valued(&a) && int_valued(&b)
                    }
                };
                if subs.iter().all(|(_, v)| int_reim(v)) {
                    re_im = self.subs_all(&re_im, &subs);
                }
            }
            let n = self.number(Number::Integer(Integer::from_big(nint.clone())));
            let re_im = self.unevaluated_add(vec![re_im, self.neg_(&n)]);
            let (mut x, acc) = if no_digits {
                (None, 0)
            } else {
                let Res::Val(q) = self.evalf_(&re_im, 10, o)? else {
                    return Err(Fail::NotImpl);
                };
                let acc = complex_accuracy(&val(q.re.clone(), None, q.re_acc, 0));
                (q.re, acc)
            };
            if acc < 3 {
                // check_target raised PrecisionExhausted (building its
                // message first, which can raise): fine only if the
                // difference is zero.
                // (`re_im.equals(0)`: the expansion first, then SymPy's
                // full `equals`)
                let exhausted = match precision_exhausted(&re_im) {
                    e @ EvalfError::PrecisionExhausted(_) => e,
                    e => return Err(e.into()),
                };
                if !self.equals_zero(&re_im)
                    && !proved(&nint)
                    && !matches!(self.equals(&re_im, &self.zero()), Ok(Some(true)))
                {
                    x = self.followed_difference(&re_im, o);
                    if x.is_none() {
                        return Err(exhausted.into());
                    }
                } else {
                    x = None;
                }
            }
            let x = x.unwrap_or_else(Mpf::zero);
            if i64::from(mp::mpf_cmp(&x, &Mpf::zero())) == no {
                nint += no;
            }
        }
        Ok(mp::from_int(nint, 0, FAST))
    }

    /// The value of a difference from an integer, with enough digits to show
    /// that it isn't zero.
    fn followed_difference(self, e: &Expr, o: &mut Opts) -> Option<Mpf> {
        let maxprec = o.maxprec;
        o.maxprec = Some(o.maxprec().max(DIFFERENCE_BITS));
        let value = self.evalf_(e, 10, o);
        o.maxprec = maxprec;
        match value {
            Ok(Res::Val(q)) if q.re_acc >= 3 => q.re,
            _ => None,
        }
    }

    /// `e.equals(0)` where SymPy's `get_integer_part` asks it, as far as
    /// bela can decide: the expansion of `e` (with `re` and `im`
    /// evaluated) is zero.
    pub(crate) fn equals_zero(self, e: &Expr) -> bool {
        let mut map = kernel::hash::ExprMap::default();
        for n in kernel::traverse::post_order(std::slice::from_ref(e)) {
            if let Node::Func(f @ (Func::Re | Func::Im), a) = n.node() {
                let a0 = map.get(&a[0]).cloned().unwrap_or_else(|| a[0].clone());
                map.insert(n.clone(), self.func_(*f, vec![a0]));
            }
        }
        let e = self.xreplace_one(e, &map);
        let e = self.expand_(&e);
        e.is_zero() || facts(&e).zero() == Some(true)
    }
}
