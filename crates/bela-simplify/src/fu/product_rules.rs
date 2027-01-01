use super::rule_memo::{Rule, RuleMemoContext};
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

#[cfg(test)]
#[path = "tr8_memo_tests.rs"]
mod memo_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FuProductRulesContextInternal {
    /// `TR8`: products of sin and cos to sums.
    fn tr8(&self, rv: &Expr, first: bool) -> Result<Expr>;
    fn tr8_shared(&self, rv: &Expr, first: bool, memo: &mut Tr8Memo) -> Result<Expr>;
    fn tr8_f(&self, rv: &Expr, first: bool, memo: &mut Tr8Memo) -> Result<Expr>;
    /// `TRmorrie`: cos(x)*cos(2*x)*...*cos(2**(k-1)*x) to a ratio of sins.
    fn trmorrie(&self, rv: &Expr) -> Result<Expr>;
    fn morrie_f(&self, rv: &Expr, first: bool) -> Result<Expr>;
    /// `TR14`: factored powers of sin and cos to the other function.
    fn tr14(&self, rv: &Expr, first: bool) -> Result<Expr>;
    fn tr14_f(&self, rv: &Expr, first: bool) -> Result<Expr>;
}

/// One TR8 invocation, including its recursive true/false passes. Identity
/// keys preserve presentation metadata as well as mathematical equality.
/// Retaining each key's Expr prevents address reuse while it is cached.
#[derive(Default)]
pub(crate) struct Tr8Memo {
    enabled: bool,
    modes: [std::collections::HashMap<usize, (Expr, Expr)>; 2],
    shared_setting: Option<(crate::build::memo::Setting, (u64, u64))>,
    #[cfg(test)]
    hits: usize,
}

impl Tr8Memo {
    /// The requested TR8 calls in one native Fu traversal share images. No
    /// speculative rules, cross-call state, or opaque/host callback reuse.
    pub(crate) fn for_traversal(e: &Expr) -> Self {
        Self {
            enabled: !e.needs_host() && !e.has_opaque() && !e.has_impure_opaque() && !e.maybe_nc(),
            ..Self::default()
        }
    }
}

fn tr8_walk(c: &Context, rv: &Expr, first: bool, memo: &mut Tr8Memo) -> Result<Expr> {
    if !memo.enabled {
        return c.bu(rv, &mut |node| c.tr8_f(node, first, memo));
    }
    if rv.args().is_empty() {
        return Ok(rv.clone());
    }
    let mode = usize::from(first);
    if memo.enabled
        && let Some((_, image)) = memo.modes[mode].get(&rv.id())
    {
        #[cfg(test)]
        {
            memo.hits += 1;
        }
        return Ok(image.clone());
    }
    crate::recursion::go_on()?;
    let dummies = crate::expr::dummy_count();
    let args = sympy_args(rv);
    if args.is_empty() {
        return Ok(rv.clone());
    }
    let new = args
        .iter()
        .map(|arg| tr8_walk(c, arg, first, memo))
        .collect::<Result<Vec<_>>>()?;
    let node = if new == args {
        rv.clone()
    } else {
        c.rebuild(rv.node(), new)?
    };
    let image = c.tr8_f(&node, first, memo)?;
    // No cached failures or skipped automatic Dummy numbering. Keep this local
    // and bounded: no new TLS, lifetime beyond a rule call, or cache clear API.
    if memo.enabled && dummies == crate::expr::dummy_count() && memo.modes[mode].len() < 65_536 {
        memo.modes[mode].insert(rv.id(), (rv.clone(), image.clone()));
    }
    Ok(image)
}

