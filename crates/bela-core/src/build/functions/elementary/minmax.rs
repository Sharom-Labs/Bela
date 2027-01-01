//! `Min` and `Max` (`MinMaxBase` in sympy/functions/elementary/
//! miscellaneous.py): argument filtering, collapsing of nested and numeric
//! arguments, local zeros, and the derivatives.

use super::func::raise_eval;
use crate::assume::{facts, is_number};
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::opaque::RichCmp;

fn is_max(f: Func) -> bool {
    f == Func::Max
}

fn other(f: Func) -> Func {
    if is_max(f) { Func::Min } else { Func::Max }
}

impl Context {
    /// `cls.zero` and `cls.identity`.
    fn mm_zero(&self, f: Func) -> Expr {
        self.special(if is_max(f) {
            Special::Infinity
        } else {
            Special::NegativeInfinity
        })
    }

    fn mm_identity(&self, f: Func) -> Expr {
        self.special(if is_max(f) {
            Special::NegativeInfinity
        } else {
            Special::Infinity
        })
    }

    /// `cls(*args, evaluate=False)`: the distinct arguments in `ordered`
    /// order, the identity for none, the argument itself for one.
    pub(crate) fn minmax_raw(&self, f: Func, args: Vec<Expr>) -> Expr {
        let mut uniq: Vec<Expr> = vec![];
        for a in args {
            if !uniq.contains(&a) {
                uniq.push(a);
            }
        }
        match uniq.len() {
            0 => self.mm_identity(f),
            1 => uniq.pop().unwrap(),
            _ => {
                crate::order::ordered(&mut uniq);
                self.intern(Node::Func(f, uniq.into()))
            }
        }
    }

    /// `MinMaxBase.__new__(cls, *args)` with evaluation.
    pub(crate) fn eval_minmax(&self, f: Func, args: &[Expr]) -> Option<Expr> {
        // _new_args_filter
        let (zero, identity) = (self.mm_zero(f), self.mm_identity(f));
        let mut filtered: Vec<Expr> = vec![];
        let push = |v: Expr, filtered: &mut Vec<Expr>| {
            if !filtered.contains(&v) {
                filtered.push(v);
            }
        };
        let pending = || super::deferred_error_pending() || super::func::eval_error_pending();
        let was_pending = pending();
        for a in args {
            // MinMaxBase checks Expr membership before asking assumptions.
            // Besides arrays, nested sets and geometry points can reach this
            // through Set._infimum_key, which catches the resulting ValueError.
            let invalid = !super::logic::is_expr(a)
                || facts(a).extended_real() == Some(false)
                || (is_number(a) && !super::compare::is_comparable(a));
            if !was_pending && pending() {
                // The query raised (an mpmath error in a numerical sign
                // probe, say): SymPy stops there, before its ValueError.
                return Some(self.intern(Node::Func(f, args.to_vec().into())));
            }
            if invalid
                || matches!(a.node(), Node::Compound(k, _) if k.is_boolean())
                || matches!(a.node(), Node::Special(s) if s.is_boolean())
            {
                let e = crate::Error::InvalidArgument(format!(
                    "The argument '{}' is not comparable.",
                    crate::display::to_str(a)
                ));
                // Reported by `Context::func` and `subs`.
                raise_eval(e);
                return Some(self.intern(Node::Func(f, args.to_vec().into())));
            }
            if *a == zero {
                return Some(zero);
            } else if *a == identity {
                continue;
            } else if let Node::Func(g, inner) = a.node()
                && *g == f
            {
                for i in inner.iter() {
                    push(i.clone(), &mut filtered);
                }
            } else {
                push(a.clone(), &mut filtered);
            }
        }
        // MinMaxBase first materializes a frozenset. Equal-valued Floats
        // with different precisions are distinct keys with identical numeric
        // hashes: their table order decides which tied argument survives.
        if filtered.iter().all(|a| a.as_number().is_some()) {
            filtered = crate::python_hash::py_set_order_by(filtered, |a| {
                crate::python_hash::numeric_hash(a.as_number().expect("numeric filter"))
            });
        }
        let collapsed = self.collapse_arguments(f, filtered);
        let zeros = self.find_localzeros(f, collapsed);
        Some(self.minmax_raw(f, zeros))
    }

    /// `e` and the functions `f` inside of it, reached through `f` only: a
    /// number in one of those bounds an `f` of `e`. SymPy takes the numbers
    /// behind the other function too, but the 3 in `Max(x, Min(3, y))` is no
    /// bound of that `Max`.
    fn walk_minmax(f: Func, e: &Expr, out: &mut Vec<Expr>) {
        if let Node::Func(g, args) = e.node()
            && *g == f
        {
            out.push(e.clone());
            for a in args.iter() {
                Self::walk_minmax(f, a, out);
            }
        }
    }

