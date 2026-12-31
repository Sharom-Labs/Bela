//! An expression compiled once into a flat tape, evaluated at many points:
//! in `f64` (real values; NaN where the expression is undefined or not
//! real) and over boxes in outward-rounded interval arithmetic.

use bela_core::traverse::post_order;
use bela_core::{Compound, Expr, Func, Node, Number, Special};
use bela_core::{Error, Result};

/// A relational test of two operands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cmp {
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

#[derive(Clone, Debug)]
pub(crate) enum Ins {
    Const(f64),
    Var(usize),
    Add(Box<[u32]>),
    Mul(Box<[u32]>),
    PowI(u32, i32),
    /// An integer power too large for `PowI`: the exponent as a float and
    /// whether it is odd (a float above 2^53 no longer shows the parity).
    PowN(u32, f64, bool),
    Pow(u32, u32),
    Func(Func, Box<[u32]>),
    /// `(value, condition)`, read only by `Piecewise`.
    Pair(u32, u32),
    /// The `Pair` instructions of a `Piecewise`, in order.
    Piecewise(Box<[u32]>),
    Cmp(Cmp, u32, u32),
    And(Box<[u32]>),
    Or(Box<[u32]>),
    Not(u32),
}

/// A compiled real-valued (or Boolean, as 1 and 0) expression of `n`
/// variables.
#[derive(Clone, Debug)]
pub struct Tape {
    pub(crate) ins: Vec<Ins>,
    variables: usize,
}

/// The built-in functions [`bela_core::eval::apply`] evaluates in `f64`.
fn has_f64_value(f: Func) -> bool {
    use Func::*;
    f.is_special_fn()
        || (f.is_codegen_fn()
            && matches!(
                f,
                Expm1
                    | Log1p
                    | Exp2
                    | Log2
                    | Fma
                    | Log10
                    | CSqrt
                    | CCbrt
                    | Hypot
                    | Logaddexp
                    | Logaddexp2
                    | Cosm1
                    | Powm1
                    | NpMinimum
                    | NpMaximum
            ))
        || matches!(
            f,
            Sin | Cos
                | Tan
                | Asin
                | Acos
                | Atan
                | Atan2
                | Sinh
                | Cosh
                | Tanh
                | Exp
                | Log
                | Abs
                | Asinh
                | Acosh
                | Atanh
                | Cot
                | Coth
                | Acot
                | Acoth
                | Sec
                | Csc
                | Sech
                | Csch
                | Asec
                | Acsc
                | Asech
                | Acsch
                | Sign
                | Heaviside
                | Max
                | Min
                | Floor
                | Ceiling
                | Frac
                | Mod
                | Factorial
                | Gamma
                | LogGamma
                | Zeta
                | Beta
                | Harmonic
                | Fibonacci
                | Lucas
                | ChebyshevT
                | ChebyshevU
                | Legendre
                | Hermite
                | HermiteProb
                | Laguerre
        )
}

/// An integer-valued exponent (an Integer, or a Float with an integer
/// value), as a float with its parity; `None` for any other number.
fn integral(n: &Number) -> Option<(f64, bool)> {
    let odd = match n {
        Number::Integer(i) => !i.is_even(),
        Number::Float(f) if f.is_integer_valued() => {
            f.mpf().exp.to_i64() == Some(0) && f.mpf().man.bit(0)
        }
        _ => return None,
    };
    Some((n.to_f64(), odd))
}

fn unsupported(what: &str) -> Error {
    Error::Unsupported(format!("plot: cannot evaluate {what} numerically"))
}

impl Tape {
    /// Compile `e` in the variables `vars` (any expressions, matched by
    /// equality). Fails for anything without a numeric value.
    pub fn compile(e: &Expr, vars: &[Expr]) -> Result<Tape> {
        let mut index = bela_core::hash::ExprMap::<u32>::default();
        let mut ins = Vec::new();
        for node in post_order(std::slice::from_ref(e)) {
            let at = |a: &Expr| index[a];
            let args = || node.args().iter().map(at).collect::<Box<[u32]>>();
            let op = if let Some(i) = vars.iter().position(|v| *v == node) {
                Ins::Var(i)
            } else {
                match node.node() {
                    Node::Number(n) => Ins::Const(n.to_f64()),
                    Node::Special(s) => Ins::Const(match s {
                        Special::True => 1.0,
                        Special::False => 0.0,
                        s => s.f64_value().unwrap_or(f64::NAN),
                    }),
                    Node::Symbol(s) => {
                        return Err(Error::InvalidArgument(format!(
                            "plot: the expression has a free symbol {} that is not a plot variable",
                            s.name()
                        )));
                    }
                    Node::Add(_) => Ins::Add(args()),
                    Node::Mul(_) => Ins::Mul(args()),
                    // An integral exponent, exact or a float such as 2.0,
                    // is an integer power: real for a negative base too.
                    Node::Pow([b, x]) => match x.as_number().and_then(integral) {
                        Some((k, _))
                            if (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&k) =>
                        {
                            Ins::PowI(at(b), k as i32)
                        }
                        Some((k, odd)) => Ins::PowN(at(b), k, odd),
                        None => Ins::Pow(at(b), at(x)),
                    },
                    Node::Func(Func::Piecewise, _) => Ins::Piecewise(args()),
                    Node::Func(f, _) if has_f64_value(*f) => Ins::Func(*f, args()),
                    Node::Func(f, _) => return Err(unsupported(f.name())),
                    Node::Compound(k, a) => {
                        let two = || (at(&a[0]), at(&a[1]));
                        match k {
                            Compound::ExprCondPair => {
                                let (v, c) = two();
                                Ins::Pair(v, c)
                            }
                            Compound::StrictLessThan => Ins::Cmp(Cmp::Lt, two().0, two().1),
                            Compound::LessThan => Ins::Cmp(Cmp::Le, two().0, two().1),
                            Compound::StrictGreaterThan => Ins::Cmp(Cmp::Gt, two().0, two().1),
                            Compound::GreaterThan => Ins::Cmp(Cmp::Ge, two().0, two().1),
                            Compound::Equality => Ins::Cmp(Cmp::Eq, two().0, two().1),
                            Compound::Unequality => Ins::Cmp(Cmp::Ne, two().0, two().1),
                            Compound::And => Ins::And(args()),
                            Compound::Or => Ins::Or(args()),
                            Compound::Not => Ins::Not(at(&a[0])),
                            k => return Err(unsupported(k.name())),
                        }
                    }
                    Node::Apply(h, _) => return Err(unsupported(h.name())),
                    Node::Opaque(c, _) => return Err(unsupported(c.name())),
                    _ => return Err(unsupported("this expression")),
                }
            };
            index.insert(node.clone(), ins.len() as u32);
            ins.push(op);
        }
        Ok(Tape {
            ins,
            variables: vars.len(),
        })
    }

