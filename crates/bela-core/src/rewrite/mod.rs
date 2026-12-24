//! `expr.rewrite(f)` for the elementary and special functions, and
//! `to_nnf` for logic.
//!
//! Ported from SymPy 1.14: `Basic.rewrite` and `Basic._rewrite`
//! (`sympy/core/basic.py`), the `_eval_rewrite_as_*` methods of the
//! elementary functions (`sympy/functions/elementary/trigonometric.py`,
//! `hyperbolic.py`, `exponential.py`, `complexes.py`, `miscellaneous.py`,
//! `integers.py`, `piecewise.py`), of `Heaviside` and `DiracDelta`
//! (`sympy/functions/special/delta_functions.py`), of the gamma functions
//! and factorials, of `Pow` (`sympy/core/power.py`), `Exp1` and `Xor`, and
//! the `to_nnf` methods of `sympy/logic/boolalg.py`.
//!
//! `Context::rewrite` walks the whole tree like `Basic._rewrite` (deep, no
//! pattern); `Context::rewrite_node` is the rule of one node, which the
//! Python `Basic._rewrite` calls for the nodes without a Python
//! `_eval_rewrite_as_<target>` method.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::number::Integer;
use crate::order::sympy_args;
use crate::traverse::post_order;

mod kronecker;
pub mod native;

mod nnf;
mod piecewise;
pub mod rules;
pub mod support;

pub use nnf::register_to_nnf;
use support::log_arg;

/// The targets bela can rewrite in terms of: the `<name>` of the
/// `_eval_rewrite_as_<name>` methods.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Tan,
    Sin,
    Cos,
    Cot,
    Sec,
    Csc,
    Atan,
    Asin,
    Acos,
    Acot,
    Asec,
    Acsc,
    Sinh,
    Cosh,
    Tanh,
    Coth,
    Sech,
    Csch,
    Asinh,
    Acosh,
    Atanh,
    Acsch,
    Atan2,
    Exp,
    Log,
    /// `sqrt`.
    Sqrt,
    /// The class `Pow`.
    Pow,
    /// The builtin `pow`.
    PowFn,
    /// The `"sincos"` hint.
    Sincos,
    /// `"tractable"`.
    Tractable,
    /// `"intractable"`.
    Intractable,
    Piecewise,
    ITE,
    Abs,
    Sign,
    Heaviside,
    DiracDelta,
    /// `"HeavisideDiracDelta"` (`SingularityFunction`'s).
    HeavisideDiracDelta,
    Re,
    Im,
    Conjugate,
    Arg,
    Floor,
    Ceiling,
    Frac,
    /// `gamma`, with the `piecewise` hint.
    Gamma {
        piecewise: bool,
    },
    Factorial,
    Binomial,
    RisingFactorial,
    FallingFactorial,
    Zeta,
    Hermite,
    HermiteProb,
    GoldenRatio,
    TribonacciConstant,
    Bernoulli,
    Genocchi,
    Or,
    And,
    /// `Integral`.
    Integral,
    /// `FiniteSet` (`PowerSet._eval_rewrite_as_FiniteSet`).
    FiniteSet,
    /// `PowerSet` (`FiniteSet._eval_rewrite_as_PowerSet`).
    PowerSet,
    /// `Sum`.
    Sum,
    /// `"polynomial"` (the orthogonal polynomials' old name for `Sum`).
    Polynomial,
    /// `Product`.
    Product,
    KroneckerDelta,
    /// `Indexed` (the tensors of `sympy.tensor.tensor`).
    Indexed,
    /// A special function of `build/special` (`erf`, `hyper`, ...).
    Fn(Func),
}

