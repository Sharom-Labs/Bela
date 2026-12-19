use super::*;

// ---- comparisons and containment ----

method!(EQUALS, "equals", [pos("other", Ty::Any)], |ctx, a| {
    let Some(o) = try_group(&a.value(1)) else {
        return Ok(Value::Bool(false));
    };
    let st = this(ctx, a)?;
    Ok(Value::Bool(
        st.with_two(&o, |x, y| x.equals(y)).map_err(cerr)?,
    ))
});

method!(
    CONTAINS,
    "contains",
    [pos("g", Ty::Any), opt("strict", Ty::Any, Lit::Bool(true))],
    |ctx, a| {
        let st = this(ctx, a)?;
        let Some(g) = try_af(ctx, &a.value(1))? else {
            return Ok(Value::Bool(false));
        };
        let strict = flag(ctx, a, 2)?;
        Ok(Value::Bool(
            st.borrow_mut().g.contains(&g, strict).map_err(cerr)?,
        ))
    }
);

method!(
    IS_SUBGROUP,
    "is_subgroup",
    [pos("G", Ty::Any), opt("strict", Ty::Any, Lit::Bool(true))],
    |ctx, a| {
        let st = this(ctx, a)?;
        let other = a.value(1);
        let symmetric_degree = match &other {
            Value::Expr(e) => match e.node() {
                Node::Opaque(cls, args) if cls.name() == "SymmetricPermutationGroup" => {
                    args.first()
                }
                _ => None,
            },
            Value::Payload(payload) if super::super::objects::OBJECT.borrow(payload).is_some() => match
                super::super::objects::OBJECT.borrow(payload).expect("combinatorics token")
            {
                super::super::objects::Object::SymmetricPermutationGroup { degree } => Some(degree),
                _ => None,
            },
            _ => None,
        };
        if let Some(deg) = symmetric_degree {
            let degree = st.borrow().g.degree;
            return Ok(Value::Bool(
                bela_core::display::to_str(deg) == degree.to_string(),
            ));
        }
        let Some(o) = try_group(&other) else {
            return Ok(Value::Bool(false));
        };
        let strict = flag(ctx, a, 2)?;
        Ok(Value::Bool(
            st.with_two(&o, |x, y| x.is_subgroup(y, strict)).map_err(cerr)?,
        ))
    }
);

method!(
    IS_NORMAL,
    "is_normal",
    [pos("gr", Ty::Any), opt("strict", Ty::Any, Lit::Bool(true))],
    |ctx, a| {
        let st = this(ctx, a)?;
        let o = group_ref(ctx, &a.value(1))?;
        let strict = flag(ctx, a, 2)?;
        Ok(Value::Bool(
            st.with_two(&o, |x, y| x.is_normal(y, strict)).map_err(cerr)?,
        ))
    }
);

method!(
    IS_TRANSITIVE,
    "is_transitive",
    [opt("strict", Ty::Any, Lit::Bool(true))],
    |ctx, a| {
        let st = this(ctx, a)?;
        let strict = flag(ctx, a, 1)?;
        Ok(Value::Bool(st.borrow_mut().g.is_transitive(strict)))
    }
);

method!(
    IS_ELEMENTARY,
    "is_elementary",
    [pos("p", Ty::Any)],
    |ctx, a| {
        let st = this(ctx, a)?;
        let p = py_int(ctx, &a.value(1))?;
        Ok(Value::Bool(st.borrow_mut().g.is_elementary(&p)))
    }
);

method!(
    IS_ALT_SYM,
    "is_alt_sym",
    [
        opt("eps", Ty::Any, Lit::Float(0.05)),
        opt("_random_prec", Ty::Any, Lit::None),
    ],
    |ctx, a| {
        let st = this(ctx, a)?;
        let eps = ctx.host.float(&a.value(1))?;
        let prec = a.value(2);
        let mut rng = HostRand::new(ctx);
        let r = if matches!(prec, Value::None) {
            st.with_callbacks(|g| g.is_alt_sym(eps, &mut rng))
        } else {
            let n = py_usize(ctx, &dict_get(ctx, &prec, &Value::str("N_eps"))?)?;
            let perms = (0..n)
                .map(|i| af(ctx, &dict_get(ctx, &prec, &int(i))?))
                .collect::<Result<Vec<_>>>()?;
            st.with_callbacks(|g| g.is_alt_sym_monte_carlo(eps, Some(&perms), &mut rng))
        };
        Ok(Value::Bool(r.map_err(|e| rng.fail(e))?))
    }
);

method!(
    IS_PRIMITIVE,
    "is_primitive",
    [opt("randomized", Ty::Any, Lit::Bool(true))],
    |ctx, a| {
        let st = this(ctx, a)?;
        let randomized = flag(ctx, a, 1)?;
        let mut rng = HostRand::new(ctx);
        let r = st.with_callbacks(|g| g.is_primitive(randomized, &mut rng));
        Ok(Value::Bool(r.map_err(|e| rng.fail(e))?))
    }
);
