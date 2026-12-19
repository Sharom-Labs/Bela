//! Integration-owned Slater expansion, also used by global hyperexpand forwarding.
//! Luke §5.3 / SymPy simplify.hyperexpand (BSD-3-Clause, SymPy Development Team).
use super::rewrite::integer;
use super::*;
use crate::expr::Compound;
#[allow(unused_imports)]
use crate::prelude::*;

fn cancel(a: &mut Vec<Expr>, b: &mut Vec<Expr>) {
    let mut i = 0;
    while i < a.len() {
        if let Some(j) = b.iter().position(|x| *x == a[i]) {
            a.remove(i);
            b.remove(j);
        } else {
            i += 1;
        }
    }
}
/// Use the same hyperexpand implementation and options as the source
/// integrator, rather than a second Slater expansion with eager arguments.
pub(super) fn expand_g(c: &Context, g: &G) -> Result<Expr> {
    c.hyperexpand_opts(
        &g.expr(c)?,
        false,
        crate::ext::hyperexpand::Rewrite::Default,
        None,
    )
}

pub(super) fn expand_g_at_zero(c: &Context, g: &G) -> Result<Expr> {
    c.hyperexpand_opts(
        &g.expr(c)?,
        false,
        crate::ext::hyperexpand::Rewrite::Default,
        Some(&c.zero()),
    )
}

fn has_hyper(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Func(Func::Hyper, _)))
}

