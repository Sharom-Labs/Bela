use super::*;

// ---- subgroups and series ----

method!(CENTER, "center", [], |ctx, a| {
    let st = this(ctx, a)?;
    let gens = st.borrow_mut().g.center().map_err(cerr)?;
    new_group(ctx, gens)
});

method!(
    CENTRALIZER,
    "centralizer",
    [pos("other", Ty::Any)],
    |ctx, a| {
        let st = this(ctx, a)?;
        let Some((_, o)) = as_group(ctx, &a.value(1))? else {
            return Ok(Value::None);
        };
        match st.with_two(&o, |x, y| x.centralizer(y)).map_err(cerr)? {
            Some(c) => group_value(ctx, c),
            None => Ok(a.value(0)),
        }
    }
);

method!(
    NORMAL_CLOSURE,
    "normal_closure",
    [pos("other", Ty::Any), opt("k", Ty::Any, Lit::Int(10))],
    |ctx, a| {
        let st = this(ctx, a)?;
        let Some((other, o)) = as_group(ctx, &a.value(1))? else {
            return Ok(Value::None);
        };
        let k = py_usize(ctx, &a.value(2))?;
        let og = o.snapshot();
        let mut rng = HostRand::new(ctx);
        let r = st.with_callbacks(|g| g.normal_closure(&og, k, &mut rng))
            .map_err(|e| rng.fail(e))?;
        match r {
            Some(z) => group_value(ctx, z),
            None => Ok(other),
        }
    }
);

method!(
    COMMUTATOR,
    "commutator",
    [pos("G", Ty::Any), pos("H", Ty::Any)],
    |ctx, a| {
        let st = this(ctx, a)?;
        let g = group_ref(ctx, &a.value(1))?.snapshot();
        let h = group_ref(ctx, &a.value(2))?.snapshot();
        let mut rng = HostRand::new(ctx);
        let r = st.with_callbacks(|receiver| receiver.commutator(&g, &h, &mut rng))
            .map_err(|e| rng.fail(e))?;
        group_value(ctx, r)
    }
);

method!(DERIVED_SUBGROUP, "derived_subgroup", [], |ctx, a| {
    let st = this(ctx, a)?;
    let mut rng = HostRand::new(ctx);
    let r = st.with_callbacks(|g| g.derived_subgroup(&mut rng))
        .map_err(|e| rng.fail(e))?;
    group_value(ctx, r)
});

method!(DERIVED_SERIES, "derived_series", [], |ctx, a| {
    let st = this(ctx, a)?;
    let mut rng = HostRand::new(ctx);
    let rest = st.with_callbacks(|g| g.derived_series(&mut rng))
        .map_err(|e| rng.fail(e))?;
    groups(ctx, a.value(0), rest)
});

method!(
    LOWER_CENTRAL_SERIES,
    "lower_central_series",
    [],
    |ctx, a| {
        let st = this(ctx, a)?;
        let mut rng = HostRand::new(ctx);
        let rest = st.with_callbacks(|g| g.lower_central_series(&mut rng))
            .map_err(|e| rng.fail(e))?;
        groups(ctx, a.value(0), rest)
    }
);

method!(COMPOSITION_SERIES, "composition_series", [], |ctx, a| {
    let st = this(ctx, a)?;
    let mut rng = HostRand::new(ctx);
    let r = st.with_callbacks(|g| g.composition_series(&mut rng))
        .map_err(|e| rng.fail(e))?;
    match r {
        Some(series) => {
            let mut it = series.into_iter();
            it.next();
            groups(ctx, a.value(0), it.collect())
        }
        None => Err(NativeError::Core(bela_core::Error::NotImplemented(
            "Group should be solvable".into(),
        ))),
    }
});

method!(ABELIAN_INVARIANTS, "abelian_invariants", [], |ctx, a| {
    let st = this(ctx, a)?;
    let mut rng = HostRand::new(ctx);
    let r = st.with_callbacks(|g| g.abelian_invariants(&mut rng))
        .map_err(|e| rng.fail(e))?;
    Ok(Value::List(r.into_iter().map(big).collect()))
});

