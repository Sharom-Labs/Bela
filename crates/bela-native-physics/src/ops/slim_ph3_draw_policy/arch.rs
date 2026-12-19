//! `Arch.draw`: the arch's shape, supports, member and loads.
use super::*;

/// `(xmin, xmax, ymin, ymax)`: the supports' span and the crown height.
fn bounds<'ctx>(this: &Obj<'ctx>) -> Result<[Obj<'ctx>; 4]> {
    let (l, r) = (
        this.getattr("_left_support")?,
        this.getattr("_right_support")?,
    );
    Ok([
        l.get_item(0)?,
        r.get_item(0)?,
        pmin(&l.get_item(1)?, &r.get_item(1)?)?,
        this.getattr("_crown_y")?,
    ])
}

fn max_diff<'ctx>(this: &Obj<'ctx>) -> Result<Obj<'ctx>> {
    let [xmin, xmax, ymin, ymax] = bounds(this)?;
    let ctx = this.context();
    let abs = builtin(ctx, "abs")?;
    let span = |lo: &Obj<'ctx>, hi: &Obj<'ctx>| fl(ctx, 1.1)?.mul(hi)?.sub(fl(ctx, 0.8)?.mul(lo)?);
    let (sx, sy_) = (span(&xmin, &xmax)?, span(&ymin, &ymax)?);
    if abs.call1((&sx,))?.gt(abs.call1((&sy_,))?)? {
        Ok(sx)
    } else {
        Ok(sy_)
    }
}

/// A hollow marker `{'args': [[x], [y]], 'marker': m, 'markersize': size,
/// 'color': color, 'markerfacecolor': 'none'}`.
fn hollow<'ctx>(
    x: Obj<'ctx>,
    y: Obj<'ctx>,
    m: Obj<'ctx>,
    size: i64,
    color: &str,
) -> Result<Obj<'ctx>> {
    let ctx = x.context();
    dict(
        ctx,
        &[
            ("args", point_args(x, y)?),
            ("marker", m),
            ("markersize", it(ctx, size)),
            ("color", s(ctx, color)),
            ("markerfacecolor", s(ctx, "none")),
        ],
    )
}

fn draw_supports<'ctx>(this: &Obj<'ctx>) -> Result<Vec<Obj<'ctx>>> {
    let ctx = this.context();
    let md = max_diff(this)?;
    let supports = this.getattr("_supports")?;
    let below = |p: &Obj<'ctx>, k: f64| p.get_item(1)?.sub(fl(ctx, k)?.mul(&md)?);
    let mut out = Vec::new();
    for side in ["left", "right"] {
        let p = this.getattr(format!("_{side}_support").as_str())?;
        out.push(if supports.get_item(side)?.eq("roller")? {
            hollow(p.get_item(0)?, below(&p, 0.02)?, s(ctx, "o"), 11, "black")?
        } else {
            hollow(p.get_item(0)?, below(&p, 0.007)?, it(ctx, 6), 15, "black")?
        });
    }
    for side in ["right", "left"] {
        let p = this.getattr(format!("_{side}_support").as_str())?;
        out.push(hollow(
            p.get_item(0)?,
            below(&p, 0.036)?,
            s(ctx, "_"),
            15,
            "black",
        )?);
    }
    Ok(out)
}

fn draw_rectangles<'ctx>(this: &Obj<'ctx>) -> Result<Vec<Obj<'ctx>>> {
    let ctx = this.context();
    let md = max_diff(this)?;
    let (l, r) = (
        this.getattr("_left_support")?,
        this.getattr("_right_support")?,
    );
    let mut out = Vec::new();
    let member = this.getattr("_member")?;
    if !member.is_none() {
        let (m0, m1, m2) = (
            member.get_item(0)?,
            member.get_item(1)?,
            member.get_item(2)?,
        );
        let y = m2.sub(fl(ctx, 0.005)?.mul(&md)?)?;
        let height = fl(ctx, 0.01)?.mul(&md)?;
        let (x, width, angle) = if m2.ge(pmax(&l.get_item(1)?, &r.get_item(1)?)?)? {
            (m0.clone(), m1.sub(&m0)?, 0)
        } else if m2.ge(l.get_item(1)?)? {
            (m0.clone(), r.get_item(0)?.sub(&m0)?, 0)
        } else {
            (
                m1.clone(),
                builtin(ctx, "abs")?.call1((l.get_item(0)?.sub(&m1)?,))?,
                180,
            )
        };
        out.push(dict(
            ctx,
            &[
                ("xy", pair(x, y)?),
                ("width", width),
                ("height", height),
                ("angle", it(ctx, angle)),
                ("color", s(ctx, "brown")),
            ],
        )?);
    }
    let dist = this.getattr("_distributed_loads")?;
    if dist.is_truthy()? {
        let crown = this.getattr("_crown_y")?;
        for load in dist.try_iter()? {
            let rec = dist.get_item(load?)?;
            let (start, end) = (rec.get_item("start")?, rec.get_item("end")?);
            out.push(dict(
                ctx,
                &[
                    ("xy", pair(start.clone(), crown.add(md.mul(0.15)?)?)?),
                    ("width", end.sub(&start)?),
                    ("height", md.mul(0.01)?),
                    ("color", s(ctx, "orange")),
                ],
            )?);
        }
    }
    Ok(out)
}

