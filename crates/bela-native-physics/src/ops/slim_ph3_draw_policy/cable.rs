//! `Cable.draw`: the supports, the cable's shape and its loads.
use super::*;

/// `(xy_min, max_diff)` of the cable's bounding box.
fn extent<'ctx>(this: &Obj<'ctx>) -> Result<(Obj<'ctx>, Obj<'ctx>, Obj<'ctx>)> {
    let (l, r) = (
        this.getattr("_left_support")?,
        this.getattr("_right_support")?,
    );
    let xy_min = pmin(&l.get_item(0)?, &this.getattr("_lowest_y_global")?)?;
    let xy_max = pmax(&r.get_item(0)?, &pmax(&r.get_item(1)?, &l.get_item(1)?)?)?;
    let max_diff = xy_max.sub(&xy_min)?;
    Ok((xy_min, xy_max, max_diff))
}

fn draw_supports<'ctx>(this: &Obj<'ctx>) -> Result<Vec<Obj<'ctx>>> {
    let ctx = this.context();
    let (l, r) = (
        this.getattr("_left_support")?,
        this.getattr("_right_support")?,
    );
    let (_, _, max_diff) = extent(this)?;
    let w = fl(ctx, 0.075)?.mul(&max_diff)?;
    let rect = |xy: Obj<'ctx>| {
        dict(
            ctx,
            &[
                ("xy", xy),
                ("width", w.clone()),
                ("height", w.clone()),
                ("color", s(ctx, "brown")),
                ("fill", Obj::new(ctx, Value::Bool(false))),
            ],
        )
    };
    Ok(vec![
        rect(pair(l.get_item(0)?.sub(&w)?, l.get_item(1)?)?)?,
        rect(pair(r.get_item(0)?, r.get_item(1)?)?)?,
    ])
}

/// `a < b` as Python's sort compares.
fn ordering(a: &Obj<'_>, b: &Obj<'_>) -> std::cmp::Ordering {
    if a.lt(b).unwrap_or(false) {
        std::cmp::Ordering::Less
    } else if b.lt(a).unwrap_or(false) {
        std::cmp::Ordering::Greater
    } else {
        std::cmp::Ordering::Equal
    }
}

fn draw_cable<'ctx>(this: &Obj<'ctx>, order: i32) -> Result<Vec<Obj<'ctx>>> {
    let ctx = this.context();
    let (l, r) = (
        this.getattr("_left_support")?,
        this.getattr("_right_support")?,
    );
    let x = symbol(ctx, "x")?;
    if order == -1 {
        let mut sorted: Vec<Obj<'ctx>> = this
            .getattr("_loads_position")?
            .call_method0("values")?
            .try_iter()?
            .collect::<Result<_>>()?;
        let keys = sorted
            .iter()
            .map(|p| p.get_item(0))
            .collect::<Result<Vec<_>>>()?;
        let mut idx: Vec<usize> = (0..sorted.len()).collect();
        idx.sort_by(|&a, &b| ordering(&keys[a], &keys[b]));
        sorted = idx.into_iter().map(|i| sorted[i].clone()).collect();
        let line =
            |p: &Obj<'ctx>, q0: Obj<'ctx>, q1: Obj<'ctx>, at: Obj<'ctx>| -> Result<Obj<'ctx>> {
                // ((p1 - q1)*(x - q0))/(at - q0) + q1
                p.get_item(1)?
                    .sub(&q1)?
                    .mul(x.sub(&q0)?)?
                    .div(at.sub(&q0)?)?
                    .add(&q1)
            };
        let mut pairs = Vec::new();
        for (i, p) in sorted.iter().enumerate() {
            let y = if i == 0 {
                line(p, l.get_item(0)?, l.get_item(1)?, p.get_item(0)?)?
            } else {
                let q = &sorted[i - 1];
                line(p, q.get_item(0)?, q.get_item(1)?, p.get_item(0)?)?
            };
            pairs.push((y, le(&x, &p.get_item(0)?)?));
        }
        let last = sorted.last().ok_or_else(|| value_error("no point loads"))?;
        let y = line(last, r.get_item(0)?, r.get_item(1)?, last.get_item(0)?)?;
        pairs.push((y, le(&x, &r.get_item(0)?)?));
        return Ok(vec![piecewise(ctx, pairs)?]);
    }
    let (_, _, max_diff) = extent(this)?;
    let x0 = this.getattr("_lowest_x_global")?;
    let diff_force_height = max_diff.mul(0.075)?;
    let (a, c, y) = (symbol(ctx, "a")?, symbol(ctx, "c")?, symbol(ctx, "y")?);
    let shape =
        |a: &Obj<'ctx>, c: &Obj<'ctx>| -> Result<Obj<'ctx>> { a.mul(x.sub(&x0)?.pow(2)?)?.add(c) };
    let eqn = shape(&a, &c)?.sub(&y)?;
    let mut equations = Vec::new();
    for p in [&l, &r] {
        let d = kw(ctx, &[])?;
        d.set_item(&x, p.get_item(0)?)?;
        d.set_item(&y, p.get_item(1)?)?;
        equations.push(eqn.call_method1("subs", (d,))?);
    }
    let sol = sy(ctx, "solve")?.call1((
        new_list(ctx, equations)?,
        tuple(ctx, vec![a.clone(), c.clone()])?,
    ))?;
    Ok(vec![
        shape(&sol.get_item(&a)?, &sol.get_item(&c)?)?,
        this.getattr("_lowest_y_global")?.sub(diff_force_height)?,
    ])
}

