use super::*;

// ---- stabilizer chains and random elements ----

method!(SCHREIER_SIMS, "schreier_sims", [], |ctx, a| {
    this(ctx, a)?.borrow_mut().g.schreier_sims();
    Ok(Value::None)
});

method!(
    SCHREIER_SIMS_INCREMENTAL,
    "schreier_sims_incremental",
    [
        opt("base", Ty::Any, Lit::None),
        opt("gens", Ty::Any, Lit::None),
        opt("slp_dict", Ty::Any, Lit::Bool(false)),
    ],
    |ctx, a| {
        let st = this(ctx, a)?;
        let base = match a.value(1) {
            Value::None => Vec::new(),
            v => usize_list(ctx, &v)?,
        };
        let degree = st.borrow().g.degree;
        let gens = match a.value(2) {
            Value::None => None,
            v => Some(afs_of_degree(ctx, &v, degree)?),
        };
        // Past the trivial group's early return, every base point reaches
        // `_orbit_transversal`'s `used[alpha] = True`.
        {
            let g = &st.borrow().g;
            let given = gens.as_deref().unwrap_or(&g.gens);
            let trivial = given.len() == 1 && given[0].iter().enumerate().all(|(i, &x)| i == x);
            if !trivial && base.iter().any(|&b| b >= g.degree) {
                return Err(
                    bela_core::Error::Index("list assignment index out of range".into()).into(),
                );
            }
        }
        let r = st
            .borrow()
            .g
            .schreier_sims_incremental(&base, gens.as_deref());
        let mut out = vec![ints(&r.base), perms(ctx, &r.strong_gens)?];
        if flag(ctx, a, 3)? {
            let mut d = Vec::new();
            for (k, w) in r.slp.items() {
                d.push((perm(ctx, k)?, perms(ctx, w)?));
            }
            out.push(Value::Dict(d));
        }
        Ok(Value::Tuple(out))
    }
);

method!(
    BASESWAP,
    "baseswap",
    [
        pos("base", Ty::Any),
        pos("strong_gens", Ty::Any),
        pos("pos", Ty::Any),
        opt("randomized", Ty::Any, Lit::Bool(false)),
        opt("transversals", Ty::Any, Lit::None),
        opt("basic_orbits", Ty::Any, Lit::None),
        opt("strong_gens_distr", Ty::Any, Lit::None),
    ],
    |ctx, a| {
        let st = this(ctx, a)?;
        let degree = st.borrow().g.degree;
        let base = points_below(ctx, &a.value(1), degree)?;
        let sg = afs_of_degree(ctx, &a.value(2), degree)?;
        let pos = py_usize(ctx, &a.value(3))?;
        if pos + 1 >= base.len() {
            return Err(index_error());
        }
        let randomized = flag(ctx, a, 4)?;
        let mut rng = HostRand::new(ctx);
        let (b, s) = st.with_callbacks(|g| g.baseswap(&base, &sg, pos, randomized, &mut rng))
            .map_err(|e| rng.fail(e))?;
        Ok(Value::Tuple(vec![ints(&b), perms(ctx, &s)?]))
    }
);

method!(
    RANDOM,
    "random",
    [opt("af", Ty::Any, Lit::Bool(false))],
    |ctx, a| {
        let st = this(ctx, a)?;
        let mut rng = HostRand::new(ctx);
        let p = st.with_callbacks(|g| g.random(&mut rng)).map_err(|e| rng.fail(e))?;
        if flag(ctx, a, 1)? {
            Ok(ints(&p))
        } else {
            perm(ctx, &p)
        }
    }
);

method!(
    RANDOM_PR,
    "random_pr",
    [
        opt("gen_count", Ty::Any, Lit::Int(11)),
        opt("iterations", Ty::Any, Lit::Int(50)),
        opt("_random_prec", Ty::Any, Lit::None),
    ],
    |ctx, a| {
        let st = this(ctx, a)?;
        let gen_count = py_usize(ctx, &a.value(1))?;
        let iterations = py_usize(ctx, &a.value(2))?;
        let prec = match a.value(3) {
            Value::None => None,
            v => Some(pr_step(ctx, &v)?),
        };
        let mut rng = HostRand::new(ctx);
        let p = st.with_callbacks(|g| g.random_pr(gen_count, iterations, prec, &mut rng))
            .map_err(|e| rng.fail(e))?;
        perm(ctx, &p)
    }
);

method!(
    RANDOM_STAB,
    "random_stab",
    [
        pos("alpha", Ty::Any),
        opt("schreier_vector", Ty::Any, Lit::None),
        opt("_random_prec", Ty::Any, Lit::None),
    ],
    |ctx, a| {
        let st = this(ctx, a)?;
        let alpha = py_usize(ctx, &a.value(1))?;
        if alpha >= st.borrow().g.degree {
            return Err(index_error());
        }
        let sv = match a.value(2) {
            Value::None => None,
            v => Some(opt_i64s(ctx, &v)?),
        };
        let prec = match a.value(3) {
            Value::None => None,
            v => Some(af(ctx, &dict_get(ctx, &v, &Value::str("rand"))?)?),
        };
        let mut rng = HostRand::new(ctx);
        let p = st.with_callbacks(|g| g.random_stab(alpha, sv.as_deref(), prec, &mut rng))
            .map_err(|e| rng.fail(e))?;
        perm(ctx, &p)
    }
);

method!(
    MAKE_PERM,
    "make_perm",
    [pos("n", Ty::Any), opt("seed", Ty::Any, Lit::None)],
    |ctx, a| {
        use num_traits::{Signed, ToPrimitive};
        let n = a.value(1);
        let mut seed = a.value(2);
        let count = if ctx.host.is_sequence(&n)? {
            if !seed.is_none() {
                return Err(value_error("If n is a sequence, seed should be None"));
            }
            let count = ctx.host.sequence_len(&n)?;
            seed = n;
            count
        } else {
            let n = ctx
                .host
                .int_optional(&n)?
                .ok_or_else(|| value_error("n must be an integer or a sequence."))?
                .to_big();
            if n.is_negative() {
                0
            } else {
                n.to_usize().ok_or_else(|| {
                    bela_core::Error::Overflow(
                        "Python int too large to convert to C unsigned long".into(),
                    )
                })?
            }
        };
        let sequence = if seed.is_none() {
            None
        } else if matches!(seed, Value::Int(_) | Value::Bool(_))
            || ctx.host.instance_of(&seed, &Value::Class("int".into()))?
        {
            let Value::Random(fresh) = ctx.host.random_new(&seed)? else {
                unreachable!("random_new returns a stream")
            };
            let state = fresh.lock().unwrap_or_else(|e| e.into_inner()).clone();
            ctx.host
                .random_set_state(&Value::Builtin("_sympy_random"), &state)?;
            None
        } else if ctx.host.is_sequence(&seed)? {
            Some(items(ctx, &seed)?.into_iter())
        } else {
            return Err(value_error("_randrange got an unexpected seed"));
        };
        // Draw callbacks can reenter the original group; don't hold its state lock.
        let group = PermGroup::from_gens(this(ctx, a)?.borrow().g.gens.clone());
        let mut rng = SelectionRand {
            ctx,
            sequence,
            error: None,
        };
        let result = group
            .make_perm(count, &mut rng)
            .map_err(|e| rng.error.take().unwrap_or_else(|| cerr(e)))?;
        perm(ctx, &result)
    }
);
