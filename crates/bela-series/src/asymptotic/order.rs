//! `Order` (`sympy/series/order.py`) and how `Add`, `Mul` and `Pow` treat
//! Order terms.
#[allow(unused_imports)]
use crate::prelude::*;

use super::*;

pub(crate) use crate::build::expr_series_support::{
    VarPoints, order_expr, order_point, order_variables, order_vp,
};

fn list_str(v: &[Expr]) -> String {
    let parts: Vec<String> = v.iter().map(|e| e.to_string()).collect();
    format!("[{}]", parts.join(", "))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticOrderContext {
    /// `Order(*args)` from an Order node's arguments (`expr, Tuple(v, p),
    /// ...`), as `Order.func(*args)` rebuilds it.
    fn asymptotic_order_from_args(&self, args: &[Expr]) -> Result<Expr>;
    /// `Order(expr, x)` at 0.
    fn asymptotic_order_x(&self, expr: &Expr, x: &Expr) -> Result<Expr>;
    /// `Order(expr, *zip(variables, point))`; `None` for `Order(expr)`.
    fn asymptotic_order(&self, expr: &Expr, args: Option<&[(Expr, Expr)]>) -> Result<Expr>;
    /// Keep the non-dominated term/order pairs, in SymPy's result order.
    /// Callers may construct orders with distinct iterator-provided points.
    fn asymptotic_extract_leading_orders(
        &self,
        terms: Vec<(Expr, Expr)>,
    ) -> Result<Vec<(Expr, Expr)>>;
    /// `Order.contains(expr)`: whether `expr` belongs to the order
    /// (`None` when it can't be determined).
    fn asymptotic_order_contains(&self, o: &Expr, expr: &Expr) -> Result<Option<bool>>;
    /// `o.as_expr_variables(order_symbols)`.
    fn asymptotic_order_as_expr_variables_pub(
        &self,
        o: &Expr,
        order_symbols: Option<VarPoints>,
    ) -> Result<(Expr, VarPoints)>;
    /// `e.extract_leading_order(symbols, point)` for a sum.
    fn asymptotic_extract_leading_order_pub(
        &self,
        e: &Expr,
        symbols: &[Expr],
        point: Option<&[Expr]>,
    ) -> Result<Vec<(Expr, Expr)>>;
    /// `Order._eval_power(b, e)`.
    fn asymptotic_order_eval_power(&self, b: &Expr, e: &Expr) -> Result<Option<Expr>>;
    /// The Order terms of `Mul.flatten`: each Order factor stands for its
    /// expression, and the product is wrapped in an Order with the merged
    /// variables.
    fn asymptotic_mul_with_orders(&self, args: Vec<Expr>) -> Result<Expr>;
    /// The Order terms of `Add.flatten`: terms contained in an Order term
    /// are dropped, and Order terms contained in others too. Returns the
    /// remaining terms (Orders included) and whether the numeric
    /// coefficient is absorbed.
    fn asymptotic_add_absorb_orders(
        &self,
        orders: Vec<Expr>,
        newseq: Vec<Expr>,
        coeff: &Expr,
    ) -> Result<(Vec<Expr>, bool)>;
    /// `e.asymptotic_getn()`: the order of the Order term of `e`.
    fn asymptotic_getn(&self, e: &Expr) -> Result<Option<Expr>>;
    /// `Order._eval_subs(old, new)`; `None` falls back to substituting in
    /// the arguments.
    fn asymptotic_order_eval_subs(&self, o: &Expr, old: &Expr, new: &Expr) -> Result<Option<Expr>>;
    /// `Order._eval_derivative(x)`.
    fn asymptotic_order_eval_derivative(&self, o: &Expr, x: &Expr) -> Result<Expr>;
}

impl AsymptoticOrderContext for crate::Context {
    fn asymptotic_order_from_args(&self, args: &[Expr]) -> Result<Expr> {
        let vp: VarPoints = args[1..]
            .iter()
            .map(|t| match t.node() {
                Node::Compound(Compound::Tuple, a) if a.len() == 2 => {
                    Ok((a[0].clone(), a[1].clone()))
                }
                _ => Err(type_err("Order: expected (variable, point) pairs")),
            })
            .collect::<Result<_>>()?;
        if vp.is_empty() {
            self.asymptotic_order(&args[0], None)
        } else {
            self.asymptotic_order(&args[0], Some(&vp))
        }
    }
    fn asymptotic_order_x(&self, expr: &Expr, x: &Expr) -> Result<Expr> {
        self.asymptotic_order(expr, Some(&[(x.clone(), self.zero())]))
    }
    fn asymptotic_order(&self, expr: &Expr, args: Option<&[(Expr, Expr)]>) -> Result<Expr> {
        if let Some(vp) = args {
            if vp.iter().any(|(v, _)| crate::indexed::kind(v).is_some()) {
                return crate::indexed::integration::order(expr, vp);
            }
        }
        let mut key = vec![Some(expr.clone())];
        let tag = match args {
            None | Some([]) => 0,
            Some(vp) => {
                for (v, p) in vp {
                    key.push(Some(v.clone()));
                    key.push(Some(p.clone()));
                }
                1
            }
        };
        match super::cache::memo((tag, key), || {
            Ok(super::cache::Val::Expr(self.order_uncached(expr, args)?))
        })? {
            super::cache::Val::Expr(e) => Ok(e),
            _ => unreachable!(),
        }
    }
    fn asymptotic_extract_leading_orders(
        &self,
        terms: Vec<(Expr, Expr)>,
    ) -> Result<Vec<(Expr, Expr)>> {
        let mut lst: Vec<(Expr, Expr)> = vec![];
        for (f, order) in terms {
            let mut of = Some(order);
            for (_, o) in &lst {
                let ofv = of.as_ref().unwrap();
                if self.asymptotic_order_contains(o, ofv)? == Some(true) && o != ofv {
                    of = None;
                    break;
                }
            }
            let Some(of) = of else { continue };
            let mut new_lst = vec![(f.clone(), of.clone())];
            for (e, o) in &lst {
                if self.asymptotic_order_contains(&of, o)? == Some(true) && *o != of {
                    continue;
                }
                new_lst.push((e.clone(), o.clone()));
            }
            lst = new_lst;
        }
        Ok(lst)
    }
    fn asymptotic_order_contains(&self, o: &Expr, expr: &Expr) -> Result<Option<bool>> {
        if !is_order(o) {
            // `expr in o` for an `o` that isn't an `Order` (an order of
            // `nan` is `nan`): Python raises TypeError.
            return Err(type_err(format!(
                "argument of type '{}' is not iterable",
                crate::order::class_name(o)
            )));
        }
        if o.args()[1..]
            .iter()
            .any(|p| crate::indexed::kind(&p.args()[0]).is_some())
        {
            return crate::indexed::integration::order_contains(o, expr);
        }
        let key = (2, vec![Some(o.clone()), Some(expr.clone())]);
        match super::cache::memo(key, || {
            Ok(super::cache::Val::Bool(
                self.order_contains_uncached(o, expr)?,
            ))
        })? {
            super::cache::Val::Bool(b) => Ok(b),
            _ => unreachable!(),
        }
    }
    fn asymptotic_order_as_expr_variables_pub(
        &self,
        o: &Expr,
        order_symbols: Option<VarPoints>,
    ) -> Result<(Expr, VarPoints)> {
        if !is_order(o) {
            return Err(type_err("not an Order"));
        }
        self.order_as_expr_variables(o, order_symbols)
    }
    fn asymptotic_extract_leading_order_pub(
        &self,
        e: &Expr,
        symbols: &[Expr],
        point: Option<&[Expr]>,
    ) -> Result<Vec<(Expr, Expr)>> {
        if !is_add(e) {
            return Err(type_err("extract_leading_order is a method of Add"));
        }
        self.extract_leading_order(e, symbols, point)
    }
    fn asymptotic_order_eval_power(&self, b: &Expr, e: &Expr) -> Result<Option<Expr>> {
        if is_number_class(e) && facts(e).nonnegative() == Some(true) {
            let p = self.pow_r(order_expr(b)?, e)?;
            return Ok(Some(self.asymptotic_order(&p, Some(&order_vp(b)))?));
        }
        if *e == self.asymptotic_order(&self.one(), None)? {
            return Ok(Some(b.clone()));
        }
        Ok(None)
    }
    fn asymptotic_mul_with_orders(&self, args: Vec<Expr>) -> Result<Expr> {
        let mut order_symbols: Option<VarPoints> = None;
        let mut seq = Vec::with_capacity(args.len());
        for a in args {
            if is_order(&a) {
                let (e, os) = self.order_as_expr_variables(&a, order_symbols.take())?;
                order_symbols = Some(os);
                seq.push(e);
            } else {
                seq.push(a);
            }
        }
        let obj = self.mul_r(seq)?;
        let os = order_symbols.expect("an Order factor");
        self.asymptotic_order(&obj, Some(&os))
    }
    fn asymptotic_add_absorb_orders(
        &self,
        orders: Vec<Expr>,
        newseq: Vec<Expr>,
        coeff: &Expr,
    ) -> Result<(Vec<Expr>, bool)> {
        let mut order_factors: Vec<Expr> = vec![];
        for o in orders {
            if zero(order_expr(&o)?) == Some(true) {
                continue;
            }
            let mut contained = false;
            for o1 in &order_factors {
                if self.asymptotic_order_contains(o1, &o)? == Some(true) {
                    contained = true;
                    break;
                }
            }
            if contained {
                continue;
            }
            let mut kept = vec![o.clone()];
            for o1 in order_factors {
                if self.asymptotic_order_contains(&o, &o1)? != Some(true) {
                    kept.push(o1);
                }
            }
            order_factors = kept;
        }
        if order_factors.is_empty() {
            return Ok((newseq, false));
        }
        let mut out = vec![];
        for t in newseq {
            let mut absorbed = false;
            for o in &order_factors {
                if self.asymptotic_order_contains(o, &t)? == Some(true) {
                    absorbed = true;
                    break;
                }
            }
            if !absorbed {
                out.push(t);
            }
        }
        let mut drop_coeff = false;
        for o in &order_factors {
            if self.asymptotic_order_contains(o, coeff)? == Some(true) {
                drop_coeff = true;
                break;
            }
        }
        out.extend(order_factors);
        Ok((out, drop_coeff))
    }
    fn asymptotic_getn(&self, e: &Expr) -> Result<Option<Expr>> {
        let Some(o) = self.get_o(e) else {
            return Ok(None);
        };
        if is_order(&o) {
            let o = order_expr(&o)?.clone();
            if o.is_one() {
                return Ok(Some(self.zero()));
            }
            if is_symbol(&o) {
                return Ok(Some(self.one()));
            }
            if matches!(o.node(), Node::Pow(_)) {
                return Ok(Some(self.as_base_exp_strict(&o).1));
            }
            if is_mul(&o) {
                for oi in sympy_args(&o) {
                    if is_symbol(&oi) {
                        return Ok(Some(self.one()));
                    }
                    if matches!(oi.node(), Node::Pow(_)) {
                        let syms = atoms_symbols(&oi);
                        if syms.len() == 1 {
                            let d =
                                self.new_dummy(Some("x"), &[(crate::assume::Fact::Positive, true)]);
                            let oi = self.subs1(&oi, &syms[0], &d)?;
                            let (b, x) = self.as_base_exp_strict(&oi);
                            if is_symbol(&b) && is_rational(&x) {
                                return Ok(Some(self.func_r(Func::Abs, vec![x])?));
                            }
                        }
                    }
                }
            }
            return Err(not_impl(format!("not sure of order of {o}")));
        }
        Err(not_impl(format!("not sure of order of {o}")))
    }
    fn asymptotic_order_eval_subs(&self, o: &Expr, old: &Expr, new: &Expr) -> Result<Option<Expr>> {
        let vars = order_variables(o);
        let Some(i) = vars.iter().position(|v| v == old) else {
            return Ok(None);
        };
        let pts = order_point(o);
        let newexpr = self.subs1(order_expr(o)?, old, new)?;
        let mut newvars = vars.clone();
        let mut newpt = pts.clone();
        if is_symbol(new) {
            newvars[i] = new.clone();
        } else {
            let syms = self.free_symbols_sorted(new);
            if syms.len() == 1 || syms.contains(old) {
                let var = if syms.contains(old) {
                    vars[i].clone()
                } else {
                    syms[0].clone()
                };
                let point;
                if has_order(new) {
                    let go = self.get_o(new).expect("an Order term");
                    let gp = order_point(&go);
                    let lim = self.asymptotic_limit(order_expr(&go)?, &var, &gp[0], "+")?;
                    if lim == pts[i] {
                        let p = gp[0].clone();
                        return Ok(Some(self.asymptotic_order(&newexpr, Some(&[(var, p)]))?));
                    }
                }
                let mut p = self.subs1(new, &var, &pts[i])?;
                if p != pts[i] {
                    let reciprocal = self.pow_r(&var, &self.int(-1))?;
                    let sol = if *new == reciprocal {
                        // The local change of variables is inverted on a
                        // punctured neighborhood. The excluded zero fiber
                        // of the global equation does not affect this limit.
                        self.pow_r(old, &self.int(-1))?
                    } else if *new == self.neg_r(&reciprocal)? {
                        self.div_r(&self.int(-1), old)?
                    } else {
                        let d = self.new_dummy(None, &[]);
                        let eq = self.sub_r(old, &self.subs1(new, &var, &d)?)?;
                        self.order_substitution_solution(&eq, &d)?
                    };
                    p = self.asymptotic_limit(&sol, old, &pts[i], "+")?;
                }
                point = p;
                newvars[i] = var;
                newpt[i] = point;
            } else if !syms.contains(old) {
                newvars.remove(i);
                newpt.remove(i);
                if syms.is_empty() && *new == pts[i] {
                    // newvars.extend(syms): nothing to add.
                }
            } else {
                return Ok(None);
            }
        }
        let vp: VarPoints = newvars.into_iter().zip(newpt).collect();
        Ok(Some(self.asymptotic_order(&newexpr, Some(&vp))?))
    }
    fn asymptotic_order_eval_derivative(&self, o: &Expr, x: &Expr) -> Result<Expr> {
        let de = self.diff1(order_expr(o)?, x)?;
        let r = self.asymptotic_order(&de, Some(&order_vp(o)))?;
        Ok(if truthy(&r) { r } else { o.clone() })
    }
}

/// Whether a leading term has `AccumBounds` with an infinite end.
fn unbounded_oscillation(e: &Expr) -> bool {
    crate::traverse::any_post_order(std::slice::from_ref(e), |n| {
        crate::calculus::accumbounds::is_accum(n)
            && n.args().iter().any(|b| infinite(b) == Some(true))
    })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait AsymptoticOrderContextInternal {
    /// Basic.free_symbols unions each argument's set, preserving the hash
    /// table at every level (not just sorting the final symbol collection).
    fn order_free_symbol_table(&self, e: &Expr) -> Option<crate::python_hash::ExprSetTable>;
    fn order_node(&self, expr: Expr, vp: &[(Expr, Expr)]) -> Expr;
    fn order_uncached(&self, expr: &Expr, args: Option<&[(Expr, Expr)]>) -> Result<Expr>;
    /// The last step of `Order.__new__` for one variable: powers of `x`
    /// and `-x` on top of the expression are combined (the sign of `x`
    /// doesn't matter to the order).
    fn order_combine_powers(&self, expr: &Expr, x: &Expr) -> Result<Expr>;
    /// `expr.extract_leading_order(symbols, point)` for a sum: the
    /// leading terms and their orders.
    fn extract_leading_order(
        &self,
        expr: &Expr,
        symbols: &[Expr],
        point: Option<&[Expr]>,
    ) -> Result<Vec<(Expr, Expr)>>;
    fn order_contains_uncached(&self, o: &Expr, expr: &Expr) -> Result<Option<bool>>;
    /// The power shortcut of `Order.contains`: `x**a` contains `x**b`
    /// near 0 when `a <= b`.
    fn order_contains_pow(
        &self,
        oe: &Expr,
        other_expr: &Expr,
        symbol: &Expr,
        point: &Expr,
    ) -> Result<Option<bool>>;
    /// `Order.as_expr_variables(order_symbols)`.
    fn order_as_expr_variables(
        &self,
        o: &Expr,
        order_symbols: Option<VarPoints>,
    ) -> Result<(Expr, VarPoints)>;
    /// The first solution consumed by `dict(zip((d,), solveset(eq, d)))`.
    fn order_substitution_solution(&self, eq: &Expr, d: &Expr) -> Result<Expr>;
}

impl AsymptoticOrderContextInternal for crate::Context {
    fn order_free_symbol_table(&self, e: &Expr) -> Option<crate::python_hash::ExprSetTable> {
        use crate::python_hash::ExprSetTable;
        let _depth = super::enter().ok()?;
        match e.node() {
            Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(_, _) | Node::Apply(_, _) => {
                let mut set = ExprSetTable::from_values(vec![])?;
                for arg in sympy_args(e) {
                    set.union(self.order_free_symbol_table(&arg)?);
                }
                Some(set)
            }
            // Respect free-symbol overrides (bound variables, matrix symbols,
            // etc.) rather than traversing their Basic arguments blindly.
            _ => ExprSetTable::from_values(self.free_symbols_sorted(e)),
        }
    }
    fn order_node(&self, expr: Expr, vp: &[(Expr, Expr)]) -> Expr {
        let mut args = vec![expr];
        args.extend(
            vp.iter()
                .map(|(v, p)| self.tuple_(vec![v.clone(), p.clone()])),
        );
        self.intern(Node::Compound(Compound::Order, args.into()))
    }
    fn order_uncached(&self, expr: &Expr, args: Option<&[(Expr, Expr)]>) -> Result<Expr> {
        let (mut variables, mut point): (Vec<Expr>, Vec<Expr>) = match args {
            None | Some([]) => {
                if is_order(expr) {
                    (order_variables(expr), order_point(expr))
                } else {
                    // SymPy starts with list(expr.free_symbols), not sorted
                    // variables. Leading-term operations are sequential and can
                    // depend on this order; canonicalize only the final pairs.
                    let mut v = self.free_symbols_sorted(expr);
                    if v.len() > 1
                        && let Some(set) = self.order_free_symbol_table(expr)
                    {
                        v = set.into_values();
                    }
                    let p = vec![self.zero(); v.len()];
                    (v, p)
                }
            }
            Some(vp) => vp.iter().cloned().unzip(),
        };
        if !variables.iter().all(is_symbol) {
            return Err(type_err(format!(
                "Variables are not symbols, got {}",
                list_str(&variables)
            )));
        }
        for (i, v) in variables.iter().enumerate() {
            if variables[..i].contains(v) {
                return Err(value_err(format!(
                    "Variables are supposed to be unique symbols, got {}",
                    list_str(&variables)
                )));
            }
        }
        if is_order(expr) {
            let expr_vp = order_vp(expr);
            let mut new_vp = expr_vp.clone();
            for (v, p) in variables.iter().zip(&point) {
                match new_vp.iter().find(|(k, _)| k == v) {
                    Some((_, q)) => {
                        if p != q {
                            return Err(not_impl(
                                "Mixing Order at different points is not supported.",
                            ));
                        }
                    }
                    None => new_vp.push((v.clone(), p.clone())),
                }
            }
            if expr_vp.len() == new_vp.len() {
                return Ok(expr.clone());
            }
            variables = new_vp.iter().map(|(v, _)| v.clone()).collect();
            point = new_vp.iter().map(|(_, p)| p.clone()).collect();
        }
        if is_nan(expr) {
            return Ok(self.nan());
        }
        for p in &point {
            let fs = self.free_symbols(p);
            if variables.iter().any(|x| fs.contains(x)) {
                return Err(value_err(format!("Got {} as a point.", list_str(&point))));
            }
        }
        let mut expr = expr.clone();
        if !variables.is_empty() {
            if point.iter().any(|p| *p != point[0]) {
                return Err(not_impl(
                    "Multivariable orders at different points are not supported.",
                ));
            }
            let p0 = point[0].clone();
            let i_oo = self.mul_(vec![self.imaginary_unit(), self.oo()]);
            let i_noo = self.mul_(vec![self.imaginary_unit(), self.neg_oo()]);
            // s: the substitution to 0; rs: back.
            let (s, rs, ps): (VarPoints, VarPoints, Vec<Expr>) = if p0 == self.oo() || p0 == i_oo {
                let mut s = vec![];
                let mut rs = vec![];
                for k in &variables {
                    let d = self.new_dummy(None, &[]);
                    let v = self.pow_(&d, &self.int(-1));
                    rs.push((self.pow_(&v, &self.int(-1)), self.pow_(k, &self.int(-1))));
                    s.push((k.clone(), v));
                }
                (s, rs, vec![self.zero(); point.len()])
            } else if p0 == self.neg_oo() || p0 == i_noo {
                let mut s = vec![];
                let mut rs = vec![];
                for k in &variables {
                    let d = self.new_dummy(None, &[]);
                    let v = self.neg_(&self.pow_(&d, &self.int(-1)));
                    let back = self.neg_(&self.pow_(&v, &self.int(-1)));
                    rs.push((back, self.neg_(&self.pow_(k, &self.int(-1)))));
                    s.push((k.clone(), v));
                }
                (s, rs, vec![self.zero(); point.len()])
            } else if !p0.is_zero() {
                let mut s = vec![];
                let mut rs = vec![];
                for k in &variables {
                    let d = self.new_dummy(None, &[]);
                    let v = self.add_r(vec![d, p0.clone()])?;
                    let back = self.together_(&self.sub_r(&v, &p0)?);
                    rs.push((back, self.sub_r(k, &p0)?));
                    s.push((k.clone(), v));
                }
                (s, rs, vec![self.zero(); point.len()])
            } else {
                (vec![], vec![], point.clone())
            };
            if !s.is_empty() {
                expr = self.subs_map(&expr, &s)?;
            }
            if is_add(&expr) {
                expr = self.factor(&expr, &[])?;
            }
            let args: Vec<Expr> = if s.is_empty() {
                variables.clone()
            } else {
                rs.iter().map(|(k, _)| k.clone()).collect()
            };
            if variables.len() > 1 {
                expr = self.expand_(&expr);
            }
            let mut old_expr: Option<Expr> = None;
            while old_expr.as_ref() != Some(&expr) {
                old_expr = Some(expr.clone());
                if is_add(&expr) {
                    let lst = self.extract_leading_order(&expr, &args, None)?;
                    let terms: Vec<Expr> = lst
                        .iter()
                        .map(|(_, f)| order_expr(f).cloned())
                        .collect::<Result<_>>()?;
                    expr = self.add_r(terms)?;
                } else if truthy(&expr) {
                    match self.asymptotic_as_leading_term(&expr, &args, None, &self.zero()) {
                        // Poles arbitrarily close to the point, as in
                        // `tan(1/x)`: only the expression bounds itself.
                        Ok(r) if unbounded_oscillation(&r) && !unbounded_oscillation(&expr) => {
                            break;
                        }
                        Ok(r) => expr = r,
                        Err(Error::Pole(_)) => {
                            let all_funcs =
                                is_function(&expr) || sympy_args(&expr).iter().all(is_function);
                            if !all_funcs {
                                let pts: VarPoints =
                                    args.iter().cloned().zip(ps.iter().cloned()).collect();
                                let mut orders = vec![];
                                for arg in sympy_args(&expr) {
                                    let lt = match self.asymptotic_as_leading_term(
                                        &arg,
                                        &args,
                                        None,
                                        &self.zero(),
                                    ) {
                                        Ok(lt) => lt,
                                        Err(Error::Pole(_)) => arg.clone(),
                                        Err(e) => return Err(e),
                                    };
                                    let order = if !args.contains(&lt) {
                                        self.asymptotic_order(&lt, None)?
                                    } else {
                                        self.asymptotic_order(&lt, Some(&pts))?
                                    };
                                    orders.push(order);
                                }
                                if is_add(&expr) {
                                    let mut new_expr =
                                        self.asymptotic_order(&self.add_r(orders)?, Some(&pts))?;
                                    if is_add(&new_expr) {
                                        let inner: Vec<Expr> = sympy_args(&new_expr)
                                            .iter()
                                            .map(|a| order_expr(a).cloned())
                                            .collect::<Result<_>>()?;
                                        new_expr =
                                            self.asymptotic_order(&self.add_r(inner)?, Some(&pts))?;
                                    }
                                    expr = order_expr(&new_expr)?.clone();
                                } else if is_mul(&expr) {
                                    let inner: Vec<Expr> = orders
                                        .iter()
                                        .map(|a| order_expr(a).cloned())
                                        .collect::<Result<_>>()?;
                                    expr = self.mul_r(inner)?;
                                } else if let Node::Pow([b, e]) = expr.node() {
                                    let (b, e) = (b.clone(), e.clone());
                                    expr = self.exp_(&self.mul_r(vec![e, self.log_(&b)?])?)?;
                                }
                            }
                        }
                        Err(e) => return Err(e),
                    }
                    if zero(&expr) == Some(true) {
                        expr = self.zero();
                    } else {
                        // TupleArg supplies as_leading_term but, as a Basic
                        // rather than an Expr, has no as_independent method.
                        if matches!(expr.node(), Node::Compound(Compound::TupleArg, _)) {
                            return Err(Error::Attribute(
                                "'TupleArg' object has no attribute 'as_independent'".into(),
                            ));
                        }
                        expr = self.as_independent(&expr, &args, Some(false)).1;
                    }
                    expr = self.expand_power_base_(&expr);
                    expr = self.expand_log_(&expr);
                    if args.len() == 1 {
                        expr = self.order_combine_powers(&expr, &args[0])?;
                    }
                }
            }
            if !rs.is_empty() {
                expr = self.subs_map(&expr, &rs)?;
            }
        }
        if is_order(&expr) {
            expr = order_expr(&expr)?.clone();
        }
        if !variables.iter().any(|v| has(&expr, v)) && zero(&expr) != Some(true) {
            expr = self.one();
        }
        let mut vp: VarPoints = variables.into_iter().zip(point).collect();
        let mut keys = crate::order::SortKeys;
        vp.sort_by_cached_key(|(v, _)| keys.key(v));
        Ok(self.order_node(expr, &vp))
    }
    fn order_combine_powers(&self, expr: &Expr, x: &Expr) -> Result<Expr> {
        let ind = self
            .as_independent(expr, std::slice::from_ref(x), Some(false))
            .1;
        let mut margs = self.make_mul_args(&ind);
        let nx = self.neg_(x);
        let is_x = |b: &Expr| b == x || *b == nx;
        let real = |q: &Expr| facts(q).real() == Some(true);
        for t in margs.iter_mut() {
            let Node::Pow([b, q]) = t.node() else {
                continue;
            };
            let (b, q) = (b.clone(), q.clone());
            if is_x(&b) && !has(&q, x) {
                if real(&q) {
                    *t = self.pow_r(x, &q)?;
                } else if crate::assume::is_number(&q) && finite(&q) == Some(true) {
                    // A fixed imaginary exponent contributes a bounded phase
                    // and bank-dependent constant, not a power of |x|.
                    *t = self.pow_r(x, &self.re_(&q))?;
                }
            } else if let Node::Pow([bb, r]) = b.node() {
                if !has(r, x) && is_x(bb) && real(r) {
                    *t = self.pow_r(x, &self.mul_r(vec![r.clone(), q.clone()])?)?;
                }
            } else if is_mul(&b) && sympy_args(&b)[0] == self.int(-1) {
                let b = self.neg_(&b);
                if let Node::Pow([bb, r]) = b.node() {
                    if !has(r, x) && is_x(bb) && real(r) {
                        *t = self.pow_r(x, &self.mul_r(vec![r.clone(), q.clone()])?)?;
                    }
                }
            }
        }
        self.mul_r(margs)
    }
    fn extract_leading_order(
        &self,
        expr: &Expr,
        symbols: &[Expr],
        point: Option<&[Expr]>,
    ) -> Result<Vec<(Expr, Expr)>> {
        let zeros = vec![self.zero(); symbols.len()];
        let point = point.unwrap_or(&zeros);
        let vp: VarPoints = symbols.iter().cloned().zip(point.iter().cloned()).collect();
        let terms = sympy_args(expr)
            .into_iter()
            .map(|f| Ok((f.clone(), self.asymptotic_order(&f, Some(&vp))?)))
            .collect::<Result<Vec<_>>>()?;
        self.asymptotic_extract_leading_orders(terms)
    }
    fn order_contains_uncached(&self, o: &Expr, expr: &Expr) -> Result<Option<bool>> {
        if zero(expr) == Some(true) {
            return Ok(Some(true));
        }
        if is_nan(expr) {
            return Ok(Some(false));
        }
        let o_point = order_point(o);
        let o_vars = order_variables(o);
        let point = o_point.first().cloned().unwrap_or_else(|| self.zero());
        let oe = order_expr(o)?.clone();
        if is_order(expr) {
            let e_point = order_point(expr);
            if e_point.iter().any(|p| *p != point) || o_point.iter().any(|p| *p != point) {
                return Ok(None);
            }
            let ee = order_expr(expr)?.clone();
            if ee == oe {
                let mine = &o.args()[1..];
                return Ok(Some(expr.args()[1..].iter().all(|t| mine.contains(t))));
            }
            if is_add(&ee) {
                for t in sympy_args(&ee) {
                    if self.asymptotic_order_contains(o, &t)? != Some(true) {
                        return Ok(Some(false));
                    }
                }
                return Ok(Some(true));
            }
            if is_add(&oe) && point.is_zero() {
                for t in sympy_args(&oe) {
                    let sub = self.asymptotic_order(&t, Some(&order_vp(o)))?;
                    if self.asymptotic_order_contains(&sub, expr)? == Some(true) {
                        return Ok(Some(true));
                    }
                }
                return Ok(Some(false));
            }
            let e_vars = order_variables(expr);
            let common: Vec<Expr> = if !o_vars.is_empty() && !e_vars.is_empty() {
                o_vars
                    .iter()
                    .filter(|s| e_vars.contains(s))
                    .cloned()
                    .collect()
            } else if !o_vars.is_empty() {
                o_vars.clone()
            } else {
                e_vars.clone()
            };
            if common.is_empty() {
                return Ok(None);
            }
            if o_vars.len() == 1 && o_vars == e_vars {
                if let Some(rv) = self.order_contains_pow(&oe, &ee, &o_vars[0], &point)? {
                    return Ok(Some(rv));
                }
            }
            if point.is_zero()
                && let [x] = &common[..]
                && let Some(contained) = super::order_at_zero::contains(self, &oe, &ee, x)
            {
                return Ok(Some(contained));
            }
            let mut r: Option<Option<bool>> = None;
            let ratio = self.powsimp_e(&self.py_div(&oe, &ee)?);
            for s in &common {
                let l = self.limit_obj(&ratio, s, &point, None)?;
                // It has another value for other parameters.
                let varies = matches!(l.node(), Node::Func(Func::Piecewise, _));
                let l = if !is_limit(&l) && !varies {
                    Some(l != self.zero())
                } else {
                    None
                };
                match r {
                    None => r = Some(l),
                    Some(prev) => {
                        if prev != l {
                            return Ok(None);
                        }
                    }
                }
            }
            return Ok(r.flatten());
        }
        if o_vars.len() == 1 {
            if let Some(rv) = self.order_contains_pow(&oe, expr, &o_vars[0], &point)? {
                return Ok(Some(rv));
            }
        }
        let obj = self.asymptotic_order(expr, Some(&order_vp(o)))?;
        self.asymptotic_order_contains(o, &obj)
    }
    fn order_contains_pow(
        &self,
        oe: &Expr,
        other_expr: &Expr,
        symbol: &Expr,
        point: &Expr,
    ) -> Result<Option<bool>> {
        let other = self
            .as_independent(other_expr, std::slice::from_ref(symbol), Some(false))
            .1;
        let (ob, oexp) = self.as_base_exp_strict(&other);
        let (sb, sexp) = self.as_base_exp_strict(oe);
        let powers = is_pow(oe) && is_pow(&other) && ob == *symbol && sb == *symbol;
        let commutative = !oe.maybe_nc() && !other_expr.maybe_nc() && !symbol.maybe_nc();
        let d = if powers {
            self.sub_r(&sexp, &oexp)?
        } else if point.is_zero() && commutative {
            // Also compare against the degree-zero and degree-one monomials.
            let degree = |b: &Expr, exponent: Expr| {
                if b == symbol {
                    Some(exponent)
                } else if b.is_one() {
                    Some(self.zero())
                } else {
                    None
                }
            };
            let (Some(s), Some(o)) = (degree(&sb, sexp), degree(&ob, oexp)) else {
                return Ok(None);
            };
            if has(&s, symbol) || has(&o, symbol) {
                return Ok(None);
            }
            self.sub_r(&s, &o)?
        } else {
            return Ok(None);
        };
        let rv = if point.is_zero() {
            let nonpositive = facts(&d)
                .nonpositive()
                .or_else(|| parameter_signs::sign_of(self, &d).map(|sign| sign <= 0));
            if commutative
                && nonpositive.is_none()
                && facts(&d).real() == Some(true)
                && !has(&d, symbol)
            {
                // Only the d <= 0 fibers have a nonzero limit for the
                // ratio x**d. A conditional limit is not proof that the
                // term belongs to this Order for every parameter value.
                return Err(parameter_signs::undecided(&d));
            }
            // Away from the undecidable symbolic comparison, preserve
            // the original fast path only for two genuine powers. The
            // ordinary limit path can report diagnostics from collect,
            // in particular for noncommutative orders.
            if powers { nonpositive } else { None }
        } else if infinite(point) == Some(true) {
            facts(&d).nonnegative()
        } else {
            return Err(Error::Unsupported(
                "local variable 'rv' referenced before assignment".into(),
            ));
        };
        Ok(rv)
    }
    fn order_as_expr_variables(
        &self,
        o: &Expr,
        order_symbols: Option<VarPoints>,
    ) -> Result<(Expr, VarPoints)> {
        let symbols = match order_symbols {
            None => order_vp(o),
            Some(os) => {
                let pt = order_point(o);
                if !os.iter().all(|(_, p)| *p == os[0].1) && !pt.iter().all(|p| *p == pt[0]) {
                    return Err(not_impl(format!(
                        "Order at points other than 0 or oo not supported, got {} as a point.",
                        list_str(&pt)
                    )));
                }
                if !os.is_empty() {
                    let Some(p0) = pt.first() else {
                        return Err(Error::Index("tuple index out of range".into()));
                    };
                    if os[0].1 != *p0 {
                        return Err(not_impl(
                            "Multiplying Order at different points is not supported.",
                        ));
                    }
                }
                let mut os = os;
                for (s, p) in order_vp(o) {
                    if !os.iter().any(|(k, _)| *k == s) {
                        os.push((s, p));
                    }
                }
                let mut keys = crate::order::SortKeys;
                os.sort_by_cached_key(|(v, _)| keys.key(v));
                os
            }
        };
        Ok((order_expr(o)?.clone(), symbols))
    }
    fn order_substitution_solution(&self, eq: &Expr, d: &Expr) -> Result<Expr> {
        let sol = crate::ext::solve::solveset_complex(self, eq, d)?;
        // `d` is defined by `eq` here, so it is in the range of the function
        // that was inverted: a condition on it alone holds.
        let sol = match sol.node() {
            Node::Compound(Compound::ConditionSet, args) if !has(&args[1], &args[0]) => {
                args[2].clone()
            }
            _ => sol,
        };
        let first = if let Node::Compound(Compound::Complement, args) = sol.node() {
            // Source explicitly materializes both sides of a Complement.
            let left = self.set_elements(&args[0])?;
            let right = self.set_elements(&args[1])?;
            left.into_iter().find(|value| !right.contains(value))
        } else {
            self.set_first(&sol)?
        };
        // zip with an empty set produces an empty substitution dictionary.
        Ok(first.unwrap_or_else(|| d.clone()))
    }
}