impl Target {
    /// The target by its SymPy function name.
    pub fn from_name(name: &str) -> Option<Target> {
        use Target::*;
        Some(match name {
            "tan" => Tan,
            "sin" => Sin,
            "cos" => Cos,
            "cot" => Cot,
            "sec" => Sec,
            "csc" => Csc,
            "atan" => Atan,
            "asin" => Asin,
            "acos" => Acos,
            "acot" => Acot,
            "asec" => Asec,
            "acsc" => Acsc,
            "sinh" => Sinh,
            "cosh" => Cosh,
            "tanh" => Tanh,
            "coth" => Coth,
            "sech" => Sech,
            "csch" => Csch,
            "asinh" => Asinh,
            "acosh" => Acosh,
            "atanh" => Atanh,
            "acsch" => Acsch,
            "atan2" => Atan2,
            "exp" => Exp,
            "log" => Log,
            "sqrt" => Sqrt,
            "Pow" => Pow,
            "pow" => PowFn,
            "sincos" => Sincos,
            "tractable" => Tractable,
            "intractable" => Intractable,
            "Piecewise" => Piecewise,
            "ITE" => ITE,
            "Abs" => Abs,
            "sign" => Sign,
            "Heaviside" => Heaviside,
            "DiracDelta" => DiracDelta,
            "HeavisideDiracDelta" => HeavisideDiracDelta,
            "re" => Re,
            "im" => Im,
            "conjugate" => Conjugate,
            "arg" => Arg,
            "floor" => Floor,
            "ceiling" => Ceiling,
            "frac" => Frac,
            "gamma" => Gamma { piecewise: true },
            "factorial" => Factorial,
            "binomial" => Binomial,
            "RisingFactorial" => RisingFactorial,
            "FallingFactorial" => FallingFactorial,
            "zeta" => Zeta,
            "hermite" => Hermite,
            "hermite_prob" => HermiteProb,
            "GoldenRatio" => GoldenRatio,
            "TribonacciConstant" => TribonacciConstant,
            "bernoulli" => Bernoulli,
            "genocchi" => Genocchi,
            "Or" => Or,
            "And" => And,
            "Integral" => Integral,
            "FiniteSet" => FiniteSet,
            "PowerSet" => PowerSet,
            "Sum" => Sum,
            "polynomial" => Polynomial,
            "Product" => Product,
            "KroneckerDelta" => KroneckerDelta,
            "Indexed" => Indexed,
            "Max" => Fn(Func::Max),
            "Min" => Fn(Func::Min),
            _ => {
                return Func::from_name(name)
                    .filter(|f| f.is_special_fn() || matches!(f, Func::Harmonic | Func::Polygamma))
                    .map(Fn);
            }
        })
    }

    /// The function class the target names, for the rounding rules.
    fn round_func(self) -> Option<Func> {
        match self {
            Target::Floor => Some(Func::Floor),
            Target::Ceiling => Some(Func::Ceiling),
            Target::Frac => Some(Func::Frac),
            _ => None,
        }
    }
}

/// `e.has(exp)`: `E**x` is an `exp` too.
fn has_exp(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|x| crate::build::exp::exp_arg(x).is_some())
}

/// `e.has(Symbol)`.
fn has_symbol(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|x| matches!(x.node(), Node::Symbol(_)))
}

impl Context {
    /// `e.rewrite(target)`: every subexpression with a rule for `target`
    /// rewritten, innermost first.
    pub fn rewrite(&self, e: &Expr, target: Target) -> Result<Expr> {
        self.check(e)?;
        self.rewrite_(e, target)
    }

    /// The `_eval_rewrite_as_<target>` rule of the node `e` applied to
    /// `args` (its arguments, rewritten when the rewrite is deep), or None
    /// where SymPy has no such method or it returns None.
    pub fn rewrite_node(&self, e: &Expr, args: &[Expr], target: Target) -> Result<Option<Expr>> {
        self.check(e)?;
        self.check_all(args)?;
        // A class whose Python `args` hide its node's (a `Permutation`'s
        // array form) has no rule.
        if matches!(e.node(), Node::Opaque(..)) && sympy_args(e).len() != args.len() {
            return Ok(None);
        }
        if sympy_args(e).len() != args.len() {
            return Err(Error::InvalidArgument(
                "rewrite_node: wrong number of arguments".into(),
            ));
        }
        if args.is_empty() {
            return Ok(self.atom_rule(e, target));
        }
        self.rewrite_rule(e, args, target)
    }

    #[doc(hidden)]
    pub fn rewrite_(&self, e: &Expr, t: Target) -> Result<Expr> {
        let args = sympy_args(e);
        if args.is_empty() {
            // The rule comes before `if not args: return self`.
            return Ok(self.atom_rule(e, t).unwrap_or_else(|| e.clone()));
        }
        let args = args
            .iter()
            .map(|a| crate::recursion::nested(|| self.rewrite_(a, t))?)
            .collect::<Result<Vec<_>>>()?;
        if let Some(r) = self.rewrite_rule(e, &args, t)? {
            return Ok(r);
        }
        if let Node::Compound(Compound::ExprCondPair, _) = e.node() {
            // ExprCondPair(*args) folds a Piecewise out of the condition.
            let c = self.expr_cond(&args[1])?;
            return Ok(self.expr_cond_pair(&args[0], &c));
        }
        self.rebuild(e.node(), args)
    }