fn expand_g_impl(
    c: &Context,
    g: &G,
    preserve_support: bool,
    allow_hyper: bool,
    place_zero: bool,
) -> Result<Expr> {
    // Reduction is an expansion aid, not the fallback representation:
    // upstream retains func0 when Slater expansion cannot finish.
    let original = g;
    let mut g = g.clone();
    cancel(&mut g.an, &mut g.bq);
    cancel(&mut g.ap, &mut g.bm);
    let z = &g.argument;
    if g.an.is_empty() && g.ap.is_empty() && g.bm.len() == 1 && g.bq.is_empty() {
        return Ok(c.mul_(vec![
            c.pow_(z, &g.bm[0]),
            c.func_(Func::Exp, vec![c.neg_(z)]),
        ]));
    }
    // The upper incomplete gamma seed has overlapping residue families;
    // expanding them separately would lose the canonical erfc tail form.
    if g.an.is_empty() && g.ap.len() == 1 && g.bm.len() == 2 && g.bq.is_empty() {
        for (i, b) in g.bm.iter().enumerate() {
            if g.ap[0] == c.add_(vec![b.clone(), c.one()]) {
                let rho = c.sub_(&g.bm[1 - i], b);
                // At nonpositive integer order the residue families overlap.
                // Slater's logarithmic residues give the Ei form; the bare
                // uppergamma seed would leave an unexpanded expint instead.
                if integer(&rho).is_some_and(|n| n <= 0) {
                    continue;
                }
                let tail = c.func_(Func::Uppergamma, vec![rho, z.clone()]);
                return Ok(c.mul_(vec![c.pow_(z, b), tail]));
            }
        }
    }
    // SymPy's direct Meijer uppergamma formula. Unlike separate Slater
    // residues, this retains the canonical erfc tail and its contour sheet.
    if g.an.len() == 1 && g.ap.is_empty() && g.bm.len() == 2 && g.bq.is_empty() {
        for i in 0..2 {
            if g.an[0] == g.bm[i] {
                let rho = &g.bm[1 - i];
                let a = c.sub_(&g.an[0], rho);
                let mut forward = crate::hash::ExprMap::default();
                let mut back = crate::hash::ExprMap::default();
                for s in c.free_symbols(z) {
                    let d = c.dummy(Some("z"), &[], None)?;
                    forward.insert(s.clone(), d.clone());
                    back.insert(d, s);
                }
                let held = c.xreplace_one(z, &forward);
                let tail = c.func_(Func::Uppergamma, vec![a.clone(), held.clone()]);
                let r = c.mul_(vec![
                    c.func_(Func::Gamma, vec![c.sub_(&c.one(), &a)]),
                    c.pow_(&held, rho),
                    c.func_(Func::Exp, vec![held]),
                    tail,
                ]);
                let r = super::rewrite::normalize(c, &r)?;
                return Ok(c.xreplace_one(&r, &back));
            }
        }
    }
    let p = g.an.len() + g.ap.len();
    let q = g.bm.len() + g.bq.len();
    if p > q {
        // An expansion that gives up keeps the G as given (`func0(z0)`),
        // not its inverted form.
        let flipped = g.flip(c);
        let r = expand_g_impl(c, &flipped, preserve_support, allow_hyper, place_zero)?;
        return if r == flipped.expr(c)? {
            original.expr(c)
        } else {
            Ok(r)
        };
    }
    // Slater's theorem: simple poles give a hypergeometric series each;
    // colliding poles (a bucket of bm, cancelled in part by ap) give
    // logarithmic residues and one series (`do_slater`).
    let Some(pbm) = buckets(c, &g.bm) else {
        return original.expr(c);
    };
    let Some(pap) = buckets(c, &g.ap) else {
        return original.expr(c);
    };
    // can_do
    for (m, items) in &pbm {
        let l = pap.iter().find(|(k, _)| k == m).map_or(0, |(_, v)| v.len());
        if items.len() > 1 && l + 1 < items.len() {
            return original.expr(c);
        }
    }
    // An empty residue family is the zero sum, not a failed expansion.
    // Still combine it with the inverse-side Slater expansion below.
    // do_slater's condition is True (p < q, or p == q with connected
    // contour domains, delta > 0): its series are rewritten 'nonrep', with
    // both the small and the big expression of each HyperRep.
    let _nonrep = crate::ext::hyperexpand::nonrep_guard(p < q || (p == q && g.delta2() > 0));
    let mut terms = vec![];
    for (m, items) in &pbm {
        if items.len() > 1 {
            let ap_m = &pap.iter().find(|(k, _)| k == m).expect("can_do").1;
            match colliding(c, &g, items, ap_m, z, allow_hyper)? {
                Some(t) => terms.push(t),
                None => return original.expr(c),
            }
        }
    }
    let multi: Vec<&Expr> = pbm
        .iter()
        .filter(|(_, v)| v.len() > 1)
        .flat_map(|(_, v)| v.iter())
        .collect();
    for (k, b) in g.bm.iter().enumerate() {
        if multi.contains(&b) {
            continue;
        }
        let mut num = vec![];
        let mut den = vec![];
        for (j, d) in g.bm.iter().enumerate() {
            if j != k {
                num.push(c.func_(Func::Gamma, vec![c.sub_(d, b)]));
            }
        }
        for a in &g.an {
            num.push(c.func_(
                Func::Gamma,
                vec![c.add_(vec![c.one(), c.neg_(a), b.clone()])],
            ));
        }
        for d in &g.bq {
            den.push(c.func_(
                Func::Gamma,
                vec![c.add_(vec![c.one(), c.neg_(d), b.clone()])],
            ));
        }
        for a in &g.ap {
            den.push(c.func_(Func::Gamma, vec![c.sub_(a, b)]));
        }
        let ap: Vec<_> =
            g.an.iter()
                .chain(&g.ap)
                .map(|a| c.add_(vec![c.one(), b.clone(), c.neg_(a)]))
                .collect();
        let bq: Vec<_> =
            g.bm.iter()
                .enumerate()
                .filter(|(j, _)| *j != k)
                .map(|(_, d)| d)
                .chain(g.bq.iter())
                .map(|d| c.add_(vec![c.one(), b.clone(), c.neg_(d)]))
                .collect();
        let sign = (p as i64 - g.bm.len() as i64 - g.an.len() as i64).rem_euclid(2);
        // do_slater multiplies by polar_lift((-1)**k), not an ordinary
        // sign. A residual Hyper must retain that continuation sheet.
        let sign = c.polar_lift_(&c.int(if sign == 0 { 1 } else { -1 }));
        let arg = c.mul_(vec![sign, z.clone()]);
        let h = c.hyper_new(&ap, &bq, &arg, true)?;
        let h = match expand_hyper(c, &h) {
            Err(crate::error::Error::Unsupported(_)) if allow_hyper => h,
            result => result?,
        };
        num.extend([c.pow_(z, b), h]);
        let term = c.div_(&c.mul_(num), &c.mul_(den));
        terms.push(term);
    }
    let result = c.add_(terms);
    // For p=q, the positive-real, delta=0 compact-support cases have a
    // genuinely different continuation. Keep their Piecewise contract.
    if preserve_support && p == q && g.delta2() <= 0 && integer(z) != Some(1) {
        return support_choice(c, &g, original, result, z, allow_hyper);
    }
    // Connected domains (delta > 0): both expansions hold, SymPy keeps the
    // one of least weight (hypergeometric functions left, then count_ops);
    // place=0 keeps the expansion at zero.
    if preserve_support && !place_zero && p == q && g.delta2() > 0 {
        let flipped = g.flip(c);
        if flipped.bm.is_empty() {
            return Ok(result);
        }
        let slater2 = expand_g_impl(c, &flipped, false, allow_hyper, false)?;
        if slater2 == flipped.expr(c)? {
            return Ok(result);
        }
        let hypers = |e: &Expr| {
            crate::traverse::post_order(std::slice::from_ref(e))
                .iter()
                .filter(|n| matches!(n.node(), Node::Func(Func::Hyper, _)))
                .count()
        };
        let w1 = (hypers(&result), c.count_ops(&result));
        let w2 = (hypers(&slater2), c.count_ops(&slater2));
        if w1.0.min(w2.0) <= 1 {
            return Ok(if w1 < w2 { result } else { slater2 });
        }
    }
    Ok(result)
}