    /// `MinMaxBase._collapse_arguments(args)`.
    fn collapse_arguments(&self, f: Func, args: Vec<Expr>) -> Vec<Expr> {
        if args.is_empty() {
            return args;
        }
        let mut args = args;
        crate::order::ordered(&mut args);
        let mut oth = other(f);
        if is_number(&args[0]) {
            let (mut mins, mut maxs) = (vec![], vec![]);
            for i in &args {
                let mut w = vec![];
                Self::walk_minmax(f, i, &mut w);
                for v in w {
                    if super::compare::is_comparable(&v.args()[0]) {
                        if matches!(v.node(), Node::Func(Func::Max, _)) {
                            maxs.push(v);
                        } else {
                            mins.push(v);
                        }
                    }
                }
            }
            let mut small = self.mm_identity(Func::Min);
            for i in &mins {
                let v = &i.args()[0];
                if is_number(v) && self.py_cmp_true(RichCmp::Lt, v, &small) {
                    small = v.clone();
                }
            }
            let mut big = self.mm_identity(Func::Max);
            for i in &maxs {
                let v = &i.args()[0];
                if is_number(v) && self.py_cmp_true(RichCmp::Gt, v, &big) {
                    big = v.clone();
                }
            }
            for arg in &args {
                if !is_number(arg) {
                    break;
                }
                if is_max(f) {
                    if self.py_cmp_true(RichCmp::Gt, arg, &big) {
                        big = arg.clone();
                    }
                } else if self.py_cmp_true(RichCmp::Lt, arg, &small) {
                    small = arg.clone();
                }
            }
            let mut t = None;
            if !is_max(f) {
                if small != self.mm_identity(Func::Min) {
                    oth = Func::Max;
                    t = Some(small);
                }
            } else if big != self.mm_identity(Func::Max) {
                oth = Func::Min;
                t = Some(big);
            }
            if let Some(t) = t {
                for a in args.iter_mut() {
                    if let Node::Func(g, ga) = a.node()
                        && *g == oth
                    {
                        let a0 = &ga[0];
                        let op = if oth == Func::Max {
                            RichCmp::Gt
                        } else {
                            RichCmp::Lt
                        };
                        if self.py_cmp_true(op, a0, &t) {
                            *a = self.mm_identity(f);
                        }
                    }
                }
            }
        }
        // `do(ai, a)`: remove `a` from nested Min/Max of the other args.
        fn do_(c: &Context, f: Func, ai: &Expr, a: &Expr) -> Expr {
            let Node::Func(g @ (Func::Min | Func::Max), aargs) = ai.node() else {
                return ai.clone();
            };
            if !aargs.contains(a) {
                let new: Vec<Expr> = aargs.iter().map(|i| do_(c, f, i, a)).collect();
                return c.minmax_raw(*g, new);
            }
            if *g == f {
                let new: Vec<Expr> = aargs
                    .iter()
                    .filter(|i| *i != a)
                    .map(|i| do_(c, f, i, a))
                    .collect();
                return c.minmax_raw(*g, new);
            }
            a.clone()
        }
        for i in 0..args.len() {
            let a = args[i].clone();
            for aj in args.iter_mut().skip(i + 1) {
                *aj = do_(self, f, aj, &a);
            }
        }
        if args.len() > 1 {
            args = self.factor_minmax(f, oth, args);
        }
        args
    }

    /// `factor_minmax(args)`: pull the arguments common to all the `other`
    /// arguments out.
    fn factor_minmax(&self, f: Func, oth: Func, args: Vec<Expr>) -> Vec<Expr> {
        let (other_args, mut remaining): (Vec<Expr>, Vec<Expr>) = args
            .into_iter()
            .partition(|a| matches!(a.node(), Node::Func(g, _) if *g == oth));
        if other_args.is_empty() {
            return remaining;
        }
        let sets: Vec<Vec<Expr>> = other_args.iter().map(|a| a.args().to_vec()).collect();
        let common: Vec<Expr> = sets[0]
            .iter()
            .filter(|x| sets.iter().all(|s| s.contains(x)))
            .cloned()
            .collect();
        if common.is_empty() {
            remaining.extend(other_args);
            return remaining;
        }
        let mut new_other = common.clone();
        let diffs: Vec<Vec<Expr>> = sets
            .iter()
            .map(|s| s.iter().filter(|x| !common.contains(x)).cloned().collect())
            .collect();
        if diffs.iter().all(|d| !d.is_empty()) {
            let parts: Vec<Expr> = diffs.into_iter().map(|d| self.minmax_raw(oth, d)).collect();
            new_other.push(self.minmax_raw(f, parts));
        }
        remaining.push(self.minmax_raw(oth, new_other));
        remaining
    }

    /// `MinMaxBase._find_localzeros(values)`.
    fn find_localzeros(&self, f: Func, values: Vec<Expr>) -> Vec<Expr> {
        let mut zeros: Vec<Expr> = vec![];
        for v in values {
            let mut is_new = true;
            for z in zeros.clone() {
                if v == z {
                    is_new = false;
                    continue;
                }
                let con = self.is_connected(&v, &z);
                if let Some(c) = con {
                    is_new = false;
                    if c.is_none() || c == Some(f) {
                        zeros.retain(|w| *w != z);
                        if !zeros.contains(&v) {
                            zeros.push(v.clone());
                        }
                    }
                }
            }
            if is_new && !zeros.contains(&v) {
                zeros.push(v);
            }
        }
        zeros
    }