    /// The rules of the atoms: `Exp1._eval_rewrite_as_sin` and
    /// `_eval_rewrite_as_cos`, and the `_eval_rewrite_as_sqrt` of
    /// `GoldenRatio` and `TribonacciConstant`.
    fn atom_rule(&self, e: &Expr, t: Target) -> Option<Expr> {
        let Node::Special(s) = e.node() else {
            return None;
        };
        let i = self.imaginary_unit();
        match (s, t) {
            (Special::E, Target::Sin) => {
                let ipi = self.rw_add(&i, &self.rw_pi_half());
                Some(self.sub_(
                    &self.rw_func(Func::Sin, &ipi),
                    &self.rw_mul(&i, &self.rw_func(Func::Sin, &i)),
                ))
            }
            (Special::E, Target::Cos) => {
                let ipi = self.rw_add(&i, &self.rw_pi_half());
                Some(self.rw_add(
                    &self.rw_func(Func::Cos, &i),
                    &self.rw_mul(&i, &self.rw_func(Func::Cos, &ipi)),
                ))
            }
            (Special::GoldenRatio, Target::Sqrt) => {
                // S.Half + S.Half*sqrt(5)
                let h = self.rw_half();
                Some(self.rw_add(&h, &self.rw_mul(&h, &self.rw_sqrt(&self.int(5)))))
            }
            (Special::TribonacciConstant, Target::Sqrt) => {
                // (1 + cbrt(19 - 3*sqrt(33)) + cbrt(19 + 3*sqrt(33)))/3
                let s33 = self.rw_mul(&self.int(3), &self.rw_sqrt(&self.int(33)));
                let third = self.rat(Integer::ONE, Integer::Small(3));
                let a = self.pow_(&self.sub_(&self.int(19), &s33), &third);
                let b = self.pow_(&self.rw_add(&self.int(19), &s33), &third);
                let n = self.rw_add(&self.rw_add(&self.one(), &a), &b);
                Some(self.div_(&n, &self.int(3)))
            }
            (Special::Catalan, Target::Sum) => {
                // Sum(S.NegativeOne**k / (2*k+1)**2, (k, 0, S.Infinity))
                use crate::assume::Fact;
                let k = self
                    .dummy(
                        Some("k"),
                        &[(Fact::Integer, true), (Fact::Nonnegative, true)],
                        None,
                    )
                    .ok()?;
                let num = self.pow_(&self.int(-1), &k);
                let base = self.rw_add(&self.rw_mul(&self.int(2), &k), &self.one());
                let den = self.pow_(&base, &self.int(2));
                let inf = self.special(Special::Infinity);
                self.sum1(&self.div_(&num, &den), &k, &self.zero(), &inf)
                    .ok()
            }
            _ => None,
        }
    }

