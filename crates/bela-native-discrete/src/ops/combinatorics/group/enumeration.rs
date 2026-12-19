use super::*;

// ---- order, cosets and elements ----

method!(ORDER, "order", [], |ctx, a| {
    let st = this(ctx, a)?;
    Ok(order_value(ctx, &st))
});

method!(INDEX, "index", [pos("H", Ty::Any)], |ctx, a| {
    let st = this(ctx, a)?;
    let h = group_ref(ctx, &a.value(1))?;
    let index = h.with_two(&st, |sub, group| {
        if !sub.is_subgroup(group, true)? {
            return Ok(None);
        }
        let n = group.order();
        let d = sub.order();
        Ok(Some((
            num_integer::Integer::div_floor(&n, &d),
            group.order_is_integer || sub.order_is_integer,
        )))
    });
    let Some((q, integer_order)) = index.map_err(cerr)? else {
        return Ok(Value::None);
    };
    Ok(if integer_order {
        integer(ctx, q)
    } else {
        big(q)
    })
});

method!(
    COSET_FACTOR,
    "coset_factor",
    [
        pos("g", Ty::Any),
        opt("factor_index", Ty::Any, Lit::Bool(false)),
    ],
    |ctx, a| {
        let st = this(ctx, a)?;
        let g = perm_arg(ctx, &a.value(1))?;
        if flag(ctx, a, 2)? {
            Ok(ints(
                &st.borrow_mut().g.coset_factor_index(&g).map_err(cerr)?,
            ))
        } else {
            let f = st.borrow_mut().g.coset_factor(&g).map_err(cerr)?;
            perms(ctx, &f)
        }
    }
);

method!(COSET_RANK, "coset_rank", [pos("g", Ty::Any)], |ctx, a| {
    let st = this(ctx, a)?;
    let g = perm_arg(ctx, &a.value(1))?;
    let r = st.borrow_mut().g.coset_rank(&g).map_err(cerr)?;
    Ok(r.map_or(Value::None, big))
});

method!(
    COSET_UNRANK,
    "coset_unrank",
    [pos("rank", Ty::Any), opt("af", Ty::Any, Lit::Bool(false))],
    |ctx, a| {
        let st = this(ctx, a)?;
        let rank = py_int(ctx, &a.value(1))?;
        let as_list = flag(ctx, a, 2)?;
        let mut cell = st.borrow_mut();
        let r = cell.g.coset_unrank(&rank).map_err(cerr)?;
        drop(cell);
        match r {
            None => Ok(Value::None),
            Some(p) if as_list => Ok(ints(&p)),
            Some(p) => perm(ctx, &p),
        }
    }
);

method!(
    GENERATOR_PRODUCT,
    "generator_product",
    [
        pos("g", Ty::Any),
        opt("original", Ty::Any, Lit::Bool(false))
    ],
    |ctx, a| {
        let st = this(ctx, a)?;
        let g = af(ctx, &a.value(1))?;
        let original = flag(ctx, a, 2)?;
        let r = st
            .borrow_mut()
            .g
            .generator_product(&g, original)
            .map_err(cerr)?;
        perms(ctx, &r)
    }
);

method!(
    COSET_TRANSVERSAL,
    "coset_transversal",
    [pos("H", Ty::Any)],
    |ctx, a| {
        let st = this(ctx, a)?;
        let h = group_ref(ctx, &a.value(1))?;
        let t = st.with_two(&h, |x, y| x.coset_transversal(y)).map_err(cerr)?;
        perms(ctx, &t)
    }
);

method!(COSET_TABLE, "coset_table", [pos("H", Ty::Any)], |ctx, a| {
    let st = this(ctx, a)?;
    let h = group_ref(ctx, &a.value(1))?;
    let t = st.with_two(&h, |x, y| x.coset_table(y)).map_err(cerr)?;
    Ok(t.map_or(Value::None, |t| int_lists(&t)))
});

enum Elements {
    Dimino(generate::Dimino),
    Chain(generate::ChainElements),
}

