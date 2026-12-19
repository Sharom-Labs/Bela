//! `TransferFunction`'s factories and methods, in the order of SymPy's
//! `lti.py` (so the same expressions are built and the same errors raised
//! first). Arithmetic is Python's operators on SymPy objects (`py_add`, ...).
use super::ControlClass as C;
use crate::assume::{Fact, ask};
use crate::expr::Special;
use crate::number::Number;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::traverse::post_order;
use crate::{AssocSignature, Error, Expr, Node, Result};
use bela_polytools::options::PolyOpts;
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::RootofContext as _;
use bela_polytools::prelude::RootsOptionsContext as _;
use bela_polytools::prelude::RootsResultsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

/// A pole or zero: the root, and whether SymPy holds it as a Python `int`
/// literal (`roots`'s +/-1 heuristic).
pub type Root = (Expr, bool);

/// `TransferFunction.is_proper`, `is_strictly_proper` and `is_biproper`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Properness {
    Proper,
    StrictlyProper,
    Biproper,
}

/// SymPy's message for a transfer function with a zero denominator, as
/// the factories raise it (a `ZeroDivisionError`).
const ZERO_DEN: &str = "TransferFunction cannot have a zero denominator.";

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ControlTransferContext {
    /// `TransferFunction(num, den, var)`.
    fn control_tf(&self, num: Expr, den: Expr, var: Expr) -> Result<Expr>;
    /// `num`, `den` and `var` of a `TransferFunction` (or a
    /// `PIDController`).
    fn control_tf_parts<'a>(&self, e: &'a Expr) -> Result<(&'a Expr, &'a Expr, &'a Expr)>;
    /// `TransferFunction.from_rational_expression(expr, var)` (`var`
    /// given).
    fn control_tf_from_rational(&self, expr: &Expr, var: &Expr) -> Result<Expr>;
    /// `from_rational_expression(expr)`'s `var=None`: the one free symbol
    /// of `expr`, else SymPy's `ValueError`.
    fn control_tf_rational_var(&self, expr: &Expr) -> Result<Expr>;
    /// `tf._eval_evalf(prec)`: `None` when the numerator or denominator
    /// has no `_eval_evalf` (SymPy then fails to sympify `None`).
    fn control_tf_evalf(&self, tf: &Expr, prec: i64) -> Result<Option<Expr>>;
    /// `TransferFunction.from_coeff_lists(num_list, den_list, var)`: the
    /// coefficients from the highest power down.
    fn control_tf_from_coeff_lists(&self, nums: &[Expr], dens: &[Expr], var: &Expr)
    -> Result<Expr>;
    /// `TransferFunction.from_zpk(zeros, poles, gain, var)`.
    fn control_tf_from_zpk(
        &self,
        zeros: &[Expr],
        poles: &[Expr],
        gain: &Expr,
        var: &Expr,
    ) -> Result<Expr>;
    /// `-tf`.
    fn control_tf_neg(&self, tf: &Expr) -> Result<Expr>;
    /// `tf**p` of a sympified `p`.
    fn control_tf_pow(&self, tf: &Expr, p: &Expr) -> Result<Expr>;
    /// `tf.expand()`.
    fn control_tf_expand(&self, tf: &Expr) -> Result<Expr>;
    /// `tf.simplify()`.
    fn control_tf_cancel(&self, tf: &Expr) -> Result<Expr>;
    /// `tf.poles()`.
    fn control_tf_poles(&self, tf: &Expr) -> Result<Vec<Root>>;
    /// `tf.zeros()`.
    fn control_tf_zeros(&self, tf: &Expr) -> Result<Vec<Root>>;
    /// `tf.is_stable()`: `fuzzy_and` of whether the real part of each pole
    /// is negative.
    fn control_tf_is_stable(&self, tf: &Expr) -> Result<Option<bool>>;
    /// `tf.dc_gain()`: `limit(num/den, var, 0)` of the unevaluated quotient.
    fn control_tf_dc_gain(&self, tf: &Expr) -> Result<Expr>;
    /// `tf.is_proper`, `tf.is_strictly_proper` or `tf.is_biproper`.
    fn control_tf_properness(&self, tf: &Expr, kind: Properness) -> Result<bool>;
    /// `tf.eval_frequency(other)` of a sympified `other`.
    fn control_tf_eval_frequency(&self, tf: &Expr, other: &Expr) -> Result<Expr>;
}