    /// `self._eval_rewrite_as_<target>(*args)`, or None where SymPy has no
    /// such method or it returns None.
    #[doc(hidden)]
    pub fn rewrite_rule(&self, e: &Expr, args: &[Expr], t: Target) -> Result<Option<Expr>> {
        // A subclass of a built-in function: its base's rules.
        if let Node::Apply(h, a) = e.node()
            && let Some(b) = self.as_base(e)
        {
            return Ok(self
                .rewrite_rule(&b, args, t)?
                .map(|r| self.rewrap_base_result(h, &r, a)));
        }
        if let Some(f) = t.round_func() {
            return Ok(self.rewrite_round_node_pub(e, args, f));
        }
        match (e.node(), t) {
            (Node::Compound(Compound::Ext(h), _), t)
                if h.has(crate::ext::flags::REWRITE)
                    && let Some(r) = crate::ext::family(h.family).rewrite(e, t, args) =>
            {
                return r;
            }
            (Node::Compound(Compound::PowerSet, _), Target::FiniteSet) => {
                return self.power_set_as_finite_set(&args[0]);
            }
            (Node::Compound(Compound::FiniteSet, _), Target::PowerSet) => {
                return self.finite_set_as_power_set(args);
            }
            (Node::Pow(_), _) => return self.pow_rule(e, args, t),
            (Node::Func(f, _), _) if f.is_codegen_fn() => {
                return crate::ext::codegen_functions::rules().rewrite(self, *f, args, t);
            }
            (Node::Func(f, _), _) if f.is_special_fn() || f.is_function_payload() => {
                return self.special_fn_rewrite(e, *f, args, t);
            }
            (Node::Compound(Compound::ITE, _), Target::Piecewise) => {
                // ITE._eval_rewrite_as_Piecewise
                let t = self.boolean(true);
                return Ok(Some(self.rw_piecewise(
                    vec![(args[1].clone(), args[0].clone()), (args[2].clone(), t)],
                    true,
                )?));
            }
            (Node::Compound(Compound::Xor, xa), Target::Or | Target::And) => {
                return self.xor_rule(xa, t == Target::Or).map(Some);
            }
            (Node::Func(f, _), Target::Sum | Target::Polynomial) if f.is_orthopoly() => {
                return crate::ext::special_functions::get().map_or_else(
                    || {
                        Err(crate::ext::required::missing(
                            "bela-special",
                            "special function rewrite",
                        ))
                    },
                    |methods| methods.rewrite(self, e, *f, args, t),
                );
            }
            (Node::Func(Func::Piecewise, _), Target::KroneckerDelta) => {
                return self.piecewise_as_kronecker(args);
            }
            (Node::Func(Func::Piecewise, _), Target::ITE) => {
                return self.piecewise_as_ite(args).map(Some);
            }
            (Node::Func(_, _), Target::ITE) => return Ok(None),
            (
                Node::Func(f, _),
                Target::Abs | Target::Sign | Target::Heaviside | Target::Conjugate,
            ) => {
                return self.complexes_rule(e, *f, args, t);
            }
            (Node::Func(Func::Re, _), Target::Im) => {
                // re._eval_rewrite_as_im: self.args[0] - I*im(self.args[0])
                let a = &sympy_args(e)[0];
                let i = self.imaginary_unit();
                return Ok(Some(
                    self.sub_(a, &self.rw_mul(&i, &self.rw_func(Func::Im, a))),
                ));
            }
            (Node::Func(Func::Im, _), Target::Re) => {
                // im._eval_rewrite_as_re: -I*(self.args[0] - re(self.args[0]))
                let a = &sympy_args(e)[0];
                let ni = self.neg_(&self.imaginary_unit());
                let d = self.sub_(a, &self.rw_func(Func::Re, a));
                return Ok(Some(self.rw_mul(&ni, &d)));
            }
            (Node::Func(f @ Func::Hermite, _), Target::HermiteProb)
            | (Node::Func(f @ Func::HermiteProb, _), Target::Hermite) => {
                return crate::ext::special_functions::get().map_or_else(
                    || {
                        Err(crate::ext::required::missing(
                            "bela-special",
                            "special function rewrite",
                        ))
                    },
                    |methods| methods.rewrite(self, e, *f, args, t),
                );
            }
            (Node::Func(Func::Arg, _), Target::Atan2) => {
                // arg._eval_rewrite_as_atan2
                let (x, y) = self.as_real_imag_pub(&sympy_args(e)[0])?;
                return Ok(Some(self.func_(Func::Atan2, vec![y, x])));
            }
            (
                _,
                Target::Gamma { .. }
                | Target::Factorial
                | Target::Binomial
                | Target::RisingFactorial
                | Target::FallingFactorial,
            ) => return Ok(None),
            (Node::Func(_, _), Target::Piecewise) => {
                let Node::Func(f, _) = e.node() else {
                    unreachable!()
                };
                return self.piecewise_rule(*f, args);
            }
            (Node::Func(Func::Atan2, _), _) => return rules::rewrite_subject(self, e, args, t),
            (Node::Func(Func::Exp, _), _) => return self.exp_rule(&args[0], t),
            (Node::Func(_, _), _) => {}
            _ => return Ok(None),
        }
        rules::rewrite_subject(self, e, args, t)
    }