/// The end of `_meijergexpand` for a G with p == q and delta <= 0, whose
/// expansion at zero (`slater1`, for |z| < 1) and at infinity (`slater2`,
/// Slater's theorem for 1/z, for |1/z| < 1) differ: the one a decided
/// condition picks, else a Piecewise of both, else the G itself.
fn support_choice(
    c: &Context,
    g: &G,
    original: &G,
    slater1: Expr,
    z: &Expr,
    allow_hyper: bool,
) -> Result<Expr> {
    let lt1 = |e: Expr| {
        c.relational(
            Compound::StrictLessThan,
            &c.func_(Func::Abs, vec![e]),
            &c.one(),
        )
    };
    let cond1 = lt1(z.clone())?;
    let cond2 = lt1(c.div_(&c.one(), z))?;
    let is_true = |e: &Expr| matches!(e.node(), Node::Special(Special::True));
    let is_false = |e: &Expr| matches!(e.node(), Node::Special(Special::False));
    let slater1 = if is_false(&cond1) { c.zero() } else { slater1 };
    let flipped = g.flip(c);
    let slater2 = if is_false(&cond2) || flipped.bm.is_empty() {
        // do_slater's (0, False), or an empty sum of residues
        c.zero()
    } else {
        let r = expand_g_impl(c, &flipped, false, allow_hyper, false)?;
        if r == flipped.expr(c)? {
            return original.expr(c);
        }
        r
    };
    let hypers = |e: &Expr| {
        crate::traverse::post_order(std::slice::from_ref(e))
            .iter()
            .filter(|n| matches!(n.node(), Node::Func(Func::Hyper, _)))
            .count()
    };
    let weight = |e: &Expr, cond: &Expr| {
        let mut c0 = if is_true(cond) {
            0
        } else if is_false(cond) {
            1
        } else {
            2
        };
        if super::super::has_node(e, |n| {
            matches!(
                n.node(),
                Node::Special(
                    Special::Infinity
                        | Special::NegativeInfinity
                        | Special::ComplexInfinity
                        | Special::NaN
                )
            )
        }) {
            c0 = 3;
        }
        (c0, hypers(e) as i64, c.count_ops(e))
    };
    let w1 = weight(&slater1, &cond1);
    let w2 = weight(&slater2, &cond2);
    if w1.min(w2) <= (0, 1, i64::MAX) {
        return Ok(if w1 < w2 { slater1 } else { slater2 });
    }
    let g0 = original.expr(c)?;
    let pw = c.piecewise(
        vec![(slater1, cond1), (slater2, cond2), (g0.clone(), truth(c))],
        true,
    );
    if w1.0.max(w2.0) <= 1 && w1.1.max(w2.1) <= 1 {
        return Ok(pw);
    }
    if has_hyper(&pw) && !allow_hyper {
        return Ok(g0);
    }
    Ok(pw)
}