impl FuProductRulesContextInternal for crate::Context {
    fn tr8(&self, rv: &Expr, first: bool) -> Result<Expr> {
        #[cfg(feature = "fu-profile")]
        let _profile =
            crate::fu_profile::Span::new(if first { "tr8.true" } else { "tr8.false" }, 0, rv);
        let mut memo = Tr8Memo {
            enabled: !rv.needs_host() && !rv.has_impure_opaque() && !rv.maybe_nc(),
            ..Default::default()
        };
        tr8_walk(self, rv, first, &mut memo)
    }
    fn tr8_shared(&self, rv: &Expr, first: bool, memo: &mut Tr8Memo) -> Result<Expr> {
        if !memo.enabled
            || rv.needs_host()
            || rv.has_opaque()
            || rv.has_impure_opaque()
            || rv.maybe_nc()
        {
            return self.tr8(rv, first);
        }
        let Some(stamp) = crate::build::func::eval_stamp() else {
            return self.tr8(rv, first);
        };
        let setting = (crate::build::memo::Setting::of(self), stamp);
        if memo.shared_setting.as_ref() != Some(&setting) {
            memo.modes = Default::default();
            memo.shared_setting = Some(setting);
        }
        #[cfg(feature = "fu-profile")]
        let _profile = crate::fu_profile::Span::new("tr8.shared", 0, rv);
        tr8_walk(self, rv, first, memo)
    }
    fn tr8_f(&self, rv: &Expr, first: bool, memo: &mut Tr8Memo) -> Result<Expr> {
        #[cfg(feature = "fu-profile")]
        let _profile =
            crate::fu_profile::Span::new(if first { "tr8_f.true" } else { "tr8_f.false" }, 0, rv);
        let ok = match rv.node() {
            Node::Mul(_) => true,
            Node::Pow([b, x]) => {
                is_sc(b) && (facts(x).integer() == Some(true) || facts(b).positive() == Some(true))
            }
            _ => false,
        };
        if !ok {
            return Ok(rv.clone());
        }
        if first {
            let (n, d) = self.as_numer_denom(rv);
            let (n, d) = (self.expand_mul_deep(&n), self.expand_mul_deep(&d));
            let newn = tr8_walk(self, &n, false, memo)?;
            let newd = tr8_walk(self, &d, false, memo)?;
            let mut rv = rv.clone();
            if newn != n || newd != d {
                rv = self.fu_gcd_terms(&self.div_(&newn, &newd));
                if is_mul(&rv) {
                    let a = sympy_args(&rv);
                    if is_rational_number(&a[0]) && a.len() == 2 && is_add(&a[1]) {
                        let (c, r) = self.as_coeff_mul(&rv);
                        rv = self.fm(&c.expr(self), &r);
                    }
                }
            }
            return Ok(rv);
        }
        let mut c: Vec<Expr> = vec![];
        let mut s: Vec<Expr> = vec![];
        let mut args: Vec<Expr> = vec![];
        for a in self.make_mul_args(rv) {
            match func_of(&a) {
                Some(Func::Cos) => c.push(arg0(&a)),
                Some(Func::Sin) => s.push(arg0(&a)),
                _ => {
                    if let Node::Pow([b, x]) = a.node() {
                        if let Some(Number::Integer(k)) = x.as_number() {
                            if !k.is_negative() && !k.is_zero() && is_sc(b) {
                                // Python repeats a list by this Integer;
                                // its __index__ must fit Py_ssize_t.
                                let k = k
                                    .to_i64()
                                    .and_then(|k| isize::try_from(k).ok())
                                    .ok_or_else(|| {
                                        Error::Overflow(
                                            "cannot fit 'Integer' into an index-sized integer"
                                                .into(),
                                        )
                                    })?;
                                // One argument for each factor: a longer
                                // list fills the memory.
                                if k > 1 << 20 {
                                    args.push(a.clone());
                                    continue;
                                }
                                let dst = if is_f(b, Func::Cos) { &mut c } else { &mut s };
                                for _ in 0..k {
                                    dst.push(arg0(b));
                                }
                                continue;
                            }
                        }
                    }
                    args.push(a);
                }
            }
        }
        if !(!c.is_empty() && !s.is_empty() || c.len() > 1 || s.len() > 1) {
            return Ok(rv.clone());
        }
        let two = self.fi(2);
        let n = c.len().min(s.len());
        for _ in 0..n {
            let a1 = s.pop().unwrap();
            let a2 = c.pop().unwrap();
            let t = self.fa(
                &self.ff(Func::Sin, &self.fa(&a1, &a2)),
                &self.ff(Func::Sin, &self.sub_(&a1, &a2)),
            );
            args.push(self.div_(&t, &two));
        }
        while c.len() > 1 {
            let a1 = c.pop().unwrap();
            let a2 = c.pop().unwrap();
            let t = self.fa(
                &self.ff(Func::Cos, &self.fa(&a1, &a2)),
                &self.ff(Func::Cos, &self.sub_(&a1, &a2)),
            );
            args.push(self.div_(&t, &two));
        }
        if let Some(x) = c.pop() {
            args.push(self.ff(Func::Cos, &x));
        }
        while s.len() > 1 {
            let a1 = s.pop().unwrap();
            let a2 = s.pop().unwrap();
            let t = self.fa(
                &self.neg_(&self.ff(Func::Cos, &self.fa(&a1, &a2))),
                &self.ff(Func::Cos, &self.sub_(&a1, &a2)),
            );
            args.push(self.div_(&t, &two));
        }
        if let Some(x) = s.pop() {
            args.push(self.ff(Func::Sin, &x));
        }
        tr8_walk(self, &self.expand_mul_deep(&self.mul_(args)), true, memo)
    }
    fn trmorrie(&self, rv: &Expr) -> Result<Expr> {
        #[cfg(feature = "fu-profile")]
        let _profile = crate::fu_profile::Span::new("trmorrie", 0, rv);
        self.bu_rule(Rule("TRmorrie", 0, false), rv, &mut |rv| {
            self.morrie_f(rv, true)
        })
    }
    fn morrie_f(&self, rv: &Expr, first: bool) -> Result<Expr> {
        #[cfg(feature = "fu-profile")]
        let _profile = crate::fu_profile::Span::new(
            if first {
                "morrie_f.true"
            } else {
                "morrie_f.false"
            },
            0,
            rv,
        );
        if !is_mul(rv) {
            return Ok(rv.clone());
        }
        if first {
            let (n, d) = self.as_numer_denom(rv);
            return Ok(self.div_(&self.morrie_f(&n, false)?, &self.morrie_f(&d, false)?));
        }
        let mut args: Vec<(Expr, Vec<Expr>)> = vec![];
        let mut coss: Fac = Fac::default();
        let mut other = vec![];
        for c in sympy_args(rv) {
            let (b, e) = self.as_base_exp(&c);
            if is_integer_number(&e) && is_f(&b, Func::Cos) {
                let (co, a) = self.as_coeff_mul(&arg0(&b));
                let co = co.expr(self);
                match args.iter_mut().find(|(k, _)| *k == a) {
                    Some(slot) => slot.1.push(co),
                    None => args.push((a, vec![co])),
                }
                coss.set(b, e);
            } else {
                other.push(c);
            }
        }
        let num_cmp = |x: &Expr, y: &Expr| {
            if self.is_lt(x, y) == Some(true) {
                std::cmp::Ordering::Less
            } else if self.is_lt(y, x) == Some(true) {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        };
        let two = self.fi(2);
        let mut new = vec![];
        for (a, c) in args.iter_mut() {
            c.sort_by(num_cmp);
            while !c.is_empty() {
                let mut k = 0u32;
                let ci = c[0].clone();
                let mut cc = ci.clone();
                while c.contains(&cc) {
                    k += 1;
                    cc = self.fm(&cc, &two);
                }
                if k > 1 {
                    let pk = self.number(Number::Integer(Integer::Small(2).pow(k)));
                    let s1 = self.ff(Func::Sin, &self.fm(&self.fm(&pk, &ci), a));
                    let newarg =
                        self.div_(&self.div_(&s1, &pk), &self.ff(Func::Sin, &self.fm(&ci, a)));
                    let mut take: Option<Expr> = None;
                    let mut ccs = vec![];
                    for _ in 0..k {
                        cc = self.div_(&cc, &two);
                        let key = self.ff_raw(Func::Cos, &self.fm(a, &cc));
                        ccs.push(cc.clone());
                        let v = coss
                            .get(&key)
                            .cloned()
                            .ok_or_else(|| unsupported("TRmorrie: KeyError"))?;
                        let t = take.clone().unwrap_or_else(|| v.clone());
                        take = Some(if num_cmp(&t, &v).is_lt() { t } else { v });
                    }
                    let take = take.unwrap();
                    for _ in 0..k {
                        let cc = ccs.pop().unwrap();
                        let key = self.ff_raw(Func::Cos, &self.fm(a, &cc));
                        let v = self.sub_(coss.get(&key).unwrap(), &take);
                        let zero = v.is_zero();
                        coss.set(key, v);
                        if zero {
                            if let Some(p) = c.iter().position(|x| *x == cc) {
                                c.remove(p);
                            }
                        }
                    }
                    new.push(self.pow_(&newarg, &take));
                } else {
                    let first = c.remove(0);
                    let b = self.ff(Func::Cos, &self.fm(&first, a));
                    let e = coss
                        .get(&b)
                        .cloned()
                        .ok_or_else(|| unsupported("TRmorrie: KeyError"))?;
                    other.push(self.pow_(&b, &e));
                }
            }
        }
        if new.is_empty() {
            return Ok(rv.clone());
        }
        let mut all = new;
        all.extend(other);
        for (a, c) in &args {
            for k in c {
                all.push(self.ff_raw(Func::Cos, &self.fm(k, a)));
            }
        }
        Ok(self.mul_(all))
    }
    fn tr14(&self, rv: &Expr, first: bool) -> Result<Expr> {
        self.bu_rule(Rule("TR14", 0, first), rv, &mut |rv| self.tr14_f(rv, first))
    }
    fn tr14_f(&self, rv: &Expr, first: bool) -> Result<Expr> {
        if !is_mul(rv) {
            return Ok(rv.clone());
        }
        if first {
            let (n, d) = self.as_numer_denom(rv);
            if !d.is_one() {
                let newn = self.tr14(&n, false)?;
                let newd = self.tr14(&d, false)?;
                if newn != n || newd != d {
                    return Ok(self.div_(&newn, &newd));
                }
                return Ok(rv.clone());
            }
        }
        let mut other = vec![];
        // (g, is_Number, e, f, si, a)
        let mut process: Vec<Expr> = vec![];
        for a0 in sympy_args(rv) {
            let (a, e) = if let Node::Pow(_) = a0.node() {
                let (b, e) = self.as_base_exp(&a0);
                if !(facts(&e).integer() == Some(true) || facts(&b).positive() == Some(true)) {
                    other.push(a0);
                    continue;
                }
                (b, e)
            } else {
                (a0.clone(), self.one())
            };
            let m = self.as_f_sign_1(&a)?;
            match m {
                Some((g, f, si)) if is_sc(&f) => {
                    let isnum = self.boolean(is_number_class(&e));
                    process.push(self.tuple_(vec![g, isnum, e, f, si, a]));
                }
                _ => {
                    if e.is_one() {
                        other.push(a);
                    } else {
                        other.push(self.pow_(&a, &e));
                    }
                }
            }
        }
        ordered(&mut process);
        let mut process: Vec<Vec<Expr>> = process.iter().map(|t| t.args().to_vec()).collect();
        let nother = other.len();
        const G: usize = 0;
        const E: usize = 2;
        const F: usize = 3;
        const SI: usize = 4;
        const A: usize = 5;
        while !process.is_empty() {
            let a = process.remove(0);
            if !process.is_empty() {
                let b = process[0].clone();
                let t_of = |f: &Expr| {
                    if is_f(f, Func::Cos) {
                        Func::Sin
                    } else {
                        Func::Cos
                    }
                };
                if is_number_class(&a[E]) && is_number_class(&b[E]) {
                    if a[F] == b[F] && a[SI] != b[SI] {
                        let b = process.remove(0);
                        let take = if self.is_lt(&b[E], &a[E]) == Some(true) {
                            b[E].clone()
                        } else {
                            a[E].clone()
                        };
                        if b[E] != take {
                            let mut rem = b.clone();
                            rem[E] = self.sub_(&rem[E], &take);
                            process.insert(0, rem);
                        } else if a[E] != take {
                            let mut rem = a.clone();
                            rem[E] = self.sub_(&rem[E], &take);
                            process.insert(0, rem);
                        }
                        let t = self.pow_(&self.ff(t_of(&a[F]), &arg0(&a[F])), &self.fi(2));
                        let x = self.fm(&self.fm(&self.neg_(&a[G]), &b[G]), &t);
                        other.push(self.pow_(&x, &take));
                        continue;
                    }
                } else if a[E] == b[E] && a[F] == b[F] && a[SI] != b[SI] {
                    let b = process.remove(0);
                    let take = a[E].clone();
                    let t = self.pow_(&self.ff(t_of(&a[F]), &arg0(&a[F])), &self.fi(2));
                    let x = self.fm(&self.fm(&self.neg_(&a[G]), &b[G]), &t);
                    other.push(self.pow_(&x, &take));
                    continue;
                }
            }
            other.push(self.pow_(&a[A], &a[E]));
        }
        if other.len() != nother {
            return Ok(self.mul_(other));
        }
        Ok(rv.clone())
    }
}

// Trace-only counterparts; ordinary implementations above are unchanged.
include!(concat!(env!("OUT_DIR"), "/trace_4.rs"));