    /// The rules of `Pow`: `_eval_rewrite_as_exp`, and for the base `E`
    /// `_eval_rewrite_as_sin`, `_cos`, `_tanh` and `_sqrt`.
    fn pow_rule(&self, e: &Expr, args: &[Expr], t: Target) -> Result<Option<Expr>> {
        let i = self.imaginary_unit();
        let (base, expo) = (&args[0], &args[1]);
        let self_base_e = matches!(sympy_args(e)[0].node(), Node::Special(Special::E));
        let self_exp = &sympy_args(e)[1];
        Ok(Some(match t {
            Target::Exp => {
                if crate::assume::ask(base, crate::assume::Fact::Zero) == Some(true)
                    || has_exp(base)
                    || has_exp(expo)
                {
                    return Ok(Some(self.pow_(base, expo)));
                }
                let evaluate = has_symbol(expo);
                if has_symbol(base) {
                    let arg = self.rw_mul(&self.rw_func(Func::Log, base), expo);
                    return Ok(Some(if evaluate {
                        self.rw_func(Func::Exp, &arg)
                    } else if crate::parameters::exp_is_pow() {
                        self.raw_pow(&self.special(Special::E), &arg)
                    } else {
                        self.rw_func_raw(Func::Exp, &arg)
                    }));
                }
                let l = self.rw_add(
                    &self.rw_func(Func::Log, &self.rw_func(Func::Abs, base)),
                    &self.rw_mul(&i, &self.rw_func(Func::Arg, base)),
                );
                self.rw_func(Func::Exp, &self.rw_mul(&l, expo))
            }
            Target::Sin if self_base_e => {
                let ix = self.rw_mul(&i, self_exp);
                self.sub_(
                    &self.rw_func(Func::Sin, &self.rw_add(&ix, &self.rw_pi_half())),
                    &self.rw_mul(&i, &self.rw_func(Func::Sin, &ix)),
                )
            }
            Target::Cos if self_base_e => {
                let ix = self.rw_mul(&i, self_exp);
                self.rw_add(
                    &self.rw_func(Func::Cos, &ix),
                    &self.rw_mul(
                        &i,
                        &self.rw_func(Func::Cos, &self.rw_add(&ix, &self.rw_pi_half())),
                    ),
                )
            }
            Target::Tanh if self_base_e => {
                let th = self.rw_func(Func::Tanh, &self.div_(self_exp, &self.int(2)));
                self.div_(&self.rw_add(&self.one(), &th), &self.sub_(&self.one(), &th))
            }
            Target::Sqrt if matches!(base.node(), Node::Special(Special::E)) => {
                return Ok(self.exp_as_sqrt(expo));
            }
            _ => return Ok(None),
        }))
    }

    /// `exp._eval_rewrite_as_sqrt` (and `Pow`'s): `cos(pi*c) + I*sin(pi*c)`
    /// for `arg = c*pi*I` when both evaluate.
    fn exp_as_sqrt(&self, arg: &Expr) -> Option<Expr> {
        if !matches!(arg.node(), Node::Mul(_)) {
            return None;
        }
        let pi = self.special(Special::Pi);
        let coeff = self.expr_coeff(arg, &self.rw_mul(&pi, &self.imaginary_unit()));
        if coeff.is_zero() || !crate::assume::is_number(&coeff) {
            return None;
        }
        let pc = self.rw_mul(&pi, &coeff);
        let (cosine, sine) = (self.rw_func(Func::Cos, &pc), self.rw_func(Func::Sin, &pc));
        if matches!(cosine.node(), Node::Func(Func::Cos, _))
            || matches!(sine.node(), Node::Func(Func::Sin, _))
        {
            return None;
        }
        Some(self.rw_add(&cosine, &self.rw_mul(&self.imaginary_unit(), &sine)))
    }

    /// The rules of `exp`.
    fn exp_rule(&self, x: &Expr, t: Target) -> Result<Option<Expr>> {
        let i = self.imaginary_unit();
        let ia = self.rw_mul(&i, x);
        Ok(Some(match t {
            Target::Sin => self.sub_(
                &self.rw_func(Func::Sin, &self.rw_add(&ia, &self.rw_pi_half())),
                &self.rw_mul(&i, &self.rw_func(Func::Sin, &ia)),
            ),
            Target::Cos => self.rw_add(
                &self.rw_func(Func::Cos, &ia),
                &self.rw_mul(
                    &i,
                    &self.rw_func(Func::Cos, &self.rw_add(&ia, &self.rw_pi_half())),
                ),
            ),
            Target::Tanh => {
                let th = self.rw_func(Func::Tanh, &self.div_(x, &self.int(2)));
                self.div_(&self.rw_add(&self.one(), &th), &self.sub_(&self.one(), &th))
            }
            Target::Sqrt => return Ok(self.exp_as_sqrt(x)),
            Target::Pow => {
                if !matches!(x.node(), Node::Mul(_)) {
                    return Ok(None);
                }
                let Some(l) = sympy_args(x).into_iter().find(|a| log_arg(a).is_some()) else {
                    return Ok(None);
                };
                let c = self.expr_coeff(x, &l);
                self.pow_(log_arg(&l).expect("log"), &c)
            }
            _ => return Ok(None),
        }))
    }