fn draw_loads<'ctx>(this: &Obj<'ctx>, order: i32) -> Result<Vec<Obj<'ctx>>> {
    let ctx = this.context();
    let (l, r) = (
        this.getattr("_left_support")?,
        this.getattr("_right_support")?,
    );
    let (_, _, max_diff) = extent(this)?;
    let loads = this.getattr("_loads")?;
    let mut arrows = Vec::new();
    if order == -1 {
        let arrow_length = max_diff.mul(0.1)?;
        let positions = this.getattr("_loads_position")?;
        for key in loads.get_item("point_load")?.try_iter()? {
            let key = key?;
            let load = loads.get_item("point_load")?.get_item(&key)?;
            let pos = positions.get_item(&key)?;
            let ang = f1("rad", &load.get_item(1)?)?;
            let tip = |len: &Obj<'ctx>| -> Result<Obj<'ctx>> {
                pair(
                    pos.get_item(0)?.add(len.mul(f1("cos", &ang)?)?)?,
                    pos.get_item(1)?.add(len.mul(f1("sin", &ang)?)?)?,
                )
            };
            arrows.push(dict(
                ctx,
                &[
                    ("text", s(ctx, "")),
                    ("xy", tip(&arrow_length)?),
                    ("xytext", pair(pos.get_item(0)?, pos.get_item(1)?)?),
                    (
                        "arrowprops",
                        arrowprops(ctx, it(ctx, 1), it(ctx, 3), "black", false)?,
                    ),
                ],
            )?);
            let mag = load.get_item(0)?;
            arrows.push(dict(
                ctx,
                &[
                    ("text", s(ctx, &format!("{}N", fmt(&mag)?))),
                    ("xy", tip(&arrow_length.mul(1.6)?)?),
                ],
            )?);
        }
        return Ok(arrows);
    }
    let x = symbol(ctx, "x")?;
    let eqn = this.getattr("_cable_eqn")?;
    let (l0, r0) = (l.get_item(0)?, r.get_item(0)?);
    for i in 1..10 {
        let xi = l0.add(r0.sub(&l0)?.div(10)?.mul(i)?)?;
        arrows.push(dict(
            ctx,
            &[
                ("text", s(ctx, "")),
                (
                    "xytext",
                    pair(xi.clone(), subs(&eqn.get_item(0)?, &x, &xi)?)?,
                ),
                ("xy", pair(xi.clone(), subs(&eqn.get_item(1)?, &x, &xi)?)?),
                (
                    "arrowprops",
                    arrowprops(ctx, it(ctx, 1), fl(ctx, 3.5)?, "black", false)?,
                ),
            ],
        )?);
    }
    let mut mag = it(ctx, 0);
    let dist = loads.get_item("distributed")?;
    for key in dist.try_iter()? {
        mag = mag.add(dist.get_item(key?)?)?;
    }
    arrows.push(dict(
        ctx,
        &[
            ("text", s(ctx, &format!("{} N/m", fmt(&mag)?))),
            (
                "xy",
                pair(
                    l0.add(&r0)?.div(2)?,
                    this.getattr("_lowest_y_global")?.sub(max_diff.mul(0.15)?)?,
                )?,
            ),
        ],
    )?);
    Ok(arrows)
}

/// `Cable.draw(self)`.
fn _cable_draw<'ctx>(this: &Obj<'ctx>) -> Result<Obj<'ctx>> {
    let ctx = this.context();
    let x = symbol(ctx, "x")?;
    let mut annotations = Vec::new();
    let rectangles = draw_supports(this)?;
    let (xy_min, xy_max, max_diff) = extent(this)?;
    if this.getattr("_loads_position")?.len()? != 0 {
        this.setattr("_cable_eqn", new_list(ctx, draw_cable(this, -1)?)?)?;
        annotations.extend(draw_loads(this, -1)?);
    } else if this.getattr("_loads")?.get_item("distributed")?.len()? != 0 {
        this.setattr("_cable_eqn", new_list(ctx, draw_cable(this, 0)?)?)?;
        annotations.extend(draw_loads(this, 0)?);
    }
    let eqn = this.getattr("_cable_eqn")?;
    if !eqn.is_truthy()? {
        return Err(value_error(
            "solve method not called and/or values provided for loads and supports not adequate",
        ));
    }
    let mut args: Vec<Obj<'ctx>> = eqn.try_iter()?.collect::<Result<_>>()?;
    args.push(tuple(
        ctx,
        vec![
            x,
            this.getattr("_left_support")?.get_item(0)?,
            this.getattr("_right_support")?.get_item(0)?,
        ],
    )?);
    let half = fl(ctx, 0.5)?.mul(&max_diff)?;
    let lim = pair(xy_min.sub(&half)?, xy_max.add(&half)?)?;
    plot(
        ctx,
        args,
        &[
            ("xlim", lim.clone()),
            ("ylim", lim),
            ("rectangles", new_list(ctx, rectangles)?),
            ("annotations", new_list(ctx, annotations)?),
            ("axis", Obj::new(ctx, Value::Bool(false))),
        ],
    )
}

use crate::op::pos;
use crate::{Op, Ty};
static DRAW: Op = Op::function(
    "_slim_ph3_cable_draw",
    "sympy_bela._runtime._slim_ph3_cable_draw",
    &[pos("this", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let this = Obj::new(ctx, a.value(0));
        _cable_draw(&this).map(|v| v.value)
    },
)
.borrow_objects();
crate::register_ops! {DRAW}
pub static METHOD: Op = Op::method(
    "Cable.draw",
    "sympy.physics.continuum_mechanics.cable.Cable.draw",
    "Cable",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let this = Obj::new(ctx, a.value(0));
        _cable_draw(&this).map(|v| v.value)
    },
)
.borrow_objects();