/// `_mod1(x)`: `Mod(x, 1)` of a number, else of its numeric term.
fn mod1(c: &Context, x: &Expr) -> Expr {
    if x.as_number().is_some() {
        return c.func_(Func::Mod, vec![x.clone(), c.one()]);
    }
    let (k, rest) = c.as_coeff_add(x);
    c.add_(vec![c.func_(Func::Mod, vec![k.expr(c), c.one()]), rest])
}

/// The buckets of `compute_buckets` (by `_mod1`, in order of first
/// appearance), each sorted by `x - x0`; `None` when that isn't a number.
fn buckets(c: &Context, params: &[Expr]) -> Option<Vec<(Expr, Vec<Expr>)>> {
    let mut out: Vec<(Expr, Vec<Expr>)> = vec![];
    for x in params {
        let m = mod1(c, x);
        match out.iter_mut().find(|(k, _)| *k == m) {
            Some((_, v)) => v.push(x.clone()),
            None => out.push((m, vec![x.clone()])),
        }
    }
    for (_, items) in &mut out {
        let x0 = items[0].clone();
        let mut keyed = vec![];
        for x in items.iter() {
            let d = c.sub_(x, &x0).as_number()?.to_big_rational()?;
            keyed.push((d, x.clone()));
        }
        keyed.sort_by(|a, b| a.0.cmp(&b.0));
        *items = keyed.into_iter().map(|(_, x)| x).collect();
    }
    Some(out)
}

