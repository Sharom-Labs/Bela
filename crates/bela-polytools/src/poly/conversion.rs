use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// A monomial as the generators that occur in it, in order, with their exponents.
pub type Occurring = Vec<(usize, Integer)>;

/// From so many generators on, a table of them is faster than a scan.
const MANY_GENERATORS: usize = 16;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyConversionContext {
    /// [`Self::parallel_dict_if_gens`] for monomials that become machine
    /// words in a dense poly ([`monom_usize`]): an exponent of a given
    /// generator past [`MAX_MONOM_EXPONENT`] fails with
    /// `NotImplementedError` instead of panicking or exhausting memory
    /// (SymPy's dense list of that degree can't be built either).
    #[allow(clippy::type_complexity)]
    fn parallel_dict_if_gens_dense(
        &self,
        exprs: &[Expr],
        gens: &[Expr],
    ) -> Result<Vec<Vec<(Vec<Integer>, Expr)>>>;
    /// [`Self::parallel_dict_if_gens_dense`] of one expression with the
    /// generators that occur in each monomial only: of hundreds of them, a
    /// term of a linear system has a few.
    fn sparse_dict_if_gens(&self, expr: &Expr, gens: &[Expr]) -> Result<Vec<(Occurring, Expr)>>;
    /// `_parallel_poly_from_expr(exprs, opt)`.
    fn parallel_poly_from_expr(
        &self,
        exprs: &[Expr],
        gens: &[Expr],
    ) -> Result<std::result::Result<Vec<Poly>, PolificationFailed>>;
    /// `_poly_from_expr(expr, opt)`.
    fn poly_from_expr(
        &self,
        e: &Expr,
        gens: &[Expr],
    ) -> Result<std::result::Result<Poly, PolificationFailed>>;
    /// `_poly_from_expr(expr, opt)` with `opt.field` and `opt.composite`.
    fn poly_from_expr_full(
        &self,
        e: &Expr,
        gens: &[Expr],
        field: bool,
        composite: Option<bool>,
    ) -> Result<std::result::Result<Poly, PolificationFailed>>;
    /// The generators `parallel_poly_from_expr(exprs)` chooses (for tests).
    fn poly_gens(&self, exprs: &[Expr]) -> Vec<Expr>;
}

fn monomial_fits<'a>(
    gens: &[Expr],
    exponents: impl IntoIterator<Item = (usize, &'a Integer)>,
) -> Result<()> {
    match exponents.into_iter().find(|(_, e)| !monom_exponent_fits(e)) {
        Some((i, e)) => Err(Error::NotImplemented(format!(
            "the degree {e} in {} is too large for a dense polynomial",
            to_str(&gens[i])
        ))),
        None => Ok(()),
    }
}

