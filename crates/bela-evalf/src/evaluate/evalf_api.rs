//! The internals of `sympy.core.evalf` that SymPy exposes: `evalf(x,
//! prec, options)` (the `(re, im, re_acc, im_acc)` result), and
//! `get_integer_part(expr, no, options)`. A child of the evalf module.

use super::kernel;
use bela_mp::mpf::Mpf;

use super::{EvalfDictOptions, EvalfParts, EvalfQuad, Evaluator};
use super::{EvalfError, Fail, Opts, Res};
use kernel::expr::Expr;

fn opts(options: &EvalfDictOptions) -> Opts {
    Opts {
        maxprec: options.maxprec,
        chop: options.chop,
        strict: options.strict,
        subs: options.subs.clone().map(std::rc::Rc::new),
        quad_osc: options.quad_osc,
        ..Opts::default()
    }
}

fn parts(re: Option<Mpf>, im: Option<Mpf>, re_acc: i64, im_acc: i64) -> EvalfParts {
    let zero = re.is_none() && im.is_none();
    EvalfParts {
        re_acc: (re.is_some() || zero).then_some(re_acc),
        im_acc: im.is_some().then_some(im_acc),
        re,
        im,
    }
}

fn fail(f: Fail, x: &Expr) -> EvalfError {
    match f {
        Fail::Err(e) => e,
        Fail::MagnitudeUnknown => super::precision_exhausted(x),
        Fail::NotImpl => EvalfError::NotImplemented("evalf of this expression".into()),
    }
}

impl Evaluator<'_> {
    /// SymPy's `evalf(x, prec, options)`:  the value of `x` to `prec` bits,
    /// as its parts and their accuracies.
    pub fn evalf_parts(
        self,
        x: &Expr,
        prec: i64,
        options: &EvalfDictOptions,
    ) -> Result<EvalfQuad, EvalfError> {
        self.check_owned(x)
            .map_err(|_| EvalfError::Value("an expression of another context".into()))?;
        let mut o = opts(options);
        match self.evalf_result(x, prec, &mut o).map_err(|f| fail(f, x))? {
            Res::Zoo => Ok(EvalfQuad::Zoo),
            Res::Val(q) => Ok(EvalfQuad::Parts(parts(q.re, q.im, q.re_acc, q.im_acc))),
        }
    }

    /// SymPy's `get_integer_part(expr, no, options)`: the floor (`no` -1)
    /// or ceiling (`no` 1) of each part of `expr`.
    pub fn get_integer_part_parts(
        self,
        expr: &Expr,
        no: i64,
        options: &EvalfDictOptions,
    ) -> Result<EvalfParts, EvalfError> {
        self.check_owned(expr)
            .map_err(|_| EvalfError::Value("an expression of another context".into()))?;
        let mut o = opts(options);
        let (re, im, re_acc, im_acc) = self
            .get_integer_part(expr, no, &mut o)
            .map_err(|f| fail(f, expr))?;
        Ok(EvalfParts {
            re_acc: re.is_some().then_some(re_acc),
            im_acc: im.is_some().then_some(im_acc),
            re,
            im,
        })
    }
}
