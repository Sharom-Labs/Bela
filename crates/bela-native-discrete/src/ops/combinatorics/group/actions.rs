use super::*;

method!(
    ORBIT,
    "orbit",
    [
        pos("alpha", Ty::Any),
        opt("action", Ty::Any, Lit::Str("tuples"))
    ],
    |ctx, a| {
        let st = this(ctx, a)?;
        let (d, gens) = degree_gens(&st);
        let alpha = a.value(1);
        let point_set = |o: Vec<usize>| Value::Set(o.into_iter().map(int).collect());
        // `_orbit`: `used = [False]*degree; used[el] = True` for a union,
        // `gen[x]` of each point for tuples and sets (Python's IndexError).
        let index_error =
            |m: &str| -> crate::error::NativeError { bela_core::Error::Index(m.into()).into() };
        if !matches!(
            alpha,
            Value::List(_) | Value::Tuple(_) | Value::Set(_) | Value::FrozenSet(_)
        ) {
            let p = py_usize(ctx, &alpha)?;
            if p >= d {
                return Err(index_error("list assignment index out of range"));
            }
            return Ok(point_set(orbits::orbit(d, &gens, p)));
        }
        let pts = usize_list(ctx, &alpha)?;
        let action = text(ctx, &a.value(2)).unwrap_or_default();
        if pts.len() == 1 || action == "union" {
            if pts.iter().any(|&p| p >= d) {
                return Err(index_error("list assignment index out of range"));
            }
            return Ok(point_set(orbits::orbit_union(d, &gens, &pts)));
        }
        if matches!(action.as_str(), "tuples" | "sets")
            && let Some(g) = gens.first()
            && pts.iter().any(|&p| p >= g.len())
        {
            return Err(index_error("list index out of range"));
        }
        let orb = match action.as_str() {
            "tuples" => orbits::orbit_tuples(&gens, &pts),
            "sets" => orbits::orbit_sets(&gens, &pts),
            _ => return Ok(Value::None),
        };
        Ok(Value::Set(
            orb.iter()
                .map(|t| Value::Tuple(t.iter().map(|&x| int(x)).collect()))
                .collect(),
        ))
    }
);

method!(
    ORBITS,
    "orbits",
    [opt("rep", Ty::Any, Lit::Bool(false))],
    |ctx, a| {
        let (d, gens) = degree_gens(&this(ctx, a)?);
        Ok(sets(orbits::orbits(d, &gens)))
    }
);

method!(
    ORBIT_REP,
    "orbit_rep",
    [
        pos("alpha", Ty::Any),
        pos("beta", Ty::Any),
        opt("schreier_vector", Ty::Any, Lit::None),
    ],
    |ctx, a| {
        let (d, gens) = degree_gens(&this(ctx, a)?);
        let sv = match a.value(3) {
            // `v[alpha] = -1`: Python's indexing.
            Value::None => {
                let alpha = py_index(ctx, &a.value(1), d, true)?;
                orbits::schreier_vector_checked(d, &gens, alpha).map_err(cerr)?
            }
            v => opt_i64s(ctx, &v)?,
        };
        let beta_signed = py_i64(ctx, &a.value(2))?;
        if beta_signed < 0 {
            // `schreier_vector[beta]` counts from the end, but the walk's
            // `gens[k].index(beta)` finds no negative point.
            let b = py_index(ctx, &a.value(2), sv.len(), false)?;
            return match sv[b] {
                None => Ok(Value::Bool(false)),
                Some(-1) => perm(ctx, &(0..d).collect::<Vec<_>>()),
                Some(_) => Err(NativeError::Core(bela_core::Error::InvalidArgument(
                    format!("{beta_signed} is not in list"),
                ))),
            };
        }
        let beta = py_usize(ctx, &a.value(2))?;
        match orbits::orbit_rep_checked(d, &gens, beta, &sv).map_err(cerr)? {
            Some(p) => perm(ctx, &p),
            None => Ok(Value::Bool(false)),
        }
    }
);