/// The colliding-pole part of `do_slater` for the bucket `pbm` of `bm`
/// (and `pap`, the same bucket of `ap`): minus the residues of the
/// Mellin-Barnes integrand at the first `lu` poles, and the series from
/// the pole `b_ + lu` on. `None` when the residues can't be computed.
fn colliding(
    c: &Context,
    g: &G,
    pbm: &[Expr],
    pap: &[Expr],
    z: &Expr,
    allow_hyper: bool,
) -> Result<Option<Expr>> {
    let b_ = &pbm[0];
    let ki: Vec<Expr> = pbm[1..].iter().map(|b| c.sub_(b, b_)).collect();
    let u = ki.len();
    let li: Vec<Expr> = pap[..(u + 1).min(pap.len())]
        .iter()
        .map(|a| c.sub_(a, b_))
        .collect();
    let mut bo = g.bm.clone();
    for b in pbm {
        if let Some(i) = bo.iter().position(|x| x == b) {
            bo.remove(i);
        }
    }
    let mut ao = g.ap.clone();
    for a in &pap[..u.min(pap.len())] {
        if let Some(i) = ao.iter().position(|x| x == a) {
            ao.remove(i);
        }
    }
    let Some(lu) = li.last().cloned() else {
        return Ok(None);
    };
    let Some(lun) = integer(&lu).filter(|n| *n >= 0) else {
        return Ok(None);
    };
    let di: Vec<Expr> = li.iter().zip(&ki).map(|(l, k)| c.sub_(l, k)).collect();
    // We now compute the residues at the poles
    let s = c.dummy(Some("s"), &[], None)?;
    // do_slater's residues are of z**s at a Dummy z, which the argument
    // replaces afterwards (a polar argument's power would otherwise
    // become an exp_polar of s).
    let zd = c.dummy(Some("z"), &[], None)?;
    let gamma = |e: Expr| c.func_(Func::Gamma, vec![e]);
    let mut num = vec![c.pow_(&zd, &s)];
    let mut den = vec![];
    for b in &g.bm {
        num.push(gamma(c.sub_(b, &s)));
    }
    for a in &g.an {
        num.push(gamma(c.add_(vec![c.one(), c.neg_(a), s.clone()])));
    }
    for b in &g.bq {
        den.push(gamma(c.add_(vec![c.one(), c.neg_(b), s.clone()])));
    }
    for a in &g.ap {
        den.push(gamma(c.sub_(a, &s)));
    }
    let integrand = c.expand_func(&c.div_(&c.mul_(num), &c.mul_(den)), true)?;
    let mut res = vec![];
    for r in 0..lun {
        let at = c.add_(vec![b_.clone(), c.int(r)]);
        match c.residue(&integrand, &s, &at) {
            Ok(v) => res.push(c.neg_(&c.subs_(&v, &zd, z)?)),
            Err(crate::error::Error::NotImplemented(_)) => return Ok(None),
            Err(e) => return Err(e),
        }
    }
    // Now the hypergeometric term.
    let au = c.add_(vec![b_.clone(), lu.clone()]);
    let sign = (ao.len() + bo.len() + 1) % 2;
    let sign = c.polar_lift_(&c.int(if sign == 0 { 1 } else { -1 }));
    let arg = c.mul_(vec![sign, z.clone()]);
    let mut nap: Vec<Expr> =
        g.an.iter()
            .chain(&g.ap)
            .map(|a| c.add_(vec![c.one(), au.clone(), c.neg_(a)]))
            .collect();
    nap.push(c.one());
    let nbq: Vec<Expr> =
        g.bm.iter()
            .chain(&g.bq)
            .map(|b| c.add_(vec![c.one(), au.clone(), c.neg_(b)]))
            .collect();
    let h = c.hyper_new(&nap, &nbq, &arg, true)?;
    let h = match expand_hyper(c, &h) {
        Err(crate::error::Error::Unsupported(_)) if allow_hyper => h,
        result => result?,
    };
    let hyp = c.mul_(vec![c.pow_(z, &au), h]);
    let mut cc = vec![c.div_(
        &c.pow_(&c.int(-1), &lu),
        &c.func_(Func::Factorial, vec![lu.clone()]),
    )];
    for i in 0..u.min(li.len()) {
        cc.push(c.div_(
            &c.pow_(&c.int(-1), &di[i]),
            &c.func_(
                Func::RisingFactorial,
                vec![c.add_(vec![c.sub_(&lu, &li[i]), c.one()]), di[i].clone()],
            ),
        ));
    }
    for a in &g.an {
        cc.push(gamma(c.add_(vec![c.one(), c.neg_(a), au.clone()])));
    }
    for b in &bo {
        cc.push(gamma(c.sub_(b, &au)));
    }
    let mut cden = vec![];
    for a in &ao {
        cden.push(gamma(c.sub_(a, &au)));
    }
    for b in &g.bq {
        cden.push(gamma(c.add_(vec![c.one(), c.neg_(b), au.clone()])));
    }
    let cterm = c.div_(&c.mul_(cc), &c.mul_(cden));
    res.push(c.mul_(vec![cterm, hyp]));
    Ok(Some(c.add_(res)))
}