    /// `MinMaxBase._is_connected(x, y)`: `None` for not connected (False),
    /// `Some(None)` for equal (True), `Some(Some(Max or Min))`.
    fn is_connected(&self, x: &Expr, y: &Expr) -> Option<Option<Func>> {
        let (mut x, mut y) = (x.clone(), y.clone());
        for _ in 0..2 {
            if x == y {
                return Some(None);
            }
            let (mut t, mut fl) = (Func::Max, Func::Min);
            for op in [true, false] {
                for _ in 0..2 {
                    let v = match self.minmax_cmp(op, &x, &y) {
                        Ok(v) => v,
                        // TypeError: a non-real argument
                        Err(()) => return None,
                    };
                    if let Some(b) = v {
                        return Some(Some(if b { t } else { fl }));
                    }
                    std::mem::swap(&mut t, &mut fl);
                    std::mem::swap(&mut x, &mut y);
                }
                std::mem::swap(&mut x, &mut y);
            }
            x = self.factor_terms(&self.sub_(&x, &y), false, false, true);
            y = self.zero();
        }
        None
    }

    /// `(a < b) == True` (or `>`) as `_collapse_arguments` evaluates it,
    /// with Python's operators: a user class may compare by its own.
    fn py_cmp_true(&self, op: RichCmp, a: &Expr, b: &Expr) -> bool {
        match crate::opaque::rich_compare(a, b, op) {
            Some(Ok(v)) => v == Some(true),
            Some(Err(e)) => {
                raise_eval(e);
                false
            }
            None if let (Some(a), Some(b)) = (a.as_number(), b.as_number()) => {
                let order = a.cmp_value(b);
                if op == RichCmp::Lt {
                    order.is_lt()
                } else {
                    order.is_gt()
                }
            }
            None if op == RichCmp::Lt => self.is_lt(a, b) == Some(true),
            None => self.is_gt(a, b) == Some(true),
        }
    }

    /// `x >= y` (`ge`) or `x <= y` as `_is_connected` evaluates it: the
    /// truth value, `None` for a relational, `Err` for a `TypeError`.
    /// `floor`, `ceiling` and `frac` compare by their own `__ge__` and
    /// `__le__`, as do user classes that define them.
    fn minmax_cmp(&self, ge: bool, x: &Expr, y: &Expr) -> std::result::Result<Option<bool>, ()> {
        // A user class with rich comparisons of its own: Python's operator.
        let op = if ge { RichCmp::Ge } else { RichCmp::Le };
        match crate::opaque::rich_compare(x, y, op) {
            Some(Ok(v)) => return Ok(v),
            Some(Err(crate::error::Error::Type(_))) => return Err(()),
            Some(Err(e)) => {
                super::defer_error(e);
                return Ok(None);
            }
            None => {}
        }
        // Compare the represented values, not rounded differences. An exact
        // rational and a nearby binary float need not tie at float precision.
        if let (Some(x), Some(y)) = (x.as_number(), y.as_number()) {
            let order = x.cmp_value(y);
            return Ok(Some(if ge { order.is_ge() } else { order.is_le() }));
        }
        if let Node::Func(Func::Floor | Func::Ceiling | Func::Frac, _) = x.node() {
            let k = if ge {
                crate::expr::Compound::GreaterThan
            } else {
                crate::expr::Compound::LessThan
            };
            let (r, _) = self.round_compare(k, x, y).map_err(|_| ())?;
            return Ok(match r.node() {
                Node::Special(s) if s.is_boolean() => Some(r == self.boolean(true)),
                _ => None,
            });
        }
        let pending = super::deferred_error_pending();
        let v = if ge {
            self.is_ge(x, y)
        } else {
            self.is_le(x, y)
        };
        // `x >= y` raising TypeError (an AccumulationBounds against a
        // non-real `x`) is caught: not connected.
        if !pending && super::deferred_error_pending() {
            match super::take_deferred_error() {
                Some(crate::error::Error::Type(_) | crate::error::Error::RelationalTruth(_)) => {
                    return Err(());
                }
                Some(e) => super::defer_error(e),
                None => {}
            }
        }
        Ok(v)
    }

    /// `Max.fdiff(i + 1)` and `Min.fdiff(i + 1)`.
    pub(crate) fn minmax_fdiff(&self, f: Func, args: &[Expr], i: usize) -> Expr {
        let n = args.len();
        let h = |e: Expr| self.func_(Func::Heaviside, vec![e, self.half()]);
        if n == 2 {
            let (a, b) = (&args[i], &args[1 - i]);
            return if is_max(f) {
                h(self.sub_(a, b))
            } else {
                h(self.sub_(b, a))
            };
        }
        let rest: Vec<Expr> = (0..n)
            .filter(|&j| j != i)
            .map(|j| args[j].clone())
            .collect();
        let m = self.func_(f, rest);
        if is_max(f) {
            h(self.sub_(&args[i], &m))
        } else {
            h(self.sub_(&m, &args[i]))
        }
    }
}
