use super::*;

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

    /// `get_integer_part(expr, no, options)`.
    #[allow(clippy::type_complexity)]
    pub(super) fn get_integer_part(
        self,
        expr: &Expr,
        no: i64,
        o: &mut Opts,
    ) -> Result<(Option<Mpf>, Option<Mpf>, i64, i64), Fail> {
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
        let mut re_ = None;
        let mut im_ = None;
        let (mut re_acc, mut im_acc) = (0, 0);
        if let Some(r) = ire.filter(|r| *r != Mpf::zero()) {
            let part = self.func_unevaluated_raw(Func::Re, expr);
            re_ = Some(self.calc_integer_part(&part, r, no, prec, o)?);
            re_acc = INF;
        }
        if let Some(i) = iim.filter(|i| *i != Mpf::zero()) {
            let part = self.func_unevaluated_raw(Func::Im, expr);
            im_ = Some(self.calc_integer_part(&part, i, no, prec, o)?);
            im_acc = INF;
        }
        Ok((re_, im_, re_acc, im_acc))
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
    ) -> Result<Mpf, Fail> {
        let to_int = |m: &Mpf| {
            mp::to_int(m, Some(RND)).map_err(|_| {
                Fail::Err(EvalfError::Value("cannot convert inf or nan to int".into()))
            })
        };
        let mut is_int = nexpr.exp.clone() == 0;
        let mut nexpr = nexpr;
        let mut nint = to_int(&nexpr)?;
        let mut re_im = re_im.clone();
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
            let size = -fastlog(ire.as_ref()) + 2;
            if size > prec {
                let Res::Val(q) = self.evalf_(&re_im, evalf_workprec(&size)?, o)? else {
                    return Err(Fail::NotImpl);
                };
                ire = q.re;
                nexpr = ire.clone().ok_or(Fail::NotImpl)?;
            }
            nint = to_int(&nexpr)?;
            // `_, _, new_exp, _ = ire` (a TypeError in SymPy when ire is None)
            let new_exp = ire.as_ref().ok_or(Fail::NotImpl)?.exp.clone();
            is_int = new_exp == 0;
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
            let Res::Val(q) = self.evalf_(&re_im, 10, o)? else {
                return Err(Fail::NotImpl);
            };
            let mut x = q.re.clone();
            let acc = complex_accuracy(&val(q.re, None, q.re_acc, 0));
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
                    && !matches!(self.equals(&re_im, &self.zero()), Ok(Some(true)))
                {
                    return Err(exhausted.into());
                }
                x = None;
            }
            let x = x.unwrap_or_else(Mpf::zero);
            if i64::from(mp::mpf_cmp(&x, &Mpf::zero())) == no {
                nint += no;
            }
        }
        Ok(mp::from_int(nint, 0, FAST))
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
