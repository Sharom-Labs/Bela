//! `count_ops` from `sympy/core/function.py`: the number of operations in
//! an expression, with SymPy's conventions (subtraction and negation,
//! division, `exp`, one `MUL` per extra factor, ...).

use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::number::Number;
use crate::order::sympy_args;
use crate::per_node::PerNode;
use num_bigint::BigInt;
use num_traits::{ToPrimitive, Zero};

/// One node's operations: `(name, count)` terms.
type Ops = Vec<(String, i64)>;

/// The visual form: `(name, count)` terms, `ops = Add(*ops)`. A shared
/// expression of a few hundred nodes can have more operations than an `i64`.
type Total = Vec<(String, BigInt)>;

fn add_to(total: &mut Total, name: &str, n: BigInt) {
    match total.iter_mut().find(|(k, _)| k == name) {
        Some(e) => e.1 += n,
        None => total.push((name.to_string(), n)),
    }
}

/// The sum of the operations that `step` finds in the tree walk from `root`:
/// it adds a node's operations and the expressions to walk on to, which both
/// depend only on the node. Each distinct node is visited once, and counts as
/// often as the walk would reach it.
fn tally(root: &Expr, total: &mut Total, step: impl Fn(Expr, &mut Ops, &mut Vec<Expr>)) {
    if let Some(ops) = tally_small(root, &step) {
        for (name, n) in ops {
            add_to(total, &name, n.into());
        }
        return;
    }
    struct Visited {
        ops: Ops,
        kids: Vec<usize>,
        /// How often it is reached.
        times: BigInt,
    }
    struct Frame {
        node: Expr,
        ops: Ops,
        kids: Vec<Expr>,
        done: Vec<usize>,
    }
    let open = |node: Expr| {
        let (mut ops, mut kids) = (vec![], vec![]);
        step(node.clone(), &mut ops, &mut kids);
        let done = Vec::with_capacity(kids.len());
        Frame {
            node,
            ops,
            kids,
            done,
        }
    };
    let mut index: ExprMap<usize> = ExprMap::default();
    let mut visited: Vec<Visited> = vec![];
    let mut stack = vec![open(root.clone())];
    while let Some(top) = stack.last_mut() {
        if let Some(kid) = top.kids.last() {
            match index.get(kid) {
                Some(&i) => {
                    top.done.push(i);
                    top.kids.pop();
                }
                None => {
                    let frame = open(kid.clone());
                    stack.push(frame);
                }
            }
            continue;
        }
        let Frame {
            node, ops, done, ..
        } = stack.pop().expect("a frame");
        index.insert(node, visited.len());
        visited.push(Visited {
            ops,
            kids: done,
            times: BigInt::zero(),
        });
    }
    // Every node comes after its kids.
    if let Some(root) = visited.last_mut() {
        root.times = BigInt::from(1);
    }
    while let Some(v) = visited.pop() {
        for (name, n) in v.ops {
            add_to(total, &name, &v.times * n);
        }
        for kid in v.kids {
            visited[kid].times += &v.times;
        }
    }
}

/// [`tally`] of a walk that reaches few nodes, one by one.
fn tally_small(root: &Expr, step: &impl Fn(Expr, &mut Ops, &mut Vec<Expr>)) -> Option<Ops> {
    let mut ops = vec![];
    let mut stack = vec![root.clone()];
    for _ in 0..64 {
        let Some(node) = stack.pop() else {
            return Some(ops);
        };
        step(node, &mut ops, &mut stack);
    }
    None
}

fn push(ops: &mut Ops, name: &str, n: i64) {
    match ops.iter_mut().find(|(k, _)| k == name) {
        Some(e) => e.1 += n,
        None => ops.push((name.to_string(), n)),
    }
}

impl Context {
    /// `_coeff_isneg(a)`: a product or number with a negative number in
    /// front.
    pub fn coeff_isneg(&self, a: &Expr) -> bool {
        let first = match a.node() {
            _ if matches!(a.node(), Node::Mul(_)) || crate::ext::operations::is_mul(a) => {
                sympy_args(a)[0].clone()
            }
            _ => a.clone(),
        };
        match first.node() {
            Node::Number(n) => n.is_negative(),
            Node::Special(Special::NegativeInfinity) => true,
            _ => false,
        }
    }

    /// `count_ops(expr)`.
    pub fn count_ops(&self, e: &Expr) -> i64 {
        if Self::is_expr_node(e) {
            return self.count_expr_total(e);
        }
        let total: BigInt = self.count_ops_visual(e).into_iter().map(|(_, n)| n).sum();
        total.to_i64().unwrap_or(i64::MAX)
    }