/// `numpy.arange(start, stop, step)` (the source's sampling points).
fn arange<'ctx>(start: &Obj<'ctx>, stop: &Obj<'ctx>, step: &Obj<'ctx>) -> Result<Obj<'ctx>> {
    global(start.context(), "numpy", "arange")?.call1((start, stop, step))
}

fn bold<'ctx>(ctx: &'ctx Ctx<'ctx>, text: String, xy: Obj<'ctx>) -> Result<Obj<'ctx>> {
    dict(
        ctx,
        &[
            ("text", s(ctx, &text)),
            ("fontsize", it(ctx, 10)),
            ("fontweight", s(ctx, "bold")),
            ("xy", xy),
        ],
    )
}

fn draw_loads<'ctx>(this: &Obj<'ctx>) -> Result<Vec<Obj<'ctx>>> {
    let ctx = this.context();
    let md = max_diff(this)?;
    let mut out = Vec::new();
    let conc = this.getattr("_conc_loads")?;
    for load in conc.try_iter()? {
        let load = load?;
        let rec = conc.get_item(&load)?;
        let (x, y) = (rec.get_item("x")?, rec.get_item("y")?);
        let angle = f1("rad", &rec.get_item("angle")?)?;
        let mag = rec.get_item("mag")?;
        let at = |k: f64| -> Result<Obj<'ctx>> {
            pair(
                x.add(f1("cos", &angle)?.mul(&md)?.mul(k)?)?,
                y.add(f1("sin", &angle)?.mul(&md)?.mul(k)?)?,
            )
        };
        out.push(dict(
            ctx,
            &[
                ("text", s(ctx, "")),
                ("xy", at(0.08)?),
                ("xytext", pair(x.clone(), y.clone())?),
                ("fontsize", it(ctx, 10)),
                ("fontweight", s(ctx, "bold")),
                (
                    "arrowprops",
                    arrowprops(ctx, fl(ctx, 1.5)?, it(ctx, 5), "blue", true)?,
                ),
            ],
        )?);
        out.push(bold(
            ctx,
            format!("{}: {} N", fmt(&load)?, fmt(&mag)?),
            at(0.12)?,
        )?);
    }
    let dist = this.getattr("_distributed_loads")?;
    let crown = this.getattr("_crown_y")?;
    let above = |k: f64| crown.add(md.mul(k)?);
    for load in dist.try_iter()? {
        let load = load?;
        let rec = dist.get_item(&load)?;
        let (start, end, mag) = (
            rec.get_item("start")?,
            rec.get_item("end")?,
            rec.get_item("f_y")?,
        );
        let step = end.sub(&start)?.div(md.mul(0.25)?)?;
        let points = arange(&start, &end, &step)?;
        let points = global(ctx, "numpy", "append")?.call1((points, &end))?;
        let negative = mag.lt(0)?;
        for p in points.try_iter()? {
            let p = p?;
            let tip = if negative { above(0.05)? } else { above(0.2)? };
            out.push(dict(
                ctx,
                &[
                    ("text", s(ctx, "")),
                    ("xy", pair(p.clone(), tip)?),
                    ("xytext", pair(p, above(0.15)?)?),
                    (
                        "arrowprops",
                        arrowprops(ctx, fl(ctx, 1.5)?, it(ctx, 5), "orange", true)?,
                    ),
                ],
            )?);
        }
        let text = format!(
            "{}: {} N/m",
            fmt(&load)?,
            fmt(&builtin(ctx, "abs")?.call1((&mag,))?)?
        );
        let mid = start.add(&end)?.div(2)?;
        let level = if negative {
            above(0.175)?
        } else {
            above(0.125)?
        };
        out.push(bold(ctx, text, pair(mid, level)?)?);
    }
    Ok(out)
}