/// The lazy iterator of `generate_dimino()` / `generate_schreier_sims()`;
/// an exhausted Dimino enumeration caches the group's order, as SymPy's.
fn elements(ctx: &Ctx<'_>, st: GroupRef, dimino: bool, as_lists: bool) -> Result<Value> {
    let proto = node::permutation_node(ctx.core, &[])?;
    // A generator longer than the degree (`CyclicGroup(0)` keeps degree 0
    // with `Permutation([0])`): Dimino yields `list(range(degree))`, then
    // `_af_rmul(idn, g)` indexes past it.
    let mut overrun = dimino && {
        let g = &st.borrow().g;
        g.gens.iter().any(|p| p.len() > g.degree)
    };
    let mut inner = if dimino {
        Elements::Dimino(st.borrow().g.dimino())
    } else {
        Elements::Chain(st.borrow_mut().g.chain_elements())
    };
    let mut yielded = false;
    Ok(Value::iter(move || {
        if overrun && yielded {
            overrun = false;
            return Err(bela_core::Error::Index("list index out of range".into()).into());
        }
        yielded = true;
        let next = match &mut inner {
            Elements::Dimino(d) => d.next(),
            Elements::Chain(c) => c.next(),
        };
        match next {
            Some(p) if as_lists => Ok(Some(ints(&p))),
            Some(p) => Ok(Some(Value::Expr(node::permutation_like(&proto, &p)?))),
            None => {
                if let Elements::Dimino(d) = &inner
                    && let Some(n) = d.finished_order()
                {
                    st.borrow_mut().g.order = Some(n.into());
                }
                Ok(None)
            }
        }
    }))
}

method!(
    GENERATE,
    "generate",
    [
        opt("method", Ty::Any, Lit::Str("coset")),
        opt("af", Ty::Any, Lit::Bool(false)),
    ],
    |ctx, a| {
        let st = this(ctx, a)?;
        let as_lists = flag(ctx, a, 2)?;
        let method = a.value(1);
        let dimino = match text(ctx, &method).as_deref() {
            Some("coset") => false,
            Some("dimino") => true,
            _ => {
                return Err(NativeError::Core(bela_core::Error::NotImplemented(
                    format!("No generation defined for {}", ctx.host.to_str(&method)?),
                )));
            }
        };
        elements(ctx, st, dimino, as_lists)
    }
);

method!(
    GENERATE_DIMINO,
    "generate_dimino",
    [opt("af", Ty::Any, Lit::Bool(false))],
    |ctx, a| {
        let st = this(ctx, a)?;
        // `_af_rmul(a, g)` reads `a[i]` for each point `i` of a generator:
        // past the degree (`DihedralGroup(0)` has degree 0 but the
        // generator `Permutation(0)`), an IndexError.
        let (d, gens) = degree_gens(&st);
        if gens.iter().any(|g| g.iter().any(|&i| i >= d)) {
            return Err(NativeError::Core(bela_core::Error::Index(
                "list index out of range".into(),
            )));
        }
        elements(ctx, st, true, flag(ctx, a, 1)?)
    }
);

method!(
    GENERATE_SCHREIER_SIMS,
    "generate_schreier_sims",
    [opt("af", Ty::Any, Lit::Bool(false))],
    |ctx, a| elements(ctx, this(ctx, a)?, false, flag(ctx, a, 1)?)
);

method!(
    CONJUGACY_CLASS,
    "conjugacy_class",
    [pos("x", Ty::Any)],
    |ctx, a| {
        let st = this(ctx, a)?;
        let x = af(ctx, &a.value(1))?;
        let c = st.borrow().g.conjugacy_class(&x);
        let Value::List(items) = perms(ctx, &c)? else {
            unreachable!()
        };
        Ok(Value::Set(items))
    }
);

method!(CONJUGACY_CLASSES, "conjugacy_classes", [], |ctx, a| {
    let st = this(ctx, a)?;
    let cs = st.borrow_mut().g.conjugacy_classes();
    let mut out = Vec::new();
    for c in cs {
        let Value::List(items) = perms(ctx, &c)? else {
            unreachable!()
        };
        out.push(Value::Set(items));
    }
    Ok(Value::List(out))
});

// ---- Coset ----

pub static COSET_AS_LIST: Op = Op::method(
    "Coset.as_list",
    "sympy.combinatorics.perm_groups.Coset.as_list",
    "Coset",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let this = a.value(0);
        let args = match &this {
            Value::Expr(e) => e.args().to_vec(),
            _ => Vec::new(),
        };
        let [g, h, _, dir] = args.as_slice() else {
            return Err(type_error("expected a Coset"));
        };
        let g = af(ctx, &Value::Expr(g.clone()))?;
        let st = group_ref(ctx, &Value::Expr(h.clone()))?;
        let right = bela_core::display::to_str(dir) == "+";
        let elements = st.borrow_mut().g.elements();
        let out: Vec<Af> = elements
            .iter()
            .map(|h| {
                // SymPy's `h*g` applies `h` first.
                let (first, second) = if right { (h, &g) } else { (&g, h) };
                first.iter().map(|&i| second[i]).collect()
            })
            .collect();
        perms(ctx, &out)
    },
);
