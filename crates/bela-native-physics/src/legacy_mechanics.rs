//! Internal descriptors for the legacy C graph ABI. A retained handle owns
//! one engine FrameGraph for its whole lifetime. IDs resolve against that
//! graph under its lock, and vector tuples become the shared kinematics
//! runtime's Terms. Do not reconstruct a second graph or import contexts.
use crate::op::{Ty, pos};
use crate::{Args, Op, Result, Value};
use std::sync::{Arc, Mutex};
use bela_core::matrix_node as immutable;
use bela_core::{Compound, Context, Error, Expr, Node};
use bela_physics::mechanics::{Body, Load, kanes_equations, lagranges_equations};
use bela_physics::prelude::*;
use bela_physics::vector::{FrameGraph, FrameId, Kinematics, PointId, Term, Terms, Theory};

pub struct Graph {
    context: Context,
    graph: Mutex<FrameGraph>,
}

impl Graph {
    pub fn context(&self) -> &Context {
        &self.context
    }
}

// Legacy transport validation has a C status/message but no claimed
// exception class. Errors from the actual mechanics kernels keep theirs.
#[derive(Debug)]
struct AbiArgument(String);

impl std::fmt::Display for AbiArgument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl bela_core::foreign::ForeignException for AbiArgument {
    fn kind(&self) -> bela_core::foreign::ExceptionKind {
        bela_core::foreign::ExceptionKind::Other
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

fn invalid(msg: String) -> crate::NativeError {
    Error::Foreign(bela_core::foreign::ForeignError::new(AbiArgument(msg))).into()
}

pub static NEW: Op = Op::function(
    "_c_mechanics_new",
    "sympy_bela._internal.c_mechanics.new",
    &[],
    Ty::Any,
    |c, _| {
        Ok(Value::Foreign(Arc::new(Graph {
            context: c.core.clone(),
            graph: Mutex::new(FrameGraph::new(c.core)),
        })))
    },
);

fn with(a: &Args, f: impl FnOnce(&mut FrameGraph) -> Result<Value>) -> Result<Value> {
    let Value::Foreign(owner) = a.value(0) else {
        return Err(invalid("expected a mechanics graph".into()));
    };
    let g = owner
        .downcast_ref::<Graph>()
        .ok_or_else(|| invalid("expected a mechanics graph".into()))?;
    // A panic may leave a graph half-mutated. Preserve the legacy refusal
    // to reuse it after that, rather than recovering through poisoned data.
    let mut g = g
        .graph
        .lock()
        .map_err(|_| invalid("the mechanics handle is unusable after an internal error".into()))?;
    f(&mut g)
}

macro_rules! entry {
    ($op:ident, $name:literal, [$($arg:literal),*], |$g:ident, $a:ident| $body:expr) => {
        pub static $op: Op = Op::function(concat!("_c_mechanics_", $name),
            concat!("sympy_bela._internal.c_mechanics.", $name),
            &[pos("graph", Ty::Any), $(pos($arg, Ty::Any)),*], Ty::Any,
            |_, $a| with($a, |$g| $body));
    };
}

fn index(a: &Args, i: usize) -> Result<usize> {
    a.value(i)
        .as_int()
        .and_then(|n| n.to_big().try_into().ok())
        .ok_or_else(|| invalid("expected an unsigned mechanics index".into()))
}

fn input(a: &Args, i: usize) -> Result<Expr> {
    // The ABI hands us already built expressions. In particular this must
    // not go through a `sympify` codec that imports foreign-context values.
    a.value(i)
        .as_expr()
        .cloned()
        .ok_or_else(|| invalid("expected a mechanics expression".into()))
}

fn text(a: &Args, i: usize) -> Result<Arc<str>> {
    match a.value(i) {
        Value::Str(s) => Ok(s),
        _ => Err(invalid("expected mechanics text".into())),
    }
}

fn flag(a: &Args, i: usize) -> bool {
    matches!(a.value(i), Value::Bool(true))
}

fn output(e: Expr) -> Result<Value> {
    Ok(Value::Expr(e))
}
fn vector(g: &FrameGraph, a: &Args, i: usize, name: &str) -> Result<Terms<FrameId>> {
    vector_terms(g, &input(a, i)?, name)
}
fn put_vector(g: &FrameGraph, v: Terms<FrameId>) -> Result<Value> {
    output(vector_expr(g.context(), v)?)
}
fn id(i: usize) -> Value {
    Value::Int(
        i64::try_from(i).map_or_else(|_| bela_core::Integer::from_big(i.into()), Into::into),
    )
}
fn frame(g: &FrameGraph, f: usize) -> Result<FrameId> {
    if f < g.frame_count() {
        Ok(FrameId(f))
    } else {
        Err(invalid(format!("no frame number {f}")))
    }
}

fn point(g: &FrameGraph, p: usize) -> Result<PointId> {
    if p < g.point_count() {
        Ok(PointId(p))
    } else {
        Err(invalid(format!("no point number {p}")))
    }
}

fn tuple_items(e: &Expr, what: &str) -> Result<Vec<Expr>> {
    match e.node() {
        Node::Compound(Compound::Tuple, a) => Ok(a.to_vec()),
        _ => Err(invalid(format!("{what} must be a Tuple"))),
    }
}

/// The terms of a Vector expression.
fn vector_terms(g: &FrameGraph, e: &Expr, what: &str) -> Result<Terms<FrameId>> {
    tuple_items(e, what)?
        .iter()
        .map(|t| match tuple_items(t, what)?.as_slice() {
            [f, x, y, z] => {
                let n = index_item(f, what)
                    .map_err(|_| invalid(format!("{what}: a term's frame must be a number")))?;
                Ok(Term {
                    col: vec![x.clone(), y.clone(), z.clone()],
                    frame: frame(g, n)?,
                })
            }
            _ => Err(invalid(format!(
                "each term of {what} must be a (frame, x, y, z) Tuple"
            ))),
        })
        .collect()
}

fn vector_expr(c: &Context, v: Terms<FrameId>) -> Result<Expr> {
    let terms = v
        .into_iter()
        .map(|t| {
            let mut items = vec![c.integer(t.frame.0 as i64)];
            items.extend(t.col);
            c.tuple(&items)
        })
        .collect::<bela_core::Result<Vec<_>>>()?;
    Ok(c.tuple(&terms)?)
}

/// A non-negative integer item of a `Tuple` argument.
fn index_item(e: &Expr, what: &str) -> Result<usize> {
    e.as_number()
        .and_then(|n| n.as_integer())
        .and_then(|n| n.to_i64())
        .and_then(|n| usize::try_from(n).ok())
        .ok_or_else(|| invalid(format!("{what}: expected a number, got {e}")))
}

/// A body: `(0, point, mass)` for a `Particle`, `(1, masscenter, frame,
/// mass, ixx, iyy, izz, ixy, iyz, izx)` for a `RigidBody` whose inertia
/// about its mass center is `inertia(frame, ixx, iyy, izz, ixy, iyz, izx)`.
fn body(g: &FrameGraph, e: &Expr) -> Result<Body> {
    let items = tuple_items(e, "bodies[i]")?;
    match items.as_slice() {
        [k, p, mass] if index_item(k, "body kind")? == 0 => Ok(Body::Particle {
            point: point(g, index_item(p, "point")?)?,
            mass: mass.clone(),
        }),
        [k, p, f, mass, ixx, iyy, izz, ixy, iyz, izx] if index_item(k, "body kind")? == 1 => {
            let frame = frame(g, index_item(f, "frame")?)?;
            let i = [ixx, iyy, izz, ixy, iyz, izx].map(Expr::clone);
            Ok(Body::Rigid {
                masscenter: point(g, index_item(p, "masscenter")?)?,
                frame,
                mass: mass.clone(),
                inertia: g.inertia(frame, i)?,
            })
        }
        _ => Err(invalid(
            "each body must be (0, point, mass) or (1, masscenter, frame, mass, ixx, iyy, izz, ixy, iyz, izx)"
                .into(),
        )),
    }
}

/// A load: `(0, point, force)` or `(1, frame, torque)`, the Vector as
/// `bela_vector_*` take it.
fn load(g: &FrameGraph, e: &Expr) -> Result<Load> {
    let items = tuple_items(e, "loads[i]")?;
    let [k, at, v] = items.as_slice() else {
        return Err(invalid(
            "each load must be (0, point, force) or (1, frame, torque)".into(),
        ));
    };
    let terms = vector_terms(g, v, "load")?;
    match index_item(k, "load kind")? {
        0 => Ok(Load::Force(point(g, index_item(at, "point")?)?, terms)),
        1 => Ok(Load::Torque(frame(g, index_item(at, "frame")?)?, terms)),
        k => Err(invalid(format!("unknown load kind {k}"))),
    }
}

entry!(TIME, "time", [], |g, _a| output(
    FrameGraph::time(g).clone()
));
entry!(WARNING, "warning", ["index"], |g, a| {
    let i = index(a, 1)?;
    Ok(Value::str(g.warnings.get(i).ok_or_else(|| {
        invalid(format!("no warning number {i}"))
    })?))
});
entry!(FRAME_NEW, "frame_new", ["name"], |g, a| Ok(id(g
    .add_frame(&text(a, 1)?)
    .0)));
entry!(
    FRAME_COORDINATE,
    "frame_coordinate",
    ["frame", "index"],
    |g, a| {
        let f = frame(g, index(a, 1)?)?;
        let i = index(a, 2)?;
        output(
            g.varlist(f)
                .get(i)
                .cloned()
                .ok_or_else(|| invalid(format!("no coordinate number {i}")))?,
        )
    }
);
entry!(
    FRAME_ORIENT_AXIS,
    "frame_orient_axis",
    ["child", "parent", "axis", "angle"],
    |g, a| {
        let (c, p) = (frame(g, index(a, 1)?)?, frame(g, index(a, 2)?)?);
        let axis = vector(g, a, 3, "axis")?;
        g.orient_axis(c, p, &axis, &input(a, 4)?)?;
        Ok(Value::None)
    }
);
entry!(
    FRAME_ORIENT_FIXED,
    "frame_orient_fixed",
    ["child", "parent", "angles", "order", "space"],
    |g, a| {
        let angles = tuple_items(&input(a, 3)?, "angles")?;
        let (c, p) = (frame(g, index(a, 1)?)?, frame(g, index(a, 2)?)?);
        g.orient_consecutive(c, p, &angles, &text(a, 4)?, flag(a, 5))?;
        Ok(Value::None)
    }
);
entry!(
    FRAME_ORIENT_QUATERNION,
    "frame_orient_quaternion",
    ["child", "parent", "q"],
    |g, a| {
        let q = tuple_items(&input(a, 3)?, "q")?;
        let (c, p) = (frame(g, index(a, 1)?)?, frame(g, index(a, 2)?)?);
        g.orient_quaternion(c, p, &q)?;
        Ok(Value::None)
    }
);
entry!(FRAME_DCM, "frame_dcm", ["a", "b"], |g, a| {
    let (a, b) = (frame(g, index(a, 1)?)?, frame(g, index(a, 2)?)?);
    let d = g.dcm(a, b)?;
    output(immutable::new(g.context(), 3, 3, d)?)
});
entry!(
    FRAME_SET_ANGULAR,
    "frame_set_angular",
    ["a", "b", "w", "acc"],
    |g, a| {
        let (f, b) = (frame(g, index(a, 1)?)?, frame(g, index(a, 2)?)?);
        let w = vector(g, a, 3, "w")?;
        if flag(a, 4) {
            g.set_ang_acc(f, b, w)?
        } else {
            g.set_ang_vel(f, b, w)?
        }
        Ok(Value::None)
    }
);
entry!(FRAME_ANGULAR, "frame_angular", ["a", "b", "acc"], |g, a| {
    let (f, b) = (frame(g, index(a, 1)?)?, frame(g, index(a, 2)?)?);
    let v = if flag(a, 3) {
        g.ang_acc_in(f, b)?
    } else {
        g.ang_vel_in(f, b)?
    };
    put_vector(g, v)
});
entry!(VECTOR_NORMAL, "vector_normal", ["v", "scale"], |g, a| {
    let v = vector(g, a, 1, "v")?;
    let mut v = g.v_new(v.into_iter().map(|t| (t.col, t.frame)).collect())?;
    if let Some(scale) = a.value(2).as_expr() {
        v = g.v_scale(&v, scale)?;
    }
    put_vector(g, v)
});
entry!(VECTOR_ADD, "vector_add", ["a", "b"], |g, a| {
    let (a, b) = (vector(g, a, 1, "a")?, vector(g, a, 2, "b")?);
    let v = g.v_add(&a, &b)?;
    put_vector(g, v)
});
entry!(VECTOR_DOT, "vector_dot", ["a", "b"], |g, a| {
    let (a, b) = (vector(g, a, 1, "a")?, vector(g, a, 2, "b")?);
    output(g.context().clone().pv_dot(g, &a, &b)?)
});
entry!(VECTOR_CROSS, "vector_cross", ["a", "b"], |g, a| {
    let (a, b) = (vector(g, a, 1, "a")?, vector(g, a, 2, "b")?);
    let v = g.v_cross(&a, &b)?;
    put_vector(g, v)
});
entry!(
    VECTOR_EXPRESS,
    "vector_express",
    ["v", "frame", "variables"],
    |g, a| {
        let (v, f) = (vector(g, a, 1, "v")?, frame(g, index(a, 2)?)?);
        let r = g.express(&v, f, flag(a, 3))?;
        put_vector(g, r)
    }
);
entry!(
    VECTOR_COMPONENTS,
    "vector_components",
    ["v", "frame"],
    |g, a| {
        let (v, f) = (vector(g, a, 1, "v")?, frame(g, index(a, 2)?)?);
        let c = g.context().clone();
        let col = c.pv_to_matrix(g, &v, &f)?;
        output(c.tuple(&immutable::to_matrix(&col)?.data)?)
    }
);
entry!(VECTOR_DT, "vector_dt", ["v", "frame", "order"], |g, a| {
    let (v, f) = (vector(g, a, 1, "v")?, frame(g, index(a, 2)?)?);
    let r = g.dt(&v, f, index(a, 3)? as u64)?;
    put_vector(g, r)
});
entry!(VECTOR_DIFF, "vector_diff", ["v", "var", "frame"], |g, a| {
    let (v, f) = (vector(g, a, 1, "v")?, frame(g, index(a, 3)?)?);
    let r = g.diff(&v, &input(a, 2)?, f)?;
    put_vector(g, r)
});
entry!(VECTOR_PARTIAL, "vector_partial", ["v", "speeds"], |g, a| {
    let speeds = tuple_items(&input(a, 2)?, "speeds")?;
    let v = vector(g, a, 1, "v")?;
    let parts = g.partial_velocity(&v, &speeds)?;
    let c = g.context();
    let items = parts
        .into_iter()
        .map(|p| vector_expr(c, p))
        .collect::<Result<Vec<_>>>()?;
    output(c.tuple(&items)?)
});
entry!(POINT_NEW, "point_new", ["name"], |g, a| Ok(id(g
    .add_point(&text(a, 1)?)
    .0)));
entry!(POINT_SET_POS, "point_set_pos", ["p", "q", "r"], |g, a| {
    let (p, q) = (point(g, index(a, 1)?)?, point(g, index(a, 2)?)?);
    let r = vector(g, a, 3, "r")?;
    g.set_pos(p, q, r)?;
    Ok(Value::None)
});
entry!(POINT_POS_FROM, "point_pos_from", ["p", "q"], |g, a| {
    let (p, q) = (point(g, index(a, 1)?)?, point(g, index(a, 2)?)?);
    let r = g.pos_from(p, q)?;
    put_vector(g, r)
});
entry!(
    POINT_SET_MOTION,
    "point_set_motion",
    ["p", "frame", "v", "acc"],
    |g, a| {
        let (p, f) = (point(g, index(a, 1)?)?, frame(g, index(a, 2)?)?);
        let v = vector(g, a, 3, "v")?;
        if flag(a, 4) {
            g.set_acc(p, f, v)?
        } else {
            g.set_vel(p, f, v)?
        }
        Ok(Value::None)
    }
);
entry!(
    POINT_MOTION,
    "point_motion",
    ["p", "frame", "acc"],
    |g, a| {
        let (p, f) = (point(g, index(a, 1)?)?, frame(g, index(a, 2)?)?);
        let v = if flag(a, 3) {
            g.acc(p, f)?
        } else {
            g.vel(p, f)?
        };
        put_vector(g, v)
    }
);
entry!(
    POINT_THEORY,
    "point_theory",
    ["p", "q", "out_frame", "frame", "theorem"],
    |g, a| {
        let which = match text(a, 5)?.as_ref() {
            "v1" => Theory::V1,
            "v2" => Theory::V2,
            "a1" => Theory::A1,
            "a2" => Theory::A2,
            t => return Err(invalid(format!("unknown theorem {t}"))),
        };
        let (p, q) = (point(g, index(a, 1)?)?, point(g, index(a, 2)?)?);
        let (o, f) = (frame(g, index(a, 3)?)?, frame(g, index(a, 4)?)?);
        let v = g.theory(p, q, o, f, which)?;
        put_vector(g, v)
    }
);
fn equation_results<const N: usize>(
    c: &Context,
    matrices: [bela_core::matrix_data::Matrix; N],
    requested: usize,
) -> Value {
    Value::Tuple(
        matrices
            .iter()
            .enumerate()
            .map(|(i, mat)| {
                if requested & (1 << i) != 0 {
                    Value::Expr(immutable::from_matrix(c, mat))
                } else {
                    Value::None
                }
            })
            .collect(),
    )
}

entry!(
    KANE,
    "kane",
    ["inertial", "q", "u", "kdes", "bodies", "loads", "requested"],
    |g, a| {
        let q = tuple_items(&input(a, 2)?, "q")?;
        let u = tuple_items(&input(a, 3)?, "u")?;
        let kdes = tuple_items(&input(a, 4)?, "kdes")?;
        let bodies = tuple_items(&input(a, 5)?, "bodies")?;
        let loads = tuple_items(&input(a, 6)?, "loads")?;
        let n = frame(g, index(a, 1)?)?;
        let bodies = bodies
            .iter()
            .map(|b| body(g, b))
            .collect::<Result<Vec<_>>>()?;
        let loads = loads
            .iter()
            .map(|l| load(g, l))
            .collect::<Result<Vec<_>>>()?;
        let r = kanes_equations(g, n, &q, &u, &kdes, &bodies, &loads)?;
        Ok(equation_results(
            g.context(),
            [r.fr, r.frstar, r.mass_matrix, r.forcing],
            index(a, 7)?,
        ))
    }
);
entry!(
    LAGRANGE,
    "lagrange",
    [
        "inertial",
        "lagrangian",
        "q",
        "loads",
        "hol",
        "nonhol",
        "requested"
    ],
    |g, a| {
        let lagrangian = input(a, 2)?;
        let q = tuple_items(&input(a, 3)?, "q")?;
        let loads = tuple_items(&input(a, 4)?, "loads")?;
        let hol = tuple_items(&input(a, 5)?, "hol_coneqs")?;
        let nonhol = tuple_items(&input(a, 6)?, "nonhol_coneqs")?;
        let n = if a.value(1).is_none() {
            None
        } else {
            Some(frame(g, index(a, 1)?)?)
        };
        let loads = loads
            .iter()
            .map(|l| load(g, l))
            .collect::<Result<Vec<_>>>()?;
        let r = lagranges_equations(g, n, &lagrangian, &q, &loads, &hol, &nonhol)?;
        Ok(equation_results(
            g.context(),
            [
                r.eoms.eom,
                r.mass_matrix,
                r.forcing,
                r.mass_matrix_full,
                r.forcing_full,
            ],
            index(a, 7)?,
        ))
    }
);