method!(
    ORBIT_TRANSVERSAL,
    "orbit_transversal",
    [
        pos("alpha", Ty::Any),
        opt("pairs", Ty::Any, Lit::Bool(false))
    ],
    |ctx, a| {
        let (d, gens) = degree_gens(&this(ctx, a)?);
        // `used[alpha] = True`: Python's indexing (a negative point is its
        // place from the end, listed as given).
        let alpha = py_index(ctx, &a.value(1), d, true)?;
        let pairs = flag(ctx, a, 2)?;
        let mut out = Vec::new();
        for (i, (p, u, _)) in orbits::orbit_transversal(d, &gens, alpha)
            .into_iter()
            .enumerate()
        {
            let u = perm(ctx, &u)?;
            out.push(if pairs {
                let p = if i == 0 {
                    Value::int(py_i64(ctx, &a.value(1))?)
                } else {
                    int(p)
                };
                Value::Tuple(vec![p, u])
            } else {
                u
            });
        }
        Ok(Value::List(out))
    }
);

method!(
    SCHREIER_VECTOR,
    "schreier_vector",
    [pos("alpha", Ty::Any)],
    |ctx, a| {
        let (d, gens) = degree_gens(&this(ctx, a)?);
        let alpha = py_usize(ctx, &a.value(1))?;
        Ok(opt_i64s_value(
            &orbits::schreier_vector_checked(d, &gens, alpha).map_err(cerr)?,
        ))
    }
);

method!(
    STABILIZER,
    "stabilizer",
    [pos("alpha", Ty::Any)],
    |ctx, a| {
        let (d, gens) = degree_gens(&this(ctx, a)?);
        let alpha = py_usize(ctx, &a.value(1))?;
        new_group(
            ctx,
            orbits::stabilizer_checked(d, &gens, alpha).map_err(cerr)?,
        )
    }
);

method!(
    POINTWISE_STABILIZER,
    "pointwise_stabilizer",
    [
        pos("points", Ty::Any),
        opt("incremental", Ty::Any, Lit::Bool(true)),
    ],
    |ctx, a| {
        let st = this(ctx, a)?;
        let points = usize_list(ctx, &a.value(1))?;
        let (d, mut gens) = degree_gens(&st);
        // A point past the degree indexes past the orbits (SymPy's
        // IndexError; was a panic).
        if points.iter().any(|&p| p >= d) {
            return Err(NativeError::Core(bela_core::Error::Index(
                "list assignment index out of range".into(),
            )));
        }
        if flag(ctx, a, 2)? {
            let r = st.borrow().g.schreier_sims_incremental(&points, None);
            let mut stab: Vec<Af> = r
                .strong_gens
                .into_iter()
                .filter(|g| points.iter().all(|&p| g[p] == p))
                .collect();
            if stab.is_empty() {
                stab.push((0..d).collect());
            }
            new_group(ctx, stab)
        } else {
            for x in points {
                gens = orbits::stabilizer(d, &gens, x);
            }
            new_group(ctx, gens)
        }
    }
);

method!(
    MINIMAL_BLOCK,
    "minimal_block",
    [pos("points", Ty::Any)],
    |ctx, a| {
        let st = this(ctx, a)?;
        // Reading the argument may need this very group (`G.minimal_block(G)`).
        let degree = st.borrow().g.degree;
        let points = points_below(ctx, &a.value(1), degree)?;
        Ok(opt_list(st.borrow_mut().g.minimal_block(&points)))
    }
);

method!(
    MINIMAL_BLOCKS,
    "minimal_blocks",
    [opt("randomized", Ty::Any, Lit::Bool(true))],
    |ctx, a| {
        let st = this(ctx, a)?;
        let randomized = flag(ctx, a, 1)?;
        let mut rng = HostRand::new(ctx);
        let r = st.with_callbacks(|g| g.minimal_blocks(randomized, &mut rng))
            .map_err(|e| rng.fail(e))?;
        Ok(match r {
            Some(b) => int_lists(&b),
            None => Value::Bool(false),
        })
    }
);