    /// The sum of the operations [`Self::count_expr_step`]'s walk finds
    /// from `e`. SymPy walks the tree, visiting a repeated subexpression at
    /// each occurrence; a node's operations and what it walks on to depend
    /// only on the node, so each distinct node's total is found once and
    /// reused, with the same sum (at most `i64::MAX`).
    fn count_expr_total(&self, e: &Expr) -> i64 {
        struct Frame {
            node: Expr,
            kids: Vec<Expr>,
            total: i64,
        }
        let mut memo: PerNode<i64> = PerNode::default();
        let mut ops: Ops = vec![];
        let open = |a: Expr, ops: &mut Ops| {
            ops.clear();
            let mut kids = vec![];
            self.count_expr_step(a.clone(), ops, &mut kids);
            Frame {
                node: a,
                kids,
                total: ops.iter().map(|(_, n)| *n).sum(),
            }
        };
        let mut stack = vec![open(e.clone(), &mut ops)];
        loop {
            let top = stack.last_mut().expect("a frame");
            if let Some(k) = top.kids.pop() {
                match memo.get(&k) {
                    Some(t) => top.total = top.total.saturating_add(t),
                    None => {
                        let frame = open(k, &mut ops);
                        stack.push(frame);
                    }
                }
                continue;
            }
            let done = stack.pop().expect("a frame");
            memo.keep(&done.node, &done.total);
            match stack.last_mut() {
                Some(parent) => parent.total = parent.total.saturating_add(done.total),
                None => return done.total,
            }
        }
    }

    /// `count_ops(expr, visual=True)` as `(OP, count)` terms (zero counts
    /// left out).
    pub fn count_ops_visual(&self, e: &Expr) -> Vec<(String, BigInt)> {
        let mut ops: Total = vec![];
        self.count_into(e, &mut ops);
        ops.retain(|(_, n)| !n.is_zero());
        ops
    }

    pub fn is_expr_node(e: &Expr) -> bool {
        match e.node() {
            Node::Compound(k, _) => {
                !k.is_boolean()
                    && !k.is_set()
                    && !matches!(
                        k,
                        Compound::Tuple | Compound::TupleArg | Compound::ExprCondPair
                    )
                    && !matches!(k, Compound::Ext(h) if h.has(crate::ext::flags::BASIC))
                    && (!k.is_vector() || k.is_vector_expr())
            }
            Node::Opaque(c, _) => c.is_expr(),
            Node::Special(s) => !s.is_boolean(),
            _ => true,
        }
    }

    /// One node of `count_ops`'s walk over an expression: its operations
    /// go to `ops`, the expressions still to count to `args`. Both depend
    /// only on the node.
    fn count_expr_step(&self, mut a: Expr, ops: &mut Ops, args: &mut Vec<Expr>) {
        match a.node() {
            Node::Number(Number::Integer(_) | Number::Rational(_)) => {
                if !a.is_one() {
                    let n = a.as_number().unwrap();
                    if n.is_negative() {
                        push(ops, "NEG", 1);
                    }
                    if let Number::Rational(_) = n {
                        push(ops, "DIV", 1);
                    }
                    return;
                }
            }
            Node::Mul(_) => {
                if self.coeff_isneg(&a) {
                    push(ops, "NEG", 1);
                    let margs = sympy_args(&a);
                    a = if margs[0].as_number() == Some(&Number::int(-1)) {
                        // `a.as_two_terms()[1]`
                        self.mul_(margs[1..].to_vec())
                    } else {
                        self.neg_(&a)
                    };
                }
                let (n, d) = self.fraction(&a, false);
                if let Some(Number::Integer(ni)) = n.as_number() {
                    push(ops, "DIV", 1);
                    if ni.is_negative() {
                        push(ops, "NEG", 1);
                    }
                    args.push(d);
                    return;
                } else if !d.is_one() {
                    if !matches!(d.as_number(), Some(Number::Integer(_))) {
                        args.push(d);
                    }
                    push(ops, "DIV", 1);
                    args.push(n);
                    return;
                }
            }
            // `a.is_Add or a.is_MatAdd`
            _ if matches!(a.node(), Node::Add(_)) || crate::ext::operations::is_add(&a) => {
                let aargs = sympy_args(&a);
                let mut negs = 0;
                for (i, ai) in aargs.iter().enumerate() {
                    if self.coeff_isneg(ai) {
                        negs += 1;
                        let neg = if crate::matrix_node::is_matrix(ai) {
                            crate::ext::operations::of(ai)
                                .and_then(|f| f.negate(self, ai))
                                .unwrap_or_else(|| Ok(self.neg_(ai)))
                                .unwrap_or_else(|_| self.neg_(ai))
                        } else {
                            self.neg_(ai)
                        };
                        args.push(neg);
                        if i > 0 {
                            push(ops, "SUB", 1);
                        }
                    } else {
                        args.push(ai.clone());
                        if i > 0 {
                            push(ops, "ADD", 1);
                        }
                    }
                }
                if negs == aargs.len() {
                    push(ops, "NEG", 1);
                } else if self.coeff_isneg(&aargs[0]) {
                    push(ops, "SUB", 1);
                    push(ops, "ADD", -1);
                }
                return;
            }
            _ => {}
        }
        if let Node::Pow([b, x]) = a.node() {
            if x.as_number() == Some(&Number::int(-1)) {
                push(ops, "DIV", 1);
                args.push(b.clone());
                return;
            }
        }
        if matches!(a.node(), Node::Special(Special::E)) {
            push(ops, "EXP", 1);
            return;
        }
        match a.node() {
            Node::Mul(_) => push(ops, "MUL", a.args().len() as i64 - 1),
            // LatticeOp inside an Expr counts one operation for each
            // extra argument (unlike a top-level BooleanFunction).
            Node::Compound(k @ (Compound::And | Compound::Or), xs) => {
                push(ops, &k.name().to_uppercase(), xs.len() as i64 - 1)
            }
            Node::Compound(k, _) if crate::boolean_support::is_boolean_function(&a) => {
                push(ops, &k.name().to_uppercase(), 1)
            }
            Node::Func(f @ (Func::Min | Func::Max), _) => {
                push(ops, &f.name().to_uppercase(), a.args().len() as i64 - 1)
            }
            Node::Pow(_) => push(ops, "POW", 1),
            Node::Func(f, _) => push(ops, &f.name().to_uppercase(), 1),
            Node::Apply(h, _) => {
                if h.is_undefined() {
                    push(ops, &format!("FUNC_{}", h.name().to_uppercase()), 1)
                } else {
                    push(ops, &h.name().to_uppercase(), 1)
                }
            }
            Node::Compound(Compound::Derivative, _) => push(ops, "DERIVATIVE", 1),
            Node::Compound(Compound::Sum, _) => push(ops, "SUM", 1),
            Node::Compound(Compound::Integral | Compound::NonElementaryIntegral, _) => {
                push(ops, "INTEGRAL", 1)
            }
            _ => {}
        }
        if !matches!(a.node(), Node::Symbol(_)) {
            args.extend(sympy_args(&a));
        }
    }

