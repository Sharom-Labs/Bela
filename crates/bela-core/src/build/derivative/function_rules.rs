use super::*;

impl Context {
    /// `Function._eval_derivative`: the chain rule over the arguments.
    pub(super) fn function_eval_derivative(&self, e: &Expr, s: &Expr) -> Result<Expr> {
        let mut terms = Vec::new();
        for (i, a) in e.args().iter().enumerate() {
            let da = self.diff1(a, s)?;
            if facts(&da).zero() == Some(true) {
                continue;
            }
            let df = self.fdiff(e, i)?;
            terms.push(self.mul_(vec![df, da]));
        }
        Ok(self.add_(terms))
    }

    /// `e.fdiff(i + 1)`: the partial derivative of a function node with
    /// respect to argument `i`.
    pub(super) fn fdiff(&self, e: &Expr, i: usize) -> Result<Expr> {
        match e.node() {
            // floor, ceiling, frac and Mod have no fdiff of their own.
            Node::Func(Func::Floor | Func::Ceiling | Func::Frac | Func::Mod, _) => {
                self.default_fdiff(e, i)
            }
            Node::Func(f, a) if f.is_orthopoly() => {
                match crate::ext::special_functions::get()
                    .map_or(Ok(None), |methods| methods.fdiff_checked(self, e, *f, a, i))?
                {
                    Some(r) => Ok(r),
                    None => self.default_fdiff(e, i),
                }
            }
            // KroneckerDelta stays kernel-owned and has no fdiff.
            Node::Func(Func::KroneckerDelta, _) => self.default_fdiff(e, i),
            Node::Func(f, a) if f.is_codegen_fn() => {
                match crate::ext::codegen_functions::rules().fdiff(self, e, *f, a, i) {
                    Some(r) => Ok(r),
                    None => self.default_fdiff(e, i),
                }
            }
            // The special functions: `ArgumentIndexError` gives the default.
            Node::Func(f, a) if f.is_special_fn() || f.is_function_payload() => {
                match self.special_fn_fdiff(e, *f, a, i) {
                    Some(r) => Ok(r),
                    None => self.default_fdiff(e, i),
                }
            }
            // adjoint, transpose and the integral transforms have no fdiff
            // of their own.
            Node::Func(Func::Adjoint | Func::Transpose, _) => self.default_fdiff(e, i),
            Node::Func(f, _) if f.is_transform() => self.default_fdiff(e, i),
            Node::Func(f, a) => Ok(self.builtin_fdiff(e, *f, a, i)),
            Node::Apply(h, a) => match h.def().and_then(|d| d.fdiff(self, a, i)) {
                Some(r) if self.owns(&r) => Ok(r),
                _ => match self.as_base(e) {
                    Some(b) => Ok(self.rewrap_base_result(h, &self.fdiff(&b, i)?, a)),
                    None => self.default_fdiff(e, i),
                },
            },
            _ => unreachable!("fdiff of a non-function"),
        }
    }

    /// `e.fdiff(i + 1)` for a function node `e`: the function's own `fdiff`,
    /// or SymPy's default `Function.fdiff`.
    pub fn function_fdiff(&self, e: &Expr, i: usize) -> Result<Expr> {
        self.check(e)?;
        if !matches!(e.node(), Node::Func(..) | Node::Apply(..)) || i >= e.args().len() {
            return Err(Error::InvalidArgument(format!(
                "{ARGUMENT_INDEX_ERROR}{} for Function {e}",
                i + 1
            )));
        }
        let result = match e.node() {
            // re, im, sign, arg and conjugate have no fdiff of their own.
            // Piecewise has no fdiff of its own either (`Function.fdiff`).
            Node::Func(
                Func::Re | Func::Im | Func::Sign | Func::Arg | Func::Conjugate | Func::Piecewise,
                _,
            ) => self.default_fdiff(e, i),
            _ => self.fdiff(e, i),
        };
        result.and_then(crate::ext::required::checked)
    }

    /// `Function.fdiff`: `Derivative(f(x), x)`, or for an argument that
    /// isn't a plain variable, `Subs(Derivative(f(xi), xi), xi, arg)`.
    pub fn default_fdiff(&self, e: &Expr, ix: usize) -> Result<Expr> {
        self.check(e)?;
        // exp has a single public argument even when represented as E**x.
        let exponential = matches!(e.node(), Node::Pow([b, _]) if matches!(b.node(), Node::Special(crate::Special::E)));
        let args = if exponential {
            &e.args()[1..]
        } else {
            e.args()
        };
        if ix >= args.len() {
            return Err(Error::InvalidArgument(format!(
                "{ARGUMENT_INDEX_ERROR}{} for Function {e}",
                ix + 1
            )));
        }
        let a = &args[ix];
        // `A._diff_wrt`: an `ExprCondPair` (a Piecewise argument) is no
        // `Expr` and lacks the attribute.
        if matches!(a.node(), Node::Compound(Compound::ExprCondPair, _)) {
            return Err(Error::Attribute(
                "'ExprCondPair' object has no attribute '_diff_wrt'".into(),
            ));
        }
        if self.diff_wrt(a)? {
            let lone = args.len() == 1 || !is_symbol(a);
            if lone
                || !args
                    .iter()
                    .enumerate()
                    .any(|(i, v)| i != ix && self.free_symbols(v).contains(a))
            {
                return self.derivative_(e, vec![(a.clone(), self.one())], false);
            }
        }
        let name = format!("xi_{}", ix + 1);
        // Function.fdiff uses Dummy(..., dummy_index=hash(argument)). Python
        // hashes are signed; the index also participates in canonical order, so
        // it must be the same in every process.
        let mut index = scope::structural_hash(a)
            .map(|hash| crate::Integer::from(hash as i64))
            .unwrap_or_else(|| crate::Integer::from_big(a.structural_hash().into()));
        let mut d = self.dummy_indexed(Some(&name), &[], Some(index.clone()))?;
        // In `g(A, d)` with the `d` of another derivative, the new one must differ.
        let others = || args.iter().enumerate().filter(|(i, _)| *i != ix);
        while others().any(|(_, v)| self.free_symbols(v).contains(&d)) {
            index = index.add(&crate::Integer::from(1));
            d = self.dummy_indexed(Some(&name), &[], Some(index.clone()))?;
        }
        let mut new_args = args.to_vec();
        new_args[ix] = d.clone();
        let fd = if exponential {
            self.func(Func::Exp, &new_args)?
        } else {
            self.rebuild(e.node(), new_args)?
        };
        let inner = self.derivative_(&fd, vec![(d.clone(), self.one())], false)?;
        self.subs_new(&inner, vec![d], vec![a.clone()])
    }
}