/// Missing non-elementary seeds needed by the integration-owned Slater
/// expansion. These identities are generic in their parameters, not rules
/// keyed to particular integrands.
fn expand_hyper(c: &Context, h: &Expr) -> Result<Expr> {
    let Node::Func(Func::Hyper, args) = h.node() else {
        return Ok(h.clone());
    };
    let (ap, bq, z) = crate::build::hyper_node::hyper_parts(args);
    // Hyperexpand's polar argument symbols must not retain real assumptions:
    // constructing sqrt(c**2) too early would introduce Abs(c) and lose the
    // integration contour's sign. Hold argument symbols until denesting.
    let mut forward = crate::hash::ExprMap::default();
    let mut back = crate::hash::ExprMap::default();
    for s in c.free_symbols(z) {
        let d = c.dummy(Some("z"), &[], None)?;
        forward.insert(s.clone(), d.clone());
        back.insert(d, s);
    }
    let z = c.xreplace_one(z, &forward);
    let held = c.hyper_new(ap, bq, &z, true)?;
    let result = expand_hyper_inner(c, &held)?;
    let result = super::rewrite::normalize(c, &result)?;
    Ok(c.xreplace_one(&result, &back))
}
fn expand_hyper_inner(c: &Context, h: &Expr) -> Result<Expr> {
    let Node::Func(Func::Hyper, args) = h.node() else {
        return Ok(h.clone());
    };
    let (ap, bq, z) = crate::build::hyper_node::hyper_parts(args);
    if ap.len() == 2 && bq.len() == 1 && z.is_one() {
        let gamma = |v| c.func_(Func::Gamma, vec![v]);
        return Ok(c.div_(
            &c.mul_(vec![
                gamma(bq[0].clone()),
                gamma(c.sub_(&c.sub_(&bq[0], &ap[0]), &ap[1])),
            ]),
            &c.mul_(vec![
                gamma(c.sub_(&bq[0], &ap[0])),
                gamma(c.sub_(&bq[0], &ap[1])),
            ]),
        ));
    }
    let missing_basis = match c.hyperexpand_hyper(ap, bq, z) {
        Ok(r) => return Ok(r),
        Err(crate::error::Error::Unsupported(message)) => message
            .contains("non-elementary formula")
            .then_some(crate::error::Error::Unsupported(message)),
        Err(crate::error::Error::NotImplemented(message)) => {
            Some(crate::error::Error::NotImplemented(message))
        }
        Err(e) => return Err(e),
    };
    let lower = |a: &Expr| -> Result<Expr> {
        let w = super::rewrite::polar_numbers(c, &c.neg_(z))?;
        Ok(c.div_(
            &c.mul_(vec![
                a.clone(),
                c.func_(Func::Lowergamma, vec![a.clone(), w.clone()]),
            ]),
            &c.pow_(&w, a),
        ))
    };
    if ap.len() == 1 && bq.len() == 1 && bq[0] == c.add_(vec![ap[0].clone(), c.one()]) {
        return if ap[0].is_one() {
            c.expand_hints(
                &lower(&ap[0])?,
                &crate::build::expand::Hints {
                    deep: false,
                    ..Default::default()
                },
            )
        } else {
            lower(&ap[0])
        };
    }
    if ap.len() == 2 && bq.len() == 2 && ap.contains(&c.mj_rat(1, 2)) {
        let a = &ap[0];
        let b = &ap[1];
        let mut expected = vec![
            c.add_(vec![a.clone(), c.one()]),
            c.add_(vec![b.clone(), c.one()]),
        ];
        crate::order::ordered(&mut expected);
        if expected == bq && a != b {
            return Ok(c.div_(
                &c.sub_(
                    &c.mul_(vec![b.clone(), lower(a)?]),
                    &c.mul_(vec![a.clone(), lower(b)?]),
                ),
                &c.sub_(b, a),
            ));
        }
    }
    if ap.len() == 1 && bq.len() == 1 && ap[0].is_one() {
        // Kummer transformation, followed by the lowergamma seed.
        let a = c.sub_(&bq[0], &c.one());
        let h = c.hyper_new(&[a], bq, &c.neg_(z), true)?;
        return Ok(c.mul_(vec![
            c.func_(Func::Exp, vec![z.clone()]),
            expand_hyper(c, &h)?,
        ]));
    }
    // Fresnel seeds (the elementary quartic hypergeometric series).
    if ap.len() == 1 && bq.len() == 2 {
        let sine = ap[0] == c.mj_rat(3, 4) && bq == [c.mj_rat(3, 2), c.mj_rat(7, 4)];
        let cosine = ap[0] == c.mj_rat(1, 4) && bq == [c.mj_rat(1, 2), c.mj_rat(5, 4)];
        if sine || cosine {
            let w = super::rewrite::polar_numbers(c, &c.neg_(z))?;
            let t = c.div_(
                &c.mul_(vec![c.int(2), c.pow_(&w, &c.mj_rat(1, 4))]),
                &c.pow_(&c.special(Special::Pi), &c.mj_rat(1, 2)),
            );
            let f = c.func_(
                if sine { Func::Fresnels } else { Func::Fresnelc },
                vec![t.clone()],
            );
            return Ok(if sine {
                c.div_(
                    &c.mul_(vec![c.int(6), f]),
                    &c.mul_(vec![c.special(Special::Pi), c.pow_(&t, &c.int(3))]),
                )
            } else {
                c.div_(&f, &t)
            });
        }
    }
    if ap.len() == 1 && ap[0].is_one() && bq.len() == 2 && bq.contains(&c.int(2)) {
        let other = if bq[0] == c.int(2) { &bq[1] } else { &bq[0] };
        let bm1 = c.sub_(other, &c.one());
        if !bm1.is_zero() {
            let h = c.hyper_new(&[], std::slice::from_ref(&bm1), z, true)?;
            return Ok(c.div_(
                &c.mul_(vec![bm1, c.sub_(&expand_hyper(c, &h)?, &c.one())]),
                z,
            ));
        }
    }
    if ap.is_empty() && bq.len() == 1 {
        let b = &bq[0];
        let order = c.sub_(b, &c.one());
        let w = super::rewrite::polar_numbers(c, z)?;
        let root = c.pow_(&w, &c.mj_rat(1, 2));
        let bessel = c.func_(
            Func::Besseli,
            vec![order.clone(), c.mul_(vec![c.int(2), root])],
        );
        return Ok(c.mul_(vec![
            c.func_(Func::Gamma, vec![b.clone()]),
            c.pow_(&w, &c.div_(&c.neg_(&order), &c.int(2))),
            bessel,
        ]));
    }

    // No suitable formula is different from an unavailable recognized
    // basis: SymPy keeps an unrecognized Hyper, including generic cosine
    // Mellin parameters. The enclosing G's completion rule decides whether
    // the residual series can be returned.
    // A recognized but unavailable special-function basis must not leak a
    // partial hypergeometric answer through the public exact dispatcher.
    if let Some(error) = missing_basis {
        return Err(error);
    }
    Ok(h.clone())
}