    pub fn variables(&self) -> usize {
        self.variables
    }

    /// The value at `x` (one entry per variable): NaN where undefined or
    /// not real, ±inf at an overflow or a pole hit exactly.
    pub fn eval(&self, x: &[f64], regs: &mut Vec<f64>) -> f64 {
        regs.clear();
        for op in &self.ins {
            let r = |i: &u32| regs[*i as usize];
            let v = match op {
                Ins::Const(c) => *c,
                Ins::Var(i) => x[*i],
                Ins::Add(a) => a.iter().map(r).sum(),
                Ins::Mul(a) => a.iter().map(r).product(),
                Ins::PowI(b, k) => {
                    let b = r(b);
                    if b == 0.0 && *k < 0 {
                        f64::INFINITY
                    } else {
                        b.powi(*k)
                    }
                }
                Ins::PowN(b, k, odd) => {
                    let b = r(b);
                    let p = b.abs().powf(*k);
                    if b == 0.0 && *k < 0.0 {
                        f64::INFINITY
                    } else if *odd && b < 0.0 {
                        -p
                    } else {
                        p
                    }
                }
                Ins::Pow(b, e) => {
                    let (b, e) = (r(b), r(e));
                    if b == 0.0 && e < 0.0 {
                        f64::INFINITY
                    } else {
                        b.powf(e)
                    }
                }
                Ins::Func(f, a) => {
                    let a: Vec<f64> = a.iter().map(r).collect();
                    if a.iter().any(|v| v.is_nan()) {
                        f64::NAN
                    } else {
                        bela_core::eval::apply(*f, &a)
                    }
                }
                Ins::Pair(..) => f64::NAN,
                Ins::Piecewise(pairs) => {
                    let mut out = f64::NAN;
                    for p in pairs.iter() {
                        let Ins::Pair(v, c) = &self.ins[*p as usize] else {
                            break;
                        };
                        let c = r(c);
                        if c.is_nan() {
                            break;
                        }
                        if c != 0.0 {
                            out = r(v);
                            break;
                        }
                    }
                    out
                }
                Ins::Cmp(k, a, b) => {
                    let (a, b) = (r(a), r(b));
                    if a.is_nan() || b.is_nan() {
                        f64::NAN
                    } else {
                        let t = match k {
                            Cmp::Lt => a < b,
                            Cmp::Le => a <= b,
                            Cmp::Gt => a > b,
                            Cmp::Ge => a >= b,
                            Cmp::Eq => a == b,
                            Cmp::Ne => a != b,
                        };
                        f64::from(u8::from(t))
                    }
                }
                Ins::And(a) => logic(a.iter().map(r), true),
                Ins::Or(a) => logic(a.iter().map(r), false),
                Ins::Not(a) => {
                    let a = r(a);
                    if a.is_nan() {
                        a
                    } else {
                        f64::from(u8::from(a == 0.0))
                    }
                }
            };
            regs.push(v);
        }
        regs.last().copied().unwrap_or(f64::NAN)
    }
}

/// And (`all`) or Or over 1/0/NaN truth values.
fn logic(values: impl Iterator<Item = f64>, all: bool) -> f64 {
    let mut unknown = false;
    for v in values {
        if v.is_nan() {
            unknown = true;
        } else if (v != 0.0) != all {
            return f64::from(u8::from(!all));
        }
    }
    if unknown {
        f64::NAN
    } else {
        f64::from(u8::from(all))
    }
}

/// The value of a constant expression, or None.
pub fn constant(e: &Expr) -> Option<f64> {
    let tape = Tape::compile(e, &[]).ok()?;
    let v = tape.eval(&[], &mut Vec::new());
    v.is_finite().then_some(v)
}