impl ControlTransferContext for crate::Context {
    fn control_tf(&self, num: Expr, den: Expr, var: Expr) -> Result<Expr> {
        self.control_new(C::TransferFunction, vec![num, den, var])
    }
    fn control_tf_parts<'a>(&self, e: &'a Expr) -> Result<(&'a Expr, &'a Expr, &'a Expr)> {
        match e.node() {
            Node::Compound(
                crate::control::head::TRANSFER_FUNCTION | crate::control::head::PID_CONTROLLER,
                a,
            ) => Ok((&a[0], &a[1], &a[2])),
            _ => Err(Error::Type(format!(
                "expected a TransferFunction, got {}",
                crate::order::class_name(e)
            ))),
        }
    }
    fn control_tf_from_rational(&self, expr: &Expr, var: &Expr) -> Result<Expr> {
        let (n, d) = self.numer_denom(expr)?;
        let zoo = |e: &Expr| {
            post_order(std::slice::from_ref(e))
                .iter()
                .any(|x| matches!(x.node(), Node::Special(Special::ComplexInfinity)))
        };
        if d.is_zero() || zoo(&n) {
            return Err(Error::ZeroDivision(ZERO_DEN.into()));
        }
        self.control_tf(n, d, var.clone())
    }
    fn control_tf_rational_var(&self, expr: &Expr) -> Result<Expr> {
        let syms = self.free_symbols(expr);
        if syms.len() == 1 {
            return Ok(syms.into_iter().next().expect("one symbol"));
        }
        let msg = if syms.is_empty() {
            "Positional argument `var` not found in the TransferFunction defined. Specify it \
             manually."
                .to_owned()
        } else {
            let mut names: Vec<String> = syms.iter().map(crate::display::to_str).collect();
            names.sort();
            format!(
                "Conflicting values found for positional argument `var` ({{{}}}). Specify it \
                 manually.",
                names.join(", ")
            )
        };
        Err(Error::InvalidArgument(crate::error_text::filldedent(&msg)))
    }
    fn control_tf_evalf(&self, tf: &Expr, prec: i64) -> Result<Option<Expr>> {
        let (n, d, var) = self.control_tf_parts(tf)?;
        let (Some(n), Some(d)) = (self.eval_evalf_at(n, prec), self.eval_evalf_at(d, prec)) else {
            return Ok(None);
        };
        self.control_tf(n, d, var.clone()).map(Some)
    }
    fn control_tf_from_coeff_lists(
        &self,
        nums: &[Expr],
        dens: &[Expr],
        var: &Expr,
    ) -> Result<Expr> {
        let sum = |cs: &[Expr]| -> Result<Expr> {
            let powers = (0..cs.len())
                .map(|i| self.pow(var, &self.integer(i as i64)))
                .collect::<Result<Vec<_>>>()?;
            let mut sum = self.zero();
            for (c, p) in cs.iter().rev().zip(&powers) {
                sum = self.py_add(&sum, &self.py_mul(c, p)?)?;
            }
            Ok(sum)
        };
        let (num, den) = (sum(nums)?, sum(dens)?);
        if den.is_zero() {
            return Err(Error::ZeroDivision(ZERO_DEN.into()));
        }
        self.control_tf(num, den, var.clone())
    }
    fn control_tf_from_zpk(
        &self,
        zeros: &[Expr],
        poles: &[Expr],
        gain: &Expr,
        var: &Expr,
    ) -> Result<Expr> {
        let product = |rs: &[Expr]| -> Result<Expr> {
            let mut p = self.one();
            for r in rs {
                p = self.py_mul(&p, &self.py_sub(var, r)?)?;
            }
            Ok(p)
        };
        let (np, dp) = (product(zeros)?, product(poles)?);
        self.control_tf(self.py_mul(gain, &np)?, dp, var.clone())
    }
    fn control_tf_neg(&self, tf: &Expr) -> Result<Expr> {
        let (n, d, v) = self.control_tf_parts(tf)?;
        self.control_tf(self.neg(n)?, d.clone(), v.clone())
    }
    fn control_tf_pow(&self, tf: &Expr, p: &Expr) -> Result<Expr> {
        let (n, d, v) = self.control_tf_parts(tf)?;
        let Some(Number::Integer(k)) = p.as_number() else {
            return Err(Error::InvalidArgument(
                "Exponent must be an integer.".into(),
            ));
        };
        if k.is_zero() {
            return self.control_tf(self.one(), self.one(), v.clone());
        }
        let (num, den, p) = if k.is_negative() {
            (d, n, self.integer(k.neg()))
        } else {
            (n, d, p.clone())
        };
        self.control_tf(self.pow(num, &p)?, self.pow(den, &p)?, v.clone())
    }
    fn control_tf_expand(&self, tf: &Expr) -> Result<Expr> {
        let (n, d, v) = self.control_tf_parts(tf)?;
        self.control_tf(self.expand(n)?, self.expand(d)?, v.clone())
    }
    fn control_tf_cancel(&self, tf: &Expr) -> Result<Expr> {
        let (n, d, v) = self.control_tf_parts(tf)?;
        self.control_tf_simplify(&[n.clone(), d.clone(), v.clone()])
    }
    fn control_tf_poles(&self, tf: &Expr) -> Result<Vec<Root>> {
        let (_, d, v) = self.control_tf_parts(tf)?;
        self.control_roots(d, v)
    }
    fn control_tf_zeros(&self, tf: &Expr) -> Result<Vec<Root>> {
        let (n, _, v) = self.control_tf_parts(tf)?;
        self.control_roots(n, v)
    }
    fn control_tf_is_stable(&self, tf: &Expr) -> Result<Option<bool>> {
        let mut answers = Vec::new();
        for (p, literal) in self.control_tf_poles(tf)? {
            if literal {
                return Err(Error::Attribute(
                    "'int' object has no attribute 'as_real_imag'".into(),
                ));
            }
            let (re, _) = self.as_real_imag_deep(&p, true)?;
            answers.push(ask(&re, Fact::Negative));
            if let Some(e) = crate::take_pending_error() {
                return Err(e);
            }
        }
        let mut rv = Some(true);
        for a in answers {
            match a {
                Some(false) => return Ok(Some(false)),
                a if rv == Some(true) => rv = a,
                _ => {}
            }
        }
        Ok(rv)
    }
    fn control_tf_dc_gain(&self, tf: &Expr) -> Result<Expr> {
        let (n, d, v) = self.control_tf_parts(tf)?;
        let inv = self.pow_unevaluated(d, &self.integer(-1))?;
        let m =
            self.assoc_constructor(vec![n.clone(), inv], true, false, AssocSignature::Default)?;
        let l = self.limit_node(&m, v, &self.zero(), "+")?;
        self.limit_doit(&l, false)
    }
    fn control_tf_properness(&self, tf: &Expr, kind: Properness) -> Result<bool> {
        let (n, d, v) = self.control_tf_parts(tf)?;
        let (dn, dd) = (self.control_degree(n, v)?, self.control_degree(d, v)?);
        // `-oo` (None) is below every degree.
        Ok(match kind {
            Properness::Proper => dn <= dd,
            Properness::StrictlyProper => dn < dd,
            Properness::Biproper => dn == dd,
        })
    }
    fn control_tf_eval_frequency(&self, tf: &Expr, other: &Expr) -> Result<Expr> {
        let (n, d, v) = self.control_tf_parts(tf)?;
        let tf = self.control_tf(self.subs(n, v, other)?, self.subs(d, v, other)?, v.clone())?;
        self.expand(&self.control_to_expr(&tf)?)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ControlTransferContextInternal {
    /// `_roots(Poly(e, var), var)`: `roots(p, var, multiple=True)`, or
    /// every `rootof(p, var, k)` when the roots in radicals are not all.
    fn control_roots(&self, e: &Expr, var: &Expr) -> Result<Vec<Root>>;
    /// `degree(e, var)` of a numerator or denominator: `None` for `-oo`.
    fn control_degree(&self, e: &Expr, var: &Expr) -> Result<Option<i64>>;
}

impl ControlTransferContextInternal for crate::Context {
    fn control_roots(&self, e: &Expr, var: &Expr) -> Result<Vec<Root>> {
        let opts = PolyOpts {
            gens: vec![var.clone()],
            ..Default::default()
        };
        let p = self.poly_new_opts(e, &opts)?;
        let raw = self.roots_poly(&p, bela_polytools::roots::RootsOpts::default(), true)?;
        let r = self.roots_finish(raw, None, None, false)?;
        let all = self.roots_multiple(&r.roots);
        let n = self.poly_degree(&p, 0);
        if n == Some(all.len() as i64) {
            return Ok(all
                .into_iter()
                .map(|e| {
                    let lit = r.is_literal(&e);
                    (e, lit)
                })
                .collect());
        }
        let Some(n) = n else {
            return Err(Error::Type(
                "'NegativeInfinity' object cannot be interpreted as an integer".into(),
            ));
        };
        (0..n)
            .map(|k| {
                let root = self.crootof_new(
                    bela_polytools::rootof::PolyArg::Poly(&p),
                    Some(var),
                    k,
                    true,
                )?;
                Ok((root, false))
            })
            .collect()
    }
    fn control_degree(&self, e: &Expr, var: &Expr) -> Result<Option<i64>> {
        let is_number = matches!(
            e.node(),
            Node::Number(_)
                | Node::Special(
                    Special::Infinity
                        | Special::NegativeInfinity
                        | Special::NaN
                        | Special::ComplexInfinity
                )
        );
        if is_number {
            return Ok(if e.is_zero() { None } else { Some(0) });
        }
        let has = post_order(std::slice::from_ref(e)).iter().any(|x| x == var);
        if !has && ask(e, Fact::Commutative) != Some(false) {
            return Ok(Some(0));
        }
        let opts = PolyOpts {
            gens: vec![var.clone()],
            ..Default::default()
        };
        let p = self.poly_new_opts(e, &opts)?;
        Ok(self.poly_degree(&p, 0))
    }
}