    /// The `_eval_rewrite_as_Abs`, `_sign`, `_Heaviside` and `_conjugate`
    /// rules (`complexes.py`, `miscellaneous.py`, `delta_functions.py`).
    fn complexes_rule(&self, e: &Expr, f: Func, args: &[Expr], t: Target) -> Result<Option<Expr>> {
        use crate::assume::{Fact, ask};
        let a = &args[0];
        let real = || ask(a, Fact::ExtendedReal) == Some(true);
        let zero = self.zero();
        let tt = self.boolean(true);
        let heaviside = |x: &Expr| self.func_(Func::Heaviside, vec![x.clone(), self.rw_half()]);
        Ok(Some(match (f, t) {
            (Func::Sign, Target::Abs) => {
                let eq = self.relational(Compound::Equality, a, &zero)?;
                let q = self.div_(a, &self.rw_func(Func::Abs, a));
                self.rw_piecewise(vec![(zero, eq), (q, tt)], true)?
            }
            (Func::Min | Func::Max, Target::Abs) => {
                // MinMaxBase._eval_rewrite_as_Abs
                let rest = self.func_(f, args[1..].to_vec());
                let s = self.div_(&self.rw_add(&args[0], &rest), &self.int(2));
                let d = self.div_(
                    &self.rw_func(Func::Abs, &self.sub_(&args[0], &rest)),
                    &self.int(2),
                );
                let r = if f == Func::Max {
                    self.rw_add(&s, &d)
                } else {
                    self.sub_(&s, &d)
                };
                return self.rewrite_(&r, Target::Abs).map(Some);
            }
            (Func::Sign, Target::Heaviside) => {
                if !real() {
                    return Ok(None);
                }
                self.sub_(&self.rw_mul(&heaviside(a), &self.int(2)), &self.one())
            }
            (Func::Abs, Target::Heaviside) => {
                if !real() {
                    return Ok(None);
                }
                let d = self.sub_(&heaviside(a), &heaviside(&self.neg_(a)));
                self.rw_mul(a, &d)
            }
            (Func::Abs, Target::Sign) => self.div_(a, &self.rw_func(Func::Sign, a)),
            (Func::Abs, Target::Conjugate) => {
                self.rw_sqrt(&self.rw_mul(a, &self.rw_func(Func::Conjugate, a)))
            }
            (Func::Max | Func::Min, Target::Heaviside) => {
                // Add(*[j*Mul(*[Heaviside(j - i) for i in args if i != j])
                //     for j in args]), with i - j for Min
                let mut terms = Vec::new();
                for j in args {
                    let hs: Vec<Expr> = args
                        .iter()
                        .filter(|i| *i != j)
                        .map(|i| {
                            heaviside(&if f == Func::Max {
                                self.sub_(j, i)
                            } else {
                                self.sub_(i, j)
                            })
                        })
                        .collect();
                    terms.push(self.rw_mul(j, &self.mul_(hs)));
                }
                self.add_(terms)
            }
            _ => {
                let _ = e;
                return Ok(None);
            }
        }))
    }

    /// `Xor._eval_rewrite_as_Or` and `_eval_rewrite_as_And`, on
    /// `self.args`.
    fn xor_rule(&self, a: &[Expr], or: bool) -> Result<Expr> {
        let n = a.len();
        let mut terms = Vec::new();
        for m in 0..(1u64 << n) {
            // ibin(m, n): the bits of m, most significant first
            let bits: Vec<bool> = (0..n).rev().map(|k| (m >> k) & 1 == 1).collect();
            let ones = bits.iter().filter(|b| **b).count();
            if (ones % 2 == 1) != or {
                continue;
            }
            let lits = bits
                .iter()
                .zip(a)
                .map(|(b, v)| if *b == or { Ok(v.clone()) } else { self.not(v) })
                .collect::<Result<Vec<_>>>()?;
            // SOP terms are And(...), POS terms Or(...)
            terms.push(self.and_or(or, lits)?);
        }
        self.and_or(!or, terms)
    }
}
