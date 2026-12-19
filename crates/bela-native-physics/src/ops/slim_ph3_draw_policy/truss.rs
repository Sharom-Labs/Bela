//! `Truss.draw`: nodes, members, supports and loads.
use super::*;

/// Python's `math.<name>` / `cmath.<name>` of one value (SymPy's source
/// calls these on SymPy numbers).
fn libm<'ctx>(module: &str, name: &str, args: Vec<Obj<'ctx>>) -> Result<Obj<'ctx>> {
    let ctx = args[0].context();
    global(ctx, module, name)?.call1(tuple(ctx, args)?)
}

fn type_is(v: &Obj<'_>, classes: &[&Obj<'_>]) -> Result<bool> {
    let t = v.class()?;
    Ok(classes.iter().any(|c| t.is(*c)))
}

/// `(xmin, xmax, ymin, ymax)` over the nodes, starting from `∓inf`.
fn bounds<'ctx>(this: &Obj<'ctx>) -> Result<[Obj<'ctx>; 4]> {
    let ctx = this.context();
    let (mut xmin, mut xmax) = (fl(ctx, f64::INFINITY)?, fl(ctx, f64::NEG_INFINITY)?);
    let (mut ymin, mut ymax) = (xmin.clone(), xmax.clone());
    let coords = this.getattr("_node_coordinates")?;
    for node in coords.try_iter()? {
        let c = coords.get_item(node?)?;
        let (x, y) = (c.get_item(0)?, c.get_item(1)?);
        xmax = pmax(&xmax, &x)?;
        xmin = pmin(&xmin, &x)?;
        ymax = pmax(&ymax, &y)?;
        ymin = pmin(&ymin, &y)?;
    }
    Ok([xmin, xmax, ymin, ymax])
}

/// `1.1*hi - 0.8*lo`.
fn span<'ctx>(lo: &Obj<'ctx>, hi: &Obj<'ctx>) -> Result<Obj<'ctx>> {
    let ctx = lo.context();
    fl(ctx, 1.1)?.mul(hi)?.sub(fl(ctx, 0.8)?.mul(lo)?)
}

/// The larger (in magnitude) of the x and y spans.
fn max_diff<'ctx>(b: &[Obj<'ctx>; 4]) -> Result<Obj<'ctx>> {
    let ctx = b[0].context();
    let abs = builtin(ctx, "abs")?;
    let (sx, sy_) = (span(&b[0], &b[1])?, span(&b[2], &b[3])?);
    if abs.call1((&sx,))?.gt(abs.call1((&sy_,))?)? {
        Ok(sx)
    } else {
        Ok(sy_)
    }
}

fn draw_nodes<'ctx>(this: &Obj<'ctx>, subs_dict: &Obj<'ctx>) -> Result<Vec<Obj<'ctx>>> {
    let ctx = this.context();
    let symbol_cls = sy(ctx, "Symbol")?;
    let quantity = global(ctx, "sympy.physics.units.quantities", "Quantity")?;
    let mul = sy(ctx, "Mul")?;
    let inadequate = || value_error("provided substituted dictionary is not adequate");
    let coords = this.getattr("_node_coordinates")?;
    for node in coords.try_iter()? {
        let c = coords.get_item(node?)?;
        for k in 0..2 {
            let v = c.get_item(k)?;
            if type_is(&v, &[&symbol_cls, &quantity])? {
                if subs_dict.contains(&v)? {
                    c.set_item(k, subs_dict.get_item(&v)?)?;
                } else {
                    return Err(inadequate());
                }
            } else if type_is(&v, &[&mul])? {
                for object in v.call_method0("as_coeff_Mul")?.try_iter()? {
                    let object = object?;
                    if type_is(&object, &[&symbol_cls, &quantity])? {
                        if subs_dict.is_none() || !subs_dict.contains(&object)? {
                            return Err(inadequate());
                        }
                        c.set_item(k, c.get_item(k)?.div(&object)?)?;
                        c.set_item(k, c.get_item(k)?.mul(subs_dict.get_item(&object)?)?)?;
                    }
                }
            }
        }
    }
    let mut markers = Vec::new();
    for node in coords.try_iter()? {
        let c = coords.get_item(node?)?;
        markers.push(dict(
            ctx,
            &[
                ("args", point_args(c.get_item(0)?, c.get_item(1)?)?),
                ("marker", s(ctx, "o")),
                ("markersize", it(ctx, 5)),
                ("color", s(ctx, "black")),
            ],
        )?);
    }
    Ok(markers)
}

