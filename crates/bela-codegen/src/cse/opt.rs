//! `opt_cse`: substitutions that expose more common subexpressions.

use bela_core::hash::{ExprMap, ExprSet};
use bela_core::order::{args_cnc, sympy_args};
use bela_core::recursion::nested;
use bela_core::{Compound, Context, Expr, Node, Result};
use bela_matrices::MatClass;
use bela_matrices::expressions::class;
use bela_matrices::is_matrix;
use indexmap::IndexSet;

use super::matching::match_common_args;
use super::{is_atom, is_order, iterable_items};

/// The class an [`Uneval`] is rebuilt with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnevalFunc {
    Add,
    Mul,
    Pow,
}

/// SymPy's `Unevaluated(func, args)`: a sum, product or power kept as its
/// class and arguments until `tree_cse` rebuilds it. Each one is distinct
/// (Python compares them by identity), so they are numbered.
#[derive(Clone, Debug)]
pub struct Uneval {
    pub func: UnevalFunc,
    pub args: Vec<Val>,
}

/// An expression, or the [`Uneval`] with that number.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Val {
    E(Expr),
    U(usize),
}

/// The result of [`opt_cse`]: the substitutions (`opt_subs`) and the
/// unevaluated expressions they refer to.
#[derive(Clone, Debug, Default)]
pub struct Opt {
    pub subs: ExprMap<Val>,
    pub unevals: Vec<Uneval>,
}

impl Opt {
    pub(crate) fn uneval(&mut self, func: UnevalFunc, args: Vec<Val>) -> usize {
        self.unevals.push(Uneval { func, args });
        self.unevals.len() - 1
    }

    /// The arguments of `v` (`v.args`).
    pub(crate) fn args(&self, v: &Val) -> Vec<Val> {
        match v {
            Val::E(e) => args_of(e).into_iter().map(Val::E).collect(),
            Val::U(u) => self.unevals[*u].args.clone(),
        }
    }

    /// `v.func(*args)`, evaluated.
    pub(crate) fn build(&self, ctx: &Context, v: &Val, args: Vec<Expr>) -> Result<Expr> {
        match v {
            Val::E(e) => ctx.rebuild(e.node(), args),
            Val::U(u) => match self.unevals[*u].func {
                UnevalFunc::Add => ctx.add(args),
                UnevalFunc::Mul => ctx.mul(args),
                UnevalFunc::Pow => ctx.pow(&args[0], &args[1]),
            },
        }
    }
}

/// `e.args` in SymPy's order for sums and products, the node's own
/// arguments otherwise (as `e.func(*args)` takes them).
pub(crate) fn args_of(e: &Expr) -> Vec<Expr> {
    match e.node() {
        Node::Add(_) | Node::Mul(_) => sympy_args(e),
        _ => e.args().to_vec(),
    }
}

pub(crate) fn is_mul(e: &Expr) -> bool {
    matches!(e.node(), Node::Mul(_)) || class(e) == Some(MatClass::MatMul)
}

pub(crate) fn is_add(e: &Expr) -> bool {
    matches!(e.node(), Node::Add(_)) || class(e) == Some(MatClass::MatAdd)
}

/// `e.args_cnc()` (`split_1=True`) for a `Mul` or a `MatMul`.
pub(crate) fn mul_args_cnc(ctx: &Context, e: &Expr) -> Result<(Vec<Expr>, Vec<Expr>)> {
    if class(e) == Some(MatClass::MatMul) {
        // `MatMul.args_cnc`: the commutative arguments and the rest.
        let (c, nc) = e
            .args()
            .iter()
            .cloned()
            .partition(bela_core::assume::commutes);
        return Ok((c, nc));
    }
    let (mut c, nc) = args_cnc(e);
    if let Some(first) = c.first() {
        if let Node::Number(n) = first.node() {
            let minus_one = ctx.integer(-1);
            if n.is_negative() && *first != minus_one {
                let pos = ctx.neg(first)?;
                c.splice(0..1, [minus_one, pos]);
            }
        }
    }
    Ok((c, nc))
}

struct Finder<'a> {
    ctx: &'a Context,
    opt: Opt,
    adds: IndexSet<Expr>,
    muls: IndexSet<Expr>,
    seen: ExprSet,
    collapsible: IndexSet<Expr>,
}