impl PolyConversionContext for crate::Context {
    #[allow(clippy::type_complexity)]
    fn parallel_dict_if_gens_dense(
        &self,
        exprs: &[Expr],
        gens: &[Expr],
    ) -> Result<Vec<Vec<(Vec<Integer>, Expr)>>> {
        let polys = self.parallel_dict_if_gens(exprs, gens)?;
        for (m, _) in polys.iter().flatten() {
            monomial_fits(gens, m.iter().enumerate())?;
        }
        Ok(polys)
    }
    fn sparse_dict_if_gens(&self, expr: &Expr, gens: &[Expr]) -> Result<Vec<(Occurring, Expr)>> {
        let mut polys = self.occurring_if_gens(std::slice::from_ref(expr), gens)?;
        let poly = polys.pop().unwrap_or_default();
        for (m, _) in &poly {
            monomial_fits(gens, m.iter().map(|(i, e)| (*i, e)))?;
        }
        Ok(poly)
    }
    fn parallel_poly_from_expr(
        &self,
        exprs: &[Expr],
        gens: &[Expr],
    ) -> Result<std::result::Result<Vec<Poly>, PolificationFailed>> {
        self.parallel_poly_from_expr_opt(exprs, gens, false)
    }
    fn poly_from_expr(
        &self,
        e: &Expr,
        gens: &[Expr],
    ) -> Result<std::result::Result<Poly, PolificationFailed>> {
        self.poly_from_expr_opt(e, gens, false)
    }
    fn poly_from_expr_full(
        &self,
        e: &Expr,
        gens: &[Expr],
        field: bool,
        composite: Option<bool>,
    ) -> Result<std::result::Result<Poly, PolificationFailed>> {
        let opts = PolyOpts {
            field,
            composite,
            ..PolyOpts::with_gens(gens)
        };
        self.poly_from_expr_opts(e, &opts)
    }
    fn poly_gens(&self, exprs: &[Expr]) -> Vec<Expr> {
        let exprs: Vec<Expr> = exprs.iter().map(|e| self.expand_(e)).collect();
        self.parallel_dict_no_gens(&exprs).1
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyConversionContextInternal {
    /// `_dict_from_expr`'s expansion: `expand()`, then multinomial and
    /// `expand_mul` passes while products of sums remain.
    fn poly_expand(&self, e: &Expr) -> Expr;
    /// [`Self::poly_expand`] after its `expand()`: the multinomial and
    /// `expand_mul` passes.
    fn poly_expand_expanded(&self, e: Expr) -> Expr;
    /// Whether `factor` is a coefficient with SymPy's default options: a
    /// number, or `I` (`greedy` unset).
    fn is_poly_coeff(&self, factor: &Expr) -> bool;
    /// [`Self::poly_power`] for inferring generators: SymPy builds these
    /// sparse (`sring`), with monomials of any Python int; ours are machine
    /// words and pass through dense polys, so a power like `x**(2**64 + 1)`
    /// is kept whole, as a generator `X` of its own (see
    /// [`check_kept_powers`]). With given generators any exponent of one is
    /// a monomial, as in SymPy (see [`Context::parallel_dict_if_gens_dense`]).
    /// The second value is the power's `(base, exponent)` when kept whole.
    #[allow(clippy::type_complexity)]
    fn poly_power_inferred(&self, factor: &Expr) -> ((Expr, Integer), Option<(Expr, Integer)>);
    /// `decompose_power` with negative exponents moved into the base.
    fn poly_power(&self, factor: &Expr) -> (Expr, Integer);
    /// `_parallel_dict_from_expr_no_gens`: the terms of each expression as
    /// `(monomial, coefficient)` lists, and the sorted generators.
    #[allow(clippy::type_complexity)]
    fn parallel_dict_no_gens(&self, exprs: &[Expr]) -> (Vec<Vec<(Vec<Integer>, Expr)>>, Vec<Expr>);
    /// `_parallel_dict_from_expr_no_gens` with the options' `_is_coeff`.
    #[allow(clippy::type_complexity)]
    fn parallel_dict_no_gens_with(
        &self,
        exprs: &[Expr],
        is_coeff: &dyn Fn(&Expr) -> bool,
    ) -> (Vec<Vec<(Vec<Integer>, Expr)>>, Vec<Expr>);
    /// `_parallel_dict_from_expr_no_gens` with the options' `_is_coeff`
    /// and generator order (`wrt`, `sort`).
    #[allow(clippy::type_complexity)]
    fn parallel_dict_no_gens_ordered(
        &self,
        exprs: &[Expr],
        is_coeff: &dyn Fn(&Expr) -> bool,
        wrt: &[String],
        sort: &[String],
    ) -> (Vec<Vec<(Vec<Integer>, Expr)>>, Vec<Expr>);
    /// `_parallel_dict_from_expr_if_gens`, for given generators.
    #[allow(clippy::type_complexity)]
    fn parallel_dict_if_gens(
        &self,
        exprs: &[Expr],
        gens: &[Expr],
    ) -> Result<Vec<Vec<(Vec<Integer>, Expr)>>>;
    /// [`Self::parallel_dict_if_gens`] with the generators that occur in each
    /// monomial only, for many generators.
    fn occurring_if_gens(
        &self,
        exprs: &[Expr],
        gens: &[Expr],
    ) -> Result<Vec<Vec<(Occurring, Expr)>>>;
    /// SymPy's checks for noncommutative input before polification:
    /// `Options` rejects noncommutative generators and
    /// `_parallel_dict_from_expr` noncommutative (expanded) expressions.
    fn poly_nc_check(&self, exprs: &[Expr], gens: &[Expr]) -> Result<()>;
    /// `PolynomialError` when any of `exprs` is noncommutative
    /// (`expr.is_commutative is False`).
    fn poly_nc_exprs(&self, exprs: &[Expr]) -> Result<()>;
    /// `parallel_poly_from_expr(exprs, *gens, field=field)`.
    fn parallel_poly_from_expr_opt(
        &self,
        exprs: &[Expr],
        gens: &[Expr],
        field: bool,
    ) -> Result<std::result::Result<Vec<Poly>, PolificationFailed>>;
    /// `_poly_from_expr(expr, opt)` with `opt.field`.
    fn poly_from_expr_opt(
        &self,
        e: &Expr,
        gens: &[Expr],
        field: bool,
    ) -> Result<std::result::Result<Poly, PolificationFailed>>;
}

impl PolyConversionContextInternal for crate::Context {
    fn poly_expand(&self, e: &Expr) -> Expr {
        self.poly_expand_expanded(self.expand_(e))
    }
    fn poly_expand_expanded(&self, mut e: Expr) -> Expr {
        let expandable_pow = |x: &Expr| match x.node() {
            Node::Pow([b, ex]) => {
                matches!(b.node(), Node::Add(_))
                    && ex.as_number().is_some_and(
                        |n| matches!(n, Number::Integer(i) if !i.is_negative() && !i.is_zero()),
                    )
            }
            _ => false,
        };
        while self.make_add_args(&e).iter().any(|t| {
            expandable_pow(t) || matches!(t.node(), Node::Mul(a) if a.iter().any(&expandable_pow))
        }) {
            let next = self.expand_multinomial(&e);
            if next == e {
                break;
            }
            e = next;
        }
        while self.make_add_args(&e).iter().any(|t| {
            matches!(t.node(), Node::Mul(a) if a.iter().any(|x| matches!(x.node(), Node::Add(_))))
        }) {
            let next = self.expand_mul_deep(&e);
            if next == e {
                break;
            }
            e = next;
        }
        e
    }
    fn is_poly_coeff(&self, factor: &Expr) -> bool {
        matches!(
            factor.node(),
            Node::Number(_) | Node::Special(Special::ImaginaryUnit)
        )
    }
    #[allow(clippy::type_complexity)]
    fn poly_power_inferred(&self, factor: &Expr) -> ((Expr, Integer), Option<(Expr, Integer)>) {
        let (base, exp) = self.poly_power(factor);
        if monom_exponent_fits(&exp) || SPARSE_EXPONENTS.get() {
            ((base, exp), None)
        } else {
            ((factor.clone(), Integer::ONE), Some((base, exp)))
        }
    }
    fn poly_power(&self, factor: &Expr) -> (Expr, Integer) {
        let (base, exp) = self.decompose_power(factor);
        if exp.is_negative() {
            let m1 = self.int(-1);
            (self.pow_(&base, &m1), exp.neg())
        } else {
            (base, exp)
        }
    }
    #[allow(clippy::type_complexity)]
    fn parallel_dict_no_gens(&self, exprs: &[Expr]) -> (Vec<Vec<(Vec<Integer>, Expr)>>, Vec<Expr>) {
        self.parallel_dict_no_gens_with(exprs, &|f| self.is_poly_coeff(f))
    }
    #[allow(clippy::type_complexity)]
    fn parallel_dict_no_gens_with(
        &self,
        exprs: &[Expr],
        is_coeff: &dyn Fn(&Expr) -> bool,
    ) -> (Vec<Vec<(Vec<Integer>, Expr)>>, Vec<Expr>) {
        self.parallel_dict_no_gens_ordered(exprs, is_coeff, &[], &[])
    }
    #[allow(clippy::type_complexity)]
    fn parallel_dict_no_gens_ordered(
        &self,
        exprs: &[Expr],
        is_coeff: &dyn Fn(&Expr) -> bool,
        wrt: &[String],
        sort: &[String],
    ) -> (Vec<Vec<(Vec<Integer>, Expr)>>, Vec<Expr>) {
        let mut gens: Vec<Expr> = vec![];
        // The generators that are powers kept whole: (generator, base, exponent).
        let mut kept: Vec<(Expr, Expr, Integer)> = vec![];
        let mut reprs: Vec<Vec<RawTerm>> = vec![];
        for expr in exprs {
            let mut terms = vec![];
            for term in self.make_add_args(expr) {
                let (mut coeff, mut elements): RawTerm = (vec![], vec![]);
                let factors = self.make_mul_args(&term);
                let mut is_c: Vec<bool> = factors
                    .iter()
                    .map(|f| matches!(f.node(), Node::Number(_)) || is_coeff(f))
                    .collect();
                // The symbol-free part of the term as a whole: `sqrt(7)*I`
                // lies in QQ<sqrt(-7)> though neither factor does, and the
                // two must not become independent generators (T0452).
                let rejected = factors
                    .iter()
                    .zip(&is_c)
                    .filter(|(f, c)| !**c && f.is_constant())
                    .count();
                if rejected >= 2 {
                    let free: Vec<usize> = (0..factors.len())
                        .filter(|&i| {
                            factors[i].is_constant()
                                && !matches!(factors[i].node(), Node::Number(_))
                        })
                        .collect();
                    let part = self.mul_(free.iter().map(|&i| factors[i].clone()).collect());
                    if is_coeff(&part) {
                        for i in free {
                            is_c[i] = true;
                        }
                    }
                }
                for (factor, is_c) in factors.into_iter().zip(is_c) {
                    if is_c {
                        coeff.push(factor);
                        continue;
                    }
                    let ((base, exp), whole) = self.poly_power_inferred(&factor);
                    if let Some((b, e)) = whole
                        && !kept.iter().any(|(g, _, _)| *g == base)
                    {
                        kept.push((base.clone(), b, e));
                    }
                    match elements.iter_mut().find(|(b, _)| *b == base) {
                        Some(slot) => slot.1 = slot.1.add(&exp),
                        None => elements.push((base.clone(), exp)),
                    }
                    if !gens.contains(&base) {
                        gens.push(base);
                    }
                }
                terms.push((coeff, elements));
            }
            reprs.push(terms);
        }
        if !kept.is_empty() {
            check_kept_powers(&kept, &gens);
        }
        let gens = sort_gens_with_kept(gens, &kept, wrt, sort);
        let polys = reprs
            .into_iter()
            .map(|terms| {
                let mut poly: Vec<(Vec<Integer>, Expr)> = vec![];
                // Each monomial's slot in `poly` (SymPy's dict, in insertion
                // order), indexed only once a scan would be long.
                let mut slots: hashbrown::HashMap<
                    Vec<Integer>,
                    usize,
                    crate::hash::MixBuildHasher,
                > = Default::default();
                for (coeff, elems) in terms {
                    let mut monom = vec![Integer::ZERO; gens.len()];
                    for (b, e) in elems {
                        let i = gens.iter().position(|g| *g == b).unwrap();
                        monom[i] = e;
                    }
                    let c = self.mul_(coeff);
                    let slot = if poly.len() < DICT_SCAN_LIMIT {
                        poly.iter().position(|(m, _)| *m == monom)
                    } else {
                        if slots.is_empty() {
                            slots.extend(poly.iter().enumerate().map(|(i, (m, _))| (m.clone(), i)));
                        }
                        slots.get(&monom).copied()
                    };
                    match slot {
                        Some(i) => poly[i].1 = self.op_add(&poly[i].1, &c),
                        None => {
                            if !slots.is_empty() {
                                slots.insert(monom.clone(), poly.len());
                            }
                            poly.push((monom, c));
                        }
                    }
                }
                poly
            })
            .collect();
        (polys, gens)
    }
    #[allow(clippy::type_complexity)]
    fn parallel_dict_if_gens(
        &self,
        exprs: &[Expr],
        gens: &[Expr],
    ) -> Result<Vec<Vec<(Vec<Integer>, Expr)>>> {
        let dense = |occurring: Occurring| {
            let mut monom = vec![Integer::ZERO; gens.len()];
            for (i, exp) in occurring {
                monom[i] = exp;
            }
            monom
        };
        let polys = self.occurring_if_gens(exprs, gens)?;
        Ok(polys
            .into_iter()
            .map(|p| p.into_iter().map(|(m, c)| (dense(m), c)).collect())
            .collect())
    }
    fn occurring_if_gens(
        &self,
        exprs: &[Expr],
        gens: &[Expr],
    ) -> Result<Vec<Vec<(Occurring, Expr)>>> {
        let many = gens.len() >= MANY_GENERATORS;
        let mut index = crate::hash::ExprMap::default();
        for (i, g) in gens.iter().enumerate().filter(|_| many) {
            index.entry(g.clone()).or_insert(i);
        }
        let place = |base: &Expr| {
            if many {
                index.get(base).copied()
            } else {
                gens.iter().position(|g| g == base)
            }
        };
        // Whether a factor that is no power of a generator contains one.
        let mut contains = crate::hash::ExprMap::<bool>::default();
        let mut polys = vec![];
        for expr in exprs {
            let mut poly: Vec<(Occurring, Expr)> = vec![];
            // Each monomial's slot in `poly` (SymPy's dict, in insertion order).
            let mut slots: hashbrown::HashMap<Occurring, usize, crate::hash::MixBuildHasher> =
                Default::default();
            for term in self.make_add_args(expr) {
                // Fail once the work is used up: an expansion that stopped has
                // left sums in the terms, which take long to add.
                crate::recursion::light(|| ())?;
                let (mut coeff, mut monom) = (vec![], Occurring::new());
                for factor in self.make_mul_args(&term) {
                    if matches!(factor.node(), Node::Number(_)) {
                        coeff.push(factor);
                        continue;
                    }
                    let (base, exp) = self.poly_power(&factor);
                    if let Some(i) = place(&base) {
                        match monom.binary_search_by_key(&i, |(j, _)| *j) {
                            Ok(at) => monom[at].1 = exp,
                            Err(at) => monom.insert(at, (i, exp)),
                        }
                        continue;
                    }
                    let any = || gens.iter().any(|g| self.has_free_expr(&factor, g));
                    let contained = if many {
                        *contains.entry(factor.clone()).or_insert_with(any)
                    } else {
                        any()
                    };
                    if contained {
                        return Err(Error::Polynomial(format!(
                            "{} contains an element of the set of generators.",
                            to_str(&factor)
                        )));
                    }
                    coeff.push(factor);
                }
                let c = self.mul_(coeff);
                // Clone a key only when introducing a new monomial.
                match slots.entry_ref(&monom) {
                    hashbrown::hash_map::EntryRef::Occupied(entry) => {
                        let i = *entry.get();
                        // dict[monom] += coefficient uses overloaded addition.
                        poly[i].1 = self.py_add(&poly[i].1, &c)?;
                    }
                    hashbrown::hash_map::EntryRef::Vacant(entry) => {
                        entry.insert(poly.len());
                        poly.push((monom, c));
                    }
                }
            }
            polys.push(poly);
        }
        Ok(polys)
    }
    fn poly_nc_check(&self, exprs: &[Expr], gens: &[Expr]) -> Result<()> {
        if gens.iter().any(|g| !crate::assume::commutes(g)) {
            let names: Vec<String> = gens.iter().map(to_str).collect();
            let tuple = if names.len() == 1 {
                format!("({},)", names[0])
            } else {
                format!("({})", names.join(", "))
            };
            return Err(Error::Polynomial(format!(
                "GeneratorsError: non-commutative generators: {tuple}"
            )));
        }
        self.poly_nc_exprs(exprs)
    }
    fn poly_nc_exprs(&self, exprs: &[Expr]) -> Result<()> {
        use crate::assume::{Fact, ask};
        if exprs
            .iter()
            .any(|e| e.maybe_nc() && ask(e, Fact::Commutative) == Some(false))
        {
            return Err(Error::Polynomial(
                "non-commutative expressions are not supported".into(),
            ));
        }
        Ok(())
    }
    fn parallel_poly_from_expr_opt(
        &self,
        exprs: &[Expr],
        gens: &[Expr],
        field: bool,
    ) -> Result<std::result::Result<Vec<Poly>, PolificationFailed>> {
        let opts = PolyOpts {
            field,
            ..PolyOpts::with_gens(gens)
        };
        self.parallel_poly_from_expr_opts(exprs, &opts)
    }
    fn poly_from_expr_opt(
        &self,
        e: &Expr,
        gens: &[Expr],
        field: bool,
    ) -> Result<std::result::Result<Poly, PolificationFailed>> {
        self.poly_from_expr_full(e, gens, field, None)
    }
}