method!(
    SYLOW_SUBGROUP,
    "sylow_subgroup",
    [pos("p", Ty::Any)],
    |ctx, a| {
        let st = this(ctx, a)?;
        let p = py_int(ctx, &a.value(1))?;
        let mut rng = HostRand::new(ctx);
        let r = st.with_callbacks(|g| g.sylow_subgroup(&p, &mut rng))
            .map_err(|e| rng.fail(e))?;
        match r {
            Some(s) => group_value(ctx, s),
            None => Ok(a.value(0)),
        }
    }
);

method!(SUBGROUP, "subgroup", [pos("gens", Ty::Any)], |ctx, a| {
    let st = this(ctx, a)?;
    let mut gens = Vec::new();
    for g in items(ctx, &a.value(1))? {
        let Some(p) = try_af(ctx, &g)? else {
            return Err(type_error(format!(
                "A PermutationGroup contains only Permutations as elements, not elements of type {}",
                ctx.host.to_str(&ctx.host.class_of(&g)?)?
            )));
        };
        if !st.borrow_mut().g.contains(&p, true).map_err(cerr)? {
            return Err(value_error(
                "The group does not contain the supplied generators",
            ));
        }
        gens.push(p);
    }
    constructed(ctx, gens)
});

method!(
    SUBGROUP_SEARCH,
    "subgroup_search",
    [
        pos("prop", Ty::Any),
        opt("base", Ty::Any, Lit::None),
        opt("strong_gens", Ty::Any, Lit::None),
        opt("tests", Ty::Any, Lit::None),
        opt("init_subgroup", Ty::Any, Lit::None),
    ],
    |ctx, a| {
        let st = this(ctx, a)?;
        let prop_f = a.value(1);
        let degree = st.borrow().g.degree;
        let base = match a.value(2) {
            Value::None => None,
            v => Some(points_below(ctx, &v, degree)?),
        };
        let sg = match a.value(3) {
            Value::None => None,
            v => Some(afs_of_degree(ctx, &v, degree)?),
        };
        let tests_f = match a.value(4) {
            Value::None => None,
            v => Some(items(ctx, &v)?),
        };
        let init = match a.value(5) {
            Value::None => None,
            v => Some(group_ref(ctx, &v)?.snapshot()),
        };
        let error: RefCell<Option<NativeError>> = RefCell::new(None);
        let fail = |e: NativeError| {
            error.borrow_mut().get_or_insert(e);
            bela_combinatorics::Error::value("callback failed")
        };
        let mut prop = |g: &[usize]| -> bela_combinatorics::Result<bool> {
            let p = perm(ctx, g).map_err(fail)?;
            let r = ctx.host.call(&prop_f, vec![p]).map_err(fail)?;
            ctx.truthy(&r).map_err(fail)
        };
        let tests: Option<Vec<Test<'_>>> = tests_f.map(|fs| {
            fs.into_iter()
                .map(|f| {
                    let fail = &fail;
                    Box::new(move |cw: &[Af]| -> bela_combinatorics::Result<bool> {
                        let words = perms(ctx, cw).map_err(fail)?;
                        let r = ctx.host.call(&f, vec![words]).map_err(fail)?;
                        ctx.truthy(&r).map_err(fail)
                    }) as Test<'_>
                })
                .collect()
        });
        let bsgs = match (base, sg) {
            (Some(b), Some(s)) => Some((b, s)),
            _ => None,
        };
        // The callbacks may use the group, so its state is not locked
        // meanwhile.
        let r = st.snapshot().subgroup_search(&mut prop, bsgs, tests, init);
        match r {
            Ok(found) => group_value(ctx, found),
            Err(e) => Err(error.borrow_mut().take().unwrap_or_else(|| cerr(e))),
        }
    }
);