    fn count_into(&self, expr: &Expr, ops: &mut Total) {
        if Self::is_expr_node(expr) {
            tally(expr, ops, |a, ops, args| self.count_expr_step(a, ops, args));
        } else if let Node::Compound(Compound::Ext(h), a) = expr.node()
            && let Some(mode) = crate::ext::family(h.family).count_ops(*h)
        {
            // An iterable (a Point): the operations of its items.
            if mode == crate::ext::CountOps::Items {
                for x in a.iter() {
                    self.count_into(x, ops);
                }
                return;
            }
            // Another entity, a Basic: each node with arguments counts once
            // under its class name.
            tally(expr, ops, |e, ops, args| {
                let sa = sympy_args(&e);
                if !sa.is_empty() {
                    push(ops, &crate::order::class_name(&e).to_uppercase(), 1);
                    args.extend(sa);
                }
            });
        } else if let Node::Compound(k, a) = expr.node()
            && (k.is_relational()
                || k.is_boolean()
                || matches!(
                    k,
                    Compound::Tuple
                        | Compound::TupleArg
                        | Compound::ExprCondPair
                        | Compound::FiniteSet
                ))
        {
            // an iterable: each item
            if matches!(
                k,
                Compound::Tuple | Compound::TupleArg | Compound::ExprCondPair | Compound::FiniteSet
            ) {
                for x in a.iter() {
                    self.count_into(x, ops);
                }
                return;
            }
            // Relational or BooleanFunction: each argument, then its own
            // short name.
            for x in a.iter() {
                self.count_into(x, ops);
            }
            let name = match k {
                Compound::Equality => "EQ",
                Compound::Unequality => "NE",
                Compound::StrictLessThan => "LT",
                Compound::LessThan => "LE",
                Compound::StrictGreaterThan => "GT",
                Compound::GreaterThan => "GE",
                k => return add_to(ops, &k.name().to_uppercase(), BigInt::from(1)),
            };
            add_to(ops, name, BigInt::from(1));
        } else if !matches!(expr.node(), Node::Special(_)) {
            // Any other Basic: each node with arguments counts as its
            // class, a Boolean once per extra argument.
            tally(expr, ops, |a, ops, args| {
                let aargs = sympy_args(&a);
                if aargs.is_empty() {
                    return;
                }
                let name = crate::order::class_name(&a).to_uppercase();
                if super::logic::is_boolean(&a) {
                    push(ops, &name, aargs.len() as i64 - 1);
                } else {
                    push(ops, &name, 1);
                }
                args.extend(aargs);
            });
        }
    }
}

#[cfg(test)]
#[path = "count_ops_tests.rs"]
mod tests;