// SymPy accepts one residual Hyper when a Slater sum holds throughout
// the connected domain, but not a partial multi-series/Piecewise answer.
fn completed_g(original: &Expr, expanded: Expr, allow_one: bool) -> Option<Expr> {
    if expanded == *original {
        return None;
    }
    let mut counts: crate::hash::ExprMap<u8> = crate::hash::ExprMap::default();
    for node in crate::traverse::post_order(std::slice::from_ref(&expanded)) {
        let count = node.args().iter().fold(
            u8::from(matches!(node.node(), Node::Func(Func::Hyper, _))),
            |total, arg| total.saturating_add(counts[arg]).min(2),
        );
        counts.insert(node, count);
    }
    if counts[&expanded] > u8::from(allow_one) {
        None
    } else {
        Some(expanded)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MeijerExpandContext {
    /// Integration-owned G expansion, with unsupported coverage explicit.
    fn meijer_hyperexpand(&self, e: &Expr) -> Result<Expr>;
}

impl MeijerExpandContext for crate::Context {
    fn meijer_hyperexpand(&self, e: &Expr) -> Result<Expr> {
        self.check(e)?;
        self.replace_bottom_up(e, &mut |n| self.meijer_hyperexpand_node(n))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MeijerExpandContextInternal {
    /// Expand one G node. Shared walkers call this directly rather than
    /// launching a second subtree traversal at each G node.
    fn meijer_hyperexpand_node(&self, e: &Expr) -> Result<Option<Expr>>;
}

impl MeijerExpandContextInternal for crate::Context {
    fn meijer_hyperexpand_node(&self, e: &Expr) -> Result<Option<Expr>> {
        let Some(g) = G::from_expr(e) else {
            return Ok(None);
        };
        let p = g.an.len() + g.ap.len();
        let q = g.bm.len() + g.bq.len();
        if p == q && g.delta2() <= 0 {
            // Disconnected contour domains must not become an unconditional
            // Slater sum. Compute each side once and retain the boundary G.
            let inside = if g.bm.is_empty() {
                self.zero()
            } else {
                expand_g_impl(self, &g, false, true, false)?
            };
            let inverse = g.flip(self);
            let outside = if inverse.bm.is_empty() {
                self.zero()
            } else {
                expand_g_impl(self, &inverse, false, true, false)?
            };
            // SymPy selects its shorter continued value at the positive
            // unit point. For finite numeric branches this is unambiguous;
            // other unit-circle cases retain the contour-valued fallback.
            if g.argument.is_one()
                && g.delta2() == 0
                && inside.as_number().is_some()
                && outside.as_number().is_some()
            {
                return Ok(Some(
                    if self.count_ops(&inside) < self.count_ops(&outside) {
                        inside
                    } else {
                        outside
                    },
                ));
            }
            let mut pairs = Vec::with_capacity(3);
            let abs = self.func_(Func::Abs, vec![g.argument.clone()]);
            if inside != g.expr(self)? {
                pairs.push((
                    inside,
                    self.relational(Compound::StrictLessThan, &abs, &self.one())?,
                ));
            }
            if outside != inverse.expr(self)? {
                let invabs = self.div_(&self.one(), &abs);
                pairs.push((
                    outside,
                    self.relational(Compound::StrictLessThan, &invabs, &self.one())?,
                ));
            }
            if pairs.is_empty() {
                return Ok(None);
            }
            pairs.push((e.clone(), self.special(Special::True)));
            let result = self.piecewise(pairs, true);
            return Ok(completed_g(e, result, false));
        }
        // Global hyperexpand uses the lowergamma/erf representation; the
        // integration kernel deliberately keeps uppergamma/erfc tails instead.
        if g.an.is_empty() && g.ap.len() == 1 && g.bm.len() == 2 && g.bq.is_empty() {
            for (i, b) in g.bm.iter().enumerate() {
                if g.ap[0] == self.add_(vec![b.clone(), self.one()]) {
                    let rho = self.sub_(&g.bm[1 - i], b);
                    let body = self.sub_(
                        &self.func_(Func::Gamma, vec![rho.clone()]),
                        &self.func_(Func::Lowergamma, vec![rho, g.argument.clone()]),
                    );
                    return Ok(completed_g(
                        e,
                        self.mul_(vec![self.pow_(&g.argument, b), body]),
                        true,
                    ));
                }
            }
        }
        let r = expand_g_impl(self, &g, true, true, false)?;
        Ok(completed_g(e, r, true))
    }
}