fn draw_filler<'ctx>(this: &Obj<'ctx>) -> Result<Vec<Obj<'ctx>>> {
    let ctx = this.context();
    let x = symbol(ctx, "x")?;
    let md = max_diff(this)?;
    let (l0, r0) = (
        this.getattr("_left_support")?.get_item(0)?,
        this.getattr("_right_support")?.get_item(0)?,
    );
    let shape = this.getattr("_shape_eqn")?;
    let width = || r0.sub(&l0)?.div(md.mul(&md)?);
    let mut out = Vec::new();
    for p in arange(&l0, &r0, &width()?)?.try_iter()? {
        let p = p?;
        out.push(dict(
            ctx,
            &[
                (
                    "xy",
                    pair(p.clone(), subs(&shape, &x, &p)?.sub(md.mul(0.015)?)?)?,
                ),
                ("width", width()?),
                ("height", md.mul(0.015)?),
                ("color", s(ctx, "brown")),
            ],
        )?);
    }
    Ok(out)
}

/// `Arch.draw(self)`.
fn _arch_draw<'ctx>(this: &Obj<'ctx>) -> Result<Obj<'ctx>> {
    let ctx = this.context();
    let x = symbol(ctx, "x")?;
    let annotations = draw_loads(this)?;
    let mut markers = draw_supports(this)?;
    let [xmin, xmax, ymin, ymax] = bounds(this)?;
    let ext = |lo: &Obj<'ctx>, hi: &Obj<'ctx>| -> Result<Obj<'ctx>> {
        hi.mul(1.1)?.sub(lo.mul(0.8)?)?.add(1)
    };
    let ex = ext(&xmin, &xmax)?;
    let lim = pmax(&ex, &ext(&ymin, &ymax)?)?;
    let mut rectangles = draw_rectangles(this)?;
    rectangles.extend(draw_filler(this)?);
    let nudge = fl(ctx, 0.005)?.mul(&lim)?;
    let member = this.getattr("_member")?;
    if !member.is_none() {
        let (l, r) = (
            this.getattr("_left_support")?,
            this.getattr("_right_support")?,
        );
        let m2 = member.get_item(2)?;
        if m2.ge(r.get_item(1)?)? {
            markers.push(hollow(
                member.get_item(1)?.add(&nudge)?,
                m2.clone(),
                s(ctx, "o"),
                4,
                "white",
            )?);
        }
        if m2.ge(l.get_item(1)?)? {
            markers.push(hollow(
                member.get_item(0)?.sub(&nudge)?,
                m2,
                s(ctx, "o"),
                4,
                "white",
            )?);
        }
    }
    markers.push(hollow(
        this.getattr("_crown_x")?,
        this.getattr("_crown_y")?.sub(&nudge)?,
        s(ctx, "o"),
        5,
        "white",
    )?);
    let shape = this.getattr("_shape_eqn")?;
    let (lo, hi) = if lim.eq(&ex)? {
        (xmin, xmax)
    } else {
        (ymin, ymax)
    };
    let window = pair(lo.sub(fl(ctx, 0.05)?.mul(&lim)?)?, hi.mul(1.1)?)?;
    plot(
        ctx,
        vec![
            shape.sub(fl(ctx, 0.015)?.mul(&lim)?)?,
            shape.clone(),
            tuple(
                ctx,
                vec![
                    x,
                    this.getattr("_left_support")?.get_item(0)?,
                    this.getattr("_right_support")?.get_item(0)?,
                ],
            )?,
        ],
        &[
            ("markers", new_list(ctx, markers)?),
            ("annotations", new_list(ctx, annotations)?),
            ("rectangles", new_list(ctx, rectangles)?),
            ("xlim", window.clone()),
            ("ylim", window),
            ("axis", Obj::new(ctx, Value::Bool(false))),
            ("line_color", s(ctx, "brown")),
        ],
    )
}

use crate::op::pos;
use crate::{Op, Ty};
static DRAW: Op = Op::function(
    "_slim_ph3_arch_draw",
    "sympy_bela._runtime._slim_ph3_arch_draw",
    &[pos("this", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let this = Obj::new(ctx, a.value(0));
        _arch_draw(&this).map(|v| v.value)
    },
)
.borrow_objects();
crate::register_ops! {DRAW}
pub static METHOD: Op = Op::method(
    "Arch.draw",
    "sympy.physics.continuum_mechanics.arch.Arch.draw",
    "Arch",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let this = Obj::new(ctx, a.value(0));
        _arch_draw(&this).map(|v| v.value)
    },
)
.borrow_objects();