fn draw_members<'ctx>(this: &Obj<'ctx>) -> Result<Vec<Obj<'ctx>>> {
    let ctx = this.context();
    let md = max_diff(&bounds(this)?)?;
    let pi = sy(ctx, "pi")?;
    let coords = this.getattr("_node_coordinates")?;
    let members = this.getattr("_members")?;
    // 0.005*max_diff, and that over 2.
    let thick = fl(ctx, 0.005)?.mul(&md)?;
    let half = thick.div(2)?;
    let mut rects = Vec::new();
    for m in members.try_iter()? {
        let ends = members.get_item(m?)?;
        let (a, b) = (
            coords.get_item(ends.get_item(0)?)?,
            coords.get_item(ends.get_item(1)?)?,
        );
        let (x1, y1, x2, y2) = (
            a.get_item(0)?,
            a.get_item(1)?,
            b.get_item(0)?,
            b.get_item(1)?,
        );
        let length = f1("sqrt", &x1.sub(&x2)?.pow(2)?.add(y1.sub(&y2)?.pow(2)?)?)?;
        let rect = |xy: Obj<'ctx>, width: Obj<'ctx>, height: Obj<'ctx>, angle: Obj<'ctx>| {
            dict(
                ctx,
                &[
                    ("xy", xy),
                    ("width", width),
                    ("height", height),
                    ("angle", angle),
                    ("color", s(ctx, "brown")),
                ],
            )
        };
        let copysign = |v: Obj<'ctx>| libm("math", "copysign", vec![it(ctx, 1), v]);
        let corner = |x: &Obj<'ctx>, y: &Obj<'ctx>| pair(x.sub(&half)?, y.sub(&half)?);
        if x2.ne(&x1)? && y2.ne(&y1)? {
            let t = libm("cmath", "atan", vec![y2.sub(&y1)?.div(x2.sub(&x1)?)?])?;
            let turned = pi.div(4)?.add(&t)?;
            let (ox, oy) = if x2.gt(&x1)? { (&x1, &y1) } else { (&x2, &y2) };
            let xy = pair(
                ox.sub(thick.mul(f1("cos", &turned)?)?.div(2)?)?,
                oy.sub(thick.mul(f1("sin", &turned)?)?.div(2)?)?,
            )?;
            let sqrt2 = libm("math", "sqrt", vec![it(ctx, 2)])?;
            rects.push(rect(
                xy,
                length.add(thick.div(sqrt2)?)?,
                thick.clone(),
                it(ctx, 180).mul(&t)?.div(&pi)?,
            )?);
        } else if y2.eq(&y1)? {
            let angle = it(ctx, 90).mul(it(ctx, 1).sub(copysign(x2.sub(&x1)?)?)?)?;
            let height = if x2.gt(&x1)? {
                thick.clone()
            } else {
                fl(ctx, -0.005)?.mul(&md)?
            };
            rects.push(rect(corner(&x1, &y1)?, length, height, angle)?);
        } else {
            let angle = it(ctx, 90).mul(copysign(y2.sub(&y1)?)?)?;
            let width = length.add(&half)?;
            if y1.lt(&y2)? {
                rects.push(rect(corner(&x1, &y1)?, width, thick.clone(), angle)?);
            } else {
                rects.push(rect(corner(&x2, &y2)?, width.neg()?, thick.clone(), angle)?);
            }
        }
    }
    Ok(rects)
}

fn draw_supports<'ctx>(this: &Obj<'ctx>) -> Result<Vec<Obj<'ctx>>> {
    let ctx = this.context();
    let md = max_diff(&bounds(this)?)?;
    let coords = this.getattr("_node_coordinates")?;
    let supports = this.getattr("_supports")?;
    let mut markers = Vec::new();
    let marker =
        |c: &Obj<'ctx>, dy: f64, m: Obj<'ctx>, size: i64, hollow: bool| -> Result<Obj<'ctx>> {
            let y = if dy == 0.0 {
                c.get_item(1)?
            } else {
                c.get_item(1)?.sub(fl(ctx, dy)?.mul(&md)?)?
            };
            let mut items = vec![
                ("args", point_args(c.get_item(0)?, y)?),
                ("marker", m),
                ("markersize", it(ctx, size)),
                ("color", s(ctx, "black")),
            ];
            if hollow {
                items.push(("markerfacecolor", s(ctx, "none")));
            }
            dict(ctx, &items)
        };
    for node in supports.try_iter()? {
        let node = node?;
        let kind = supports.get_item(&node)?;
        let c = coords.get_item(&node)?;
        if kind.eq("pinned")? {
            markers.push(marker(&c, 0.0, it(ctx, 6), 15, true)?);
            markers.push(marker(&c, 0.035, s(ctx, "_"), 14, false)?);
        } else if kind.eq("roller")? {
            markers.push(marker(&c, 0.02, s(ctx, "o"), 11, true)?);
            markers.push(marker(&c, 0.0375, s(ctx, "_"), 14, false)?);
        }
    }
    Ok(markers)
}