impl Finder<'_> {
    fn find(&mut self, e: &Expr) -> Result<()> {
        if is_atom(e) || is_order(e) {
            return Ok(());
        }
        if let Some(items) = iterable_items(e) {
            for i in &items {
                nested(|| self.find(i))??;
            }
            return Ok(());
        }
        if !self.seen.insert(e.clone()) {
            return Ok(());
        }
        for a in args_of(e) {
            nested(|| self.find(&a))??;
        }
        let ctx = self.ctx;
        let mut expr = e.clone();
        if !is_matrix(e) && ctx.has_minus_sign(e)? {
            let neg = if matches!(e.node(), Node::Add(_)) {
                let terms = sympy_args(e)
                    .iter()
                    .map(|t| ctx.neg(t))
                    .collect::<Result<Vec<_>>>()?;
                ctx.add(terms)?
            } else {
                ctx.neg(e)?
            };
            if !is_atom(&neg) {
                let u = self.opt.uneval(
                    UnevalFunc::Mul,
                    vec![Val::E(ctx.integer(-1)), Val::E(neg.clone())],
                );
                self.opt.subs.insert(e.clone(), Val::U(u));
                self.seen.insert(neg.clone());
                expr = neg;
            }
        }
        let single = expr.args().len() == 1;
        if is_mul(&expr) {
            if single {
                self.collapsible.insert(expr);
            } else {
                self.muls.insert(expr);
            }
        } else if is_add(&expr) {
            if single {
                self.collapsible.insert(expr);
            } else {
                self.adds.insert(expr);
            }
        } else if class(&expr) == Some(MatClass::Inverse) {
            // `Inverse` is not treated as a `MatPow`.
        } else if matches!(expr.node(), Node::Pow(_)) || class(&expr) == Some(MatClass::MatPow) {
            let (base, exp) = (&expr.args()[0], &expr.args()[1]);
            if ctx.has_minus_sign(exp)? {
                let p = ctx.pow(base, &ctx.neg(exp)?)?;
                let u = self
                    .opt
                    .uneval(UnevalFunc::Pow, vec![Val::E(p), Val::E(ctx.integer(-1))]);
                self.opt.subs.insert(expr, Val::U(u));
            }
        }
        Ok(())
    }

    /// `opt_subs[e] = opt_subs.get(e.args[0], e.args[0])` for the
    /// single-argument sums and products, inner ones first.
    fn collapse(&mut self) {
        let mut done = ExprSet::default();
        let all: Vec<Expr> = self.collapsible.iter().cloned().collect();
        for e in all {
            let mut chain = vec![e];
            loop {
                let inner = chain.last().expect("nonempty").args()[0].clone();
                if !self.collapsible.contains(&inner) || done.contains(&inner) {
                    break;
                }
                if chain.contains(&inner) {
                    break;
                }
                chain.push(inner);
            }
            for e in chain.into_iter().rev() {
                if !done.insert(e.clone()) {
                    continue;
                }
                let inner = e.args()[0].clone();
                let v = self.opt.subs.get(&inner).cloned().unwrap_or(Val::E(inner));
                self.opt.subs.insert(e, v);
            }
        }
    }
}

/// SymPy's `opt_cse(exprs)`: substitutions for negated sums and products,
/// powers with negative exponents, the commutative part of products and
/// argument subsets shared by sums or products.
pub fn opt_cse(exprs: &[Expr]) -> Result<Opt> {
    let Some(first) = exprs.first() else {
        return Ok(Opt::default());
    };
    let ctx = first.context();
    let mut f = Finder {
        ctx: &ctx,
        opt: Opt::default(),
        adds: IndexSet::new(),
        muls: IndexSet::new(),
        seen: ExprSet::default(),
        collapsible: IndexSet::new(),
    };
    for e in exprs {
        f.find(e)?;
    }
    f.collapse();
    let Finder {
        mut opt,
        adds,
        muls,
        ..
    } = f;
    // Split the products into their commutative and noncommutative parts.
    let mut commutative_muls: IndexSet<Expr> = IndexSet::new();
    for m in &muls {
        let (c, nc) = mul_args_cnc(&ctx, m)?;
        if c.is_empty() {
            continue;
        }
        let c_mul = ctx.mul(c.iter().cloned())?;
        if !nc.is_empty() {
            let new_obj = if c_mul.is_one() {
                ctx.rebuild(m.node(), nc)?
            } else if class(m) == Some(MatClass::MatMul) {
                let mut args = vec![c_mul.clone()];
                args.extend(nc);
                bela_matrices::expressions::new::construct(
                    &ctx,
                    MatClass::MatMul,
                    args,
                    bela_matrices::expressions::new::Options {
                        evaluate: false,
                        check: true,
                    },
                )?
            } else {
                let inner = ctx.mul(nc)?;
                ctx.mul_unevaluated(vec![c_mul.clone(), inner])?
            };
            opt.subs.insert(m.clone(), Val::E(new_obj));
        }
        // Evaluation can leave something else than a product, such as `x**2`
        // for `x*x`, whose arguments aren't factors.
        if c.len() > 1 && matches!(c_mul.node(), Node::Mul(_)) {
            commutative_muls.insert(c_mul);
        }
    }
    let adds: Vec<Expr> = adds.into_iter().collect();
    let muls: Vec<Expr> = commutative_muls.into_iter().collect();
    match_common_args(UnevalFunc::Add, &adds, &mut opt);
    match_common_args(UnevalFunc::Mul, &muls, &mut opt);
    Ok(opt)
}

/// Whether `e` is a `ComplexRootOf`, which `tree_cse` leaves alone.
pub(crate) fn is_rootof(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::CRootOf, _))
}