fn draw_loads<'ctx>(this: &Obj<'ctx>) -> Result<Vec<Obj<'ctx>>> {
    let ctx = this.context();
    let b = bounds(this)?;
    let md = max_diff(&b)?.add(5)?;
    let abs = builtin(ctx, "abs")?;
    let pi = sy(ctx, "pi")?;
    let coords = this.getattr("_node_coordinates")?;
    let loads = this.getattr("_loads")?;
    let mut out = Vec::new();
    for node in loads.try_iter()? {
        let node = node?;
        let name = str_of(&node)?;
        let reactions = new_list(
            ctx,
            vec![
                symbol(ctx, &format!("R_{name}_x"))?,
                symbol(ctx, &format!("R_{name}_y"))?,
            ],
        )?;
        for load in loads.get_item(&node)?.try_iter()? {
            let load = load?;
            if reactions.contains(load.get_item(0)?)? {
                continue;
            }
            let c = coords.get_item(&node)?;
            let (x, y) = (c.get_item(0)?, c.get_item(1)?);
            let ang = pi.mul(load.get_item(1)?)?.div(180)?;
            let (cos, sin) = (
                libm("math", "cos", vec![ang.clone()])?,
                libm("math", "sin", vec![ang])?,
            );
            let near = md.div(100)?;
            let far = near
                .add(abs.call1((b[1].sub(&b[0])?,))?)?
                .add(abs.call1((b[3].sub(&b[2])?,))?)?;
            out.push(dict(
                ctx,
                &[
                    ("text", s(ctx, "")),
                    (
                        "xy",
                        pair(x.sub(cos.mul(&near)?)?, y.sub(sin.mul(&near)?)?)?,
                    ),
                    (
                        "xytext",
                        pair(
                            x.sub(far.mul(&cos)?.div(20)?)?,
                            y.sub(far.mul(&sin)?.div(20)?)?,
                        )?,
                    ),
                    (
                        "arrowprops",
                        arrowprops(ctx, fl(ctx, 1.5)?, it(ctx, 5), "black", false)?,
                    ),
                ],
            )?);
        }
    }
    Ok(out)
}

/// `Truss.draw(self, subs_dict=None)`.
fn _truss_draw<'ctx>(this: &Obj<'ctx>, subs_dict: Option<Obj<'ctx>>) -> Result<Obj<'ctx>> {
    let ctx = this.context();
    let subs_dict = subs_dict.unwrap_or_else(|| Obj::new(ctx, Value::None));
    let x = symbol(ctx, "x")?;
    let mut markers = draw_nodes(this, &subs_dict)?;
    let rectangles = draw_members(this)?;
    markers.extend(draw_supports(this)?);
    let annotations = draw_loads(this)?;
    let [xmin, xmax, ymin, ymax] = bounds(this)?;
    // xmax*1.1 - xmin*0.8 + 1
    let ext = |lo: &Obj<'ctx>, hi: &Obj<'ctx>| -> Result<Obj<'ctx>> {
        hi.mul(1.1)?.sub(lo.mul(0.8)?)?.add(1)
    };
    let ex = ext(&xmin, &xmax)?;
    let lim = pmax(&ex, &ext(&ymin, &ymax)?)?;
    let (lo, hi) = if lim.eq(&ex)? {
        (xmin, xmax)
    } else {
        (ymin, ymax)
    };
    let window = pair(lo.sub(fl(ctx, 0.05)?.mul(&lim)?)?, hi.mul(1.1)?)?;
    plot(
        ctx,
        vec![it(ctx, 1), tuple(ctx, vec![x, it(ctx, 1), it(ctx, 1)])?],
        &[
            ("markers", new_list(ctx, markers)?),
            ("annotations", new_list(ctx, annotations)?),
            ("xlim", window.clone()),
            ("ylim", window),
            ("axis", Obj::new(ctx, Value::Bool(false))),
            ("rectangles", new_list(ctx, rectangles)?),
        ],
    )
}

use crate::op::{Lit, opt, pos};
use crate::{Op, Ty};
static DRAW: Op = Op::function(
    "_slim_ph3_truss_draw",
    "sympy_bela._runtime._slim_ph3_truss_draw",
    &[pos("this", Ty::Any), opt("subs_dict", Ty::Any, Lit::None)],
    Ty::Any,
    |ctx, a| {
        let this = Obj::new(ctx, a.value(0));
        let subs = Obj::new(ctx, a.value(1));
        _truss_draw(&this, Some(subs)).map(|v| v.value)
    },
)
.borrow_objects();
crate::register_ops! {DRAW}
pub static METHOD: Op = Op::method(
    "Truss.draw",
    "sympy.physics.continuum_mechanics.truss.Truss.draw",
    "Truss",
    &[pos("self", Ty::Any), opt("subs_dict", Ty::Any, Lit::None)],
    Ty::Any,
    |ctx, a| {
        let this = Obj::new(ctx, a.value(0));
        let subs = Obj::new(ctx, a.value(1));
        _truss_draw(&this, Some(subs)).map(|v| v.value)
    },
)
.borrow_objects();
