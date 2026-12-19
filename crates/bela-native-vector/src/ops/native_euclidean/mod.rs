//! Native vector table. These are not aliases of the SymPy vector or geometry
//! classes; the shared kernels work without any Python runtime objects.
use crate::op::{Lit, Param, Ty, kwonly, opt, pos, varargs};
use crate::{Args, Ctx, Items, Op, Result, Value};
use bela_core::{Error, Expr, Number};
use bela_vector_core as v;

const FRAME: Param = kwonly("frame", Ty::Any, Lit::None);
const SELF: Param = pos("self", Ty::Basic);
const VECTOR: &str = "EuclideanVector";
const POINT: &str = "AffinePoint";
const BIVECTOR: &str = "Bivector";
const EXTERIOR: &str = "ExteriorDual";

fn located(c: &Ctx<'_>, value: bela_core::Result<Expr>, frame: Value) -> Result<Value> {
    let x = value?;
    if let Some(frame) = super::native_frames::optional_frame(c, frame)? {
        expr(v::frames::in_frame(c.core, &x, &frame))
    } else {
        Ok(Value::Expr(x))
    }
}

fn dimension(c: &Ctx<'_>, a: &Args, i: usize) -> Result<usize> {
    usize::try_from(c.index(&a.value(i), "dimension")?)
        .map_err(|_| Error::InvalidArgument("dimension must be a positive integer".into()).into())
}

fn expr(value: bela_core::Result<Expr>) -> Result<Value> {
    Ok(Value::Expr(value?))
}

fn exprs(values: Vec<Expr>) -> Value {
    Value::Tuple(values.into_iter().map(Value::Expr).collect())
}

macro_rules! function {
    ($op:ident, $name:literal, $params:expr, $result:ident, $run:expr) => {
        pub static $op: Op = Op::function(
            concat!("native.", $name),
            concat!("sympy_bela.ext.native.", $name),
            $params,
            Ty::$result,
            $run,
        );
    };
}

function!(
    VECTOR_NEW,
    "Vector",
    &[varargs("components", Ty::Expr), FRAME],
    Basic,
    |c, a| { located(c, v::vector(c.core, a.varargs_exprs(c)?), a.value(1)) }
);
function!(
    POINT_NEW,
    "Point",
    &[varargs("coordinates", Ty::Expr), FRAME],
    Basic,
    |c, a| { located(c, v::point(c.core, a.varargs_exprs(c)?), a.value(1)) }
);
function!(
    UNIT_VECTORS,
    "UnitVectors",
    &[pos("dimension", Ty::Int)],
    Basic,
    |c, a| { expr(v::unit_vectors(c.core, dimension(c, a, 0)?)) }
);
function!(
    EUCLIDEAN_SPACE,
    "EuclideanSpace",
    &[pos("dimension", Ty::Int)],
    Basic,
    |c, a| { expr(v::euclidean_space(c.core, dimension(c, a, 0)?)) }
);

function!(
    ELEMENTWISE,
    "elementwise",
    &[pos("f", Ty::Callable), varargs("args", Ty::Expr), FRAME],
    Basic,
    |c, a| {
        let frame = super::native_frames::optional_frame(c, a.value(2))?;
        let f = a.value(0);
        let xs = a.varargs_exprs(c)?;
        let call = |xs: &[Expr]| {
            let args = xs.iter().cloned().map(Value::Expr).collect();
            c.host
                .call_kw_preserving(&f, args, vec![])
                .and_then(|value| c.sympify_expr(&value))
                .map_err(crate::NativeError::into_core)
        };
        expr(match frame {
            Some(frame) => v::frames::elementwise_in(c.core, &xs, &frame, call),
            None => v::elementwise(c.core, &xs, call),
        })
    }
);

pub static DOMAIN: Op = Op::method(
    "VectorComponent.domain",
    "sympy_bela.ext._euclidean.VectorComponent.domain",
    "VectorComponent",
    &[SELF],
    Ty::Any,
    get_domain,
);
macro_rules! method {
    ($op:ident, $class:ident, $py:literal, $name:literal, $params:expr, $result:ident, $run:expr) => {
        pub static $op: Op = Op::method(
            concat!(stringify!($class), ".", $name),
            concat!("sympy_bela.ext.native.", $py, ".", $name),
            $class,
            $params,
            Ty::$result,
            $run,
        );
    };
}
// The method namespace is deliberately separate from SymPy's Vector/Point.
#[allow(non_upper_case_globals)]
const EuclideanVector: &str = VECTOR;
#[allow(non_upper_case_globals)]
const AffinePoint: &str = POINT;
#[allow(non_upper_case_globals)]
const Bivector: &str = BIVECTOR;
#[allow(non_upper_case_globals)]
const ExteriorDual: &str = EXTERIOR;

method!(
    MIDPOINT,
    AffinePoint,
    "Point",
    "midpoint",
    &[SELF, pos("q", Ty::Basic)],
    Basic,
    |c, a| expr(v::midpoint(c.core, &a.expr(c, 0)?, &a.expr(c, 1)?))
);
fn lerp(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    expr(v::lerp(
        c.core,
        &a.expr(c, 0)?,
        &a.expr(c, 1)?,
        &a.expr(c, 2)?,
    ))
}
const LERP_ARGS: &[Param] = &[SELF, pos("b", Ty::Basic), pos("t", Ty::Expr)];
method!(P_LERP, AffinePoint, "Point", "lerp", LERP_ARGS, Basic, lerp);
method!(
    V_LERP,
    EuclideanVector,
    "Vector",
    "lerp",
    LERP_ARGS,
    Basic,
    lerp
);
method!(
    REFLECT,
    EuclideanVector,
    "Vector",
    "reflect",
    &[SELF, pos("n", Ty::Basic)],
    Basic,
    |c, a| expr(v::optics::reflect(c.core, &a.expr(c, 0)?, &a.expr(c, 1)?))
);
method!(
    REFRACT,
    EuclideanVector,
    "Vector",
    "refract",
    &[
        SELF,
        pos("n", Ty::Basic),
        kwonly("from_index", Ty::Expr, Lit::Float(1.0)),
        kwonly("to_index", Ty::Expr, Lit::Float(1.0))
    ],
    Basic,
    refract
);

fn refract(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if a.given(2).is_none() && a.given(3).is_none() {
        return Err(Error::InvalidArgument("supply from_index or to_index".into()).into());
    }
    // The omitted vacuum index is exactly one; don't introduce a float
    // into expressions whose supplied inputs were all exact.
    let index = |i| {
        if a.given(i).is_some() {
            a.expr(c, i)
        } else {
            Ok(c.core.one())
        }
    };
    match v::optics::refract(
        c.core,
        &a.expr(c, 0)?,
        &a.expr(c, 1)?,
        &index(2)?,
        &index(3)?,
    )? {
        v::optics::Refraction::Transmitted(d) => Ok(Value::Expr(d)),
        v::optics::Refraction::TotalInternalReflection => Err(crate::NativeError::raised(
            c,
            "sympy_bela",
            "TotalInternalReflectionError",
            vec![Value::str("total internal reflection")],
        )),
    }
}

pub static FILLED: Op = Op::method(
    "EuclideanVector.filled",
    "sympy_bela.ext.native.Vector.filled",
    VECTOR,
    &[pos("c", Ty::Any), pos("dimension", Ty::Int), FRAME],
    Ty::Basic,
    |c, a| {
        let n = dimension(c, a, 1)?;
        let value = a.value(0);
        // Strings are not parsed: `Vector.filled("a", 2)` must not quietly
        // mean a symbol.
        if c.string_value(&value).is_some() {
            return Err(Error::Type(
                "Vector.filled takes an expression or a sequence pattern, not a string; \
                 write Symbol(\"a\") for a symbol"
                    .into(),
            )
            .into());
        }
        let filled = match c.items(&value)? {
            Some(Items::Sequence(items)) => {
                let pattern = items
                    .iter()
                    .map(|x| c.sympify_expr(x))
                    .collect::<Result<Vec<_>>>()?;
                v::filled_pattern(c.core, &pattern, n)
            }
            Some(_) => {
                return Err(Error::Type(
                    "Vector.filled takes an expression or a sequence pattern (a list or tuple)"
                        .into(),
                )
                .into());
            }
            None => v::filled(c.core, &c.sympify_expr(&value)?, n),
        };
        located(c, filled, a.value(2))
    },
)
.staticmethod();

pub static FROM_FORMULA: Op = Op::method(
    "EuclideanVector.from_formula",
    "sympy_bela.ext.native.Vector.from_formula",
    VECTOR,
    &[pos("dimension", Ty::Expr), pos("f", Ty::Callable)],
    Ty::Basic,
    |c, a| {
        let dim = a.expr(c, 0)?;
        let concrete = v::validate_vector_dimension(c.core, &dim)?;
        let f = a.value(1);
        crate::formula_callback::require_callable(c, &f)?;
        if let Some(lambda) = crate::formula_callback::trace(c, &f, &["i"])? {
            return expr(v::vector_from_formula(c.core, &dim, &lambda));
        }
        let n = concrete.ok_or_else(|| {
            Error::Unsupported(
                "a vector formula with a symbolic dimension must be traceable: the index \
                 supports arithmetic, comparisons in if/else and use as a function \
                 argument, but int(i), range(i) or indexing a Python sequence with the \
                 index need a concrete dimension"
                    .into(),
            )
        })?;
        expr(v::tabulate_vector(c.core, n, |i| {
            crate::formula_callback::call(c, &f, &[i])
        }))
    },
)
.staticmethod();

fn get_component(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let i = usize::try_from(c.index(&a.value(1), "index")?)
        .map_err(|_| Error::Index("component index must be nonnegative".into()))?;
    expr(v::component(c.core, &a.expr(c, 0)?, i))
}
fn get_components(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = a.expr(c, 0)?;
    let result = match super::native_frames::optional_frame(c, a.value(1))? {
        Some(frame) => v::frames::components_in(c.core, &x, &frame)?,
        None => v::components(c.core, &x)?,
    };
    Ok(exprs(result))
}
fn get_dimension(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let d = v::dimension_expr(c.core, &a.expr(c, 0)?)?;
    Ok(match d.as_number() {
        Some(Number::Integer(n)) => Value::Int(n.clone()),
        _ => Value::Expr(d),
    })
}
fn get_grade(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::int(v::grade(&a.expr(c, 0)?)? as i64))
}
fn get_domain(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(v::domain(c.core, &a.expr(c, 0)?)?.map_or(Value::None, Value::Expr))
}
method!(
    V_ITEM,
    EuclideanVector,
    "Vector",
    "__getitem__",
    &[SELF, pos("index", Ty::Int)],
    Expr,
    get_component
);
method!(
    P_ITEM,
    AffinePoint,
    "Point",
    "__getitem__",
    &[SELF, pos("index", Ty::Int)],
    Expr,
    get_component
);
method!(
    B_ITEM,
    Bivector,
    "Bivector",
    "__getitem__",
    &[SELF, pos("index", Ty::Int)],
    Expr,
    get_component
);
method!(
    X_ITEM,
    ExteriorDual,
    "ExteriorDual",
    "__getitem__",
    &[SELF, pos("index", Ty::Int)],
    Expr,
    get_component
);
method!(
    V_COMPONENTS,
    EuclideanVector,
    "Vector",
    "components",
    &[SELF, opt("frame", Ty::Any, Lit::None)],
    Any,
    get_components
);
method!(
    P_COORDINATES,
    AffinePoint,
    "Point",
    "coordinates",
    &[SELF, opt("frame", Ty::Any, Lit::None)],
    Any,
    get_components
);
method!(
    B_COMPONENTS,
    Bivector,
    "Bivector",
    "components",
    &[SELF, opt("frame", Ty::Any, Lit::None)],
    Any,
    get_components
);
method!(
    X_COMPONENTS,
    ExteriorDual,
    "ExteriorDual",
    "components",
    &[SELF, opt("frame", Ty::Any, Lit::None)],
    Any,
    get_components
);
method!(
    V_DIMENSION,
    EuclideanVector,
    "Vector",
    "dimension",
    &[SELF],
    Any,
    get_dimension
);
method!(
    P_DIMENSION,
    AffinePoint,
    "Point",
    "dimension",
    &[SELF],
    Int,
    get_dimension
);
method!(
    B_DIMENSION,
    Bivector,
    "Bivector",
    "dimension",
    &[SELF],
    Int,
    get_dimension
);
method!(
    X_DIMENSION,
    ExteriorDual,
    "ExteriorDual",
    "dimension",
    &[SELF],
    Int,
    get_dimension
);
method!(
    B_GRADE,
    Bivector,
    "Bivector",
    "grade",
    &[SELF],
    Int,
    get_grade
);
method!(
    X_GRADE,
    ExteriorDual,
    "ExteriorDual",
    "grade",
    &[SELF],
    Int,
    get_grade
);

macro_rules! binary_method {
    ($op:ident, $class:ident, $py:literal, $name:literal, $kernel:ident) => {
        method!(
            $op,
            $class,
            $py,
            $name,
            &[SELF, pos("b", Ty::Basic)],
            Basic,
            |c, a| expr(v::$kernel(c.core, &a.expr(c, 0)?, &a.expr(c, 1)?))
        );
    };
}
binary_method!(DOT, EuclideanVector, "Vector", "dot", dot);
binary_method!(INNER, EuclideanVector, "Vector", "inner", inner);
binary_method!(CROSS, EuclideanVector, "Vector", "cross", cross);
binary_method!(WEDGE, EuclideanVector, "Vector", "wedge", wedge);
binary_method!(OUTER, EuclideanVector, "Vector", "outer", outer);
binary_method!(DISTANCE, AffinePoint, "Point", "distance", distance);

macro_rules! norm_method {
    ($op:ident, $class:ident, $py:literal) => {
        method!(
            $op,
            $class,
            $py,
            "norm",
            &[SELF, opt("p", Ty::Expr, Lit::Int(2))],
            Expr,
            |c, a| expr(v::norm(c.core, &a.expr(c, 0)?, &a.expr(c, 1)?))
        );
    };
}
norm_method!(NORM, EuclideanVector, "Vector");
norm_method!(B_NORM, Bivector, "Bivector");
norm_method!(X_NORM, ExteriorDual, "ExteriorDual");

method!(
    DUAL,
    Bivector,
    "Bivector",
    "dual",
    &[SELF],
    Basic,
    |c, a| expr(v::dual(c.core, &a.expr(c, 0)?))
);
method!(
    X_DUAL,
    ExteriorDual,
    "ExteriorDual",
    "dual",
    &[SELF],
    Basic,
    |c, a| expr(v::dual(c.core, &a.expr(c, 0)?))
);
method!(
    NORMALIZE,
    EuclideanVector,
    "Vector",
    "normalize",
    &[SELF],
    Basic,
    |c, a| expr(v::normalize(c.core, &a.expr(c, 0)?))
);

method!(
    V_SLERP,
    EuclideanVector,
    "Vector",
    "slerp",
    &[SELF, pos("b", Ty::Basic), pos("t", Ty::Expr)],
    Basic,
    |c, a| expr(v::rotation::slerp(
        c.core,
        &a.expr(c, 0)?,
        &a.expr(c, 1)?,
        &a.expr(c, 2)?
    ))
);

const OTHER: Param = pos("other", Ty::Expr);
macro_rules! operator {
    ($op:ident, $class:ident, $py:literal, $name:literal, $kernel:ident, $left:literal, $right:literal) => {
        method!($op, $class, $py, $name, &[SELF, OTHER], Basic, |c, a| {
            expr(v::$kernel(c.core, &a.expr(c, $left)?, &a.expr(c, $right)?))
        });
    };
}
operator!(V_ADD, EuclideanVector, "Vector", "__add__", add, 0, 1);
operator!(V_RADD, EuclideanVector, "Vector", "__radd__", add, 1, 0);
operator!(V_SUB, EuclideanVector, "Vector", "__sub__", sub, 0, 1);
operator!(V_RSUB, EuclideanVector, "Vector", "__rsub__", sub, 1, 0);
operator!(V_MUL, EuclideanVector, "Vector", "__mul__", scale, 1, 0);
method!(
    V_RMUL,
    EuclideanVector,
    "Vector",
    "__rmul__",
    &[SELF, OTHER],
    Basic,
    |c, a| {
        use bela_native_matrix_support::matrix_support::{is_matrix_base, matrix_of};
        let left = a.value(1);
        let v = a.expr(c, 0)?;
        if is_matrix_base(c, &left) {
            expr(v::transform(c.core, &matrix_of(c, &left)?, &v))
        } else {
            expr(v::scale(c.core, &a.expr(c, 1)?, &v))
        }
    }
);
operator!(
    V_DIV,
    EuclideanVector,
    "Vector",
    "__truediv__",
    divide,
    0,
    1
);
operator!(P_ADD, AffinePoint, "Point", "__add__", add, 0, 1);
operator!(P_RADD, AffinePoint, "Point", "__radd__", add, 1, 0);
operator!(P_SUB, AffinePoint, "Point", "__sub__", sub, 0, 1);
operator!(P_RSUB, AffinePoint, "Point", "__rsub__", sub, 1, 0);
operator!(P_MUL, AffinePoint, "Point", "__mul__", scale, 1, 0);
operator!(P_RMUL, AffinePoint, "Point", "__rmul__", scale, 1, 0);
operator!(P_DIV, AffinePoint, "Point", "__truediv__", divide, 0, 1);
method!(
    V_NEG,
    EuclideanVector,
    "Vector",
    "__neg__",
    &[SELF],
    Basic,
    |c, a| { expr(v::scale(c.core, &c.core.int(-1), &a.expr(c, 0)?)) }
);
method!(
    V_ABS,
    EuclideanVector,
    "Vector",
    "__abs__",
    &[SELF],
    Basic,
    |_, _| {
        Err(Error::Type(
            "abs(vector) is ambiguous; use vector.norm() or elementwise(abs, vector)".into(),
        )
        .into())
    }
);
crate::register_ops! {
    VECTOR_NEW, POINT_NEW, UNIT_VECTORS, EUCLIDEAN_SPACE, DOT, INNER, CROSS, WEDGE,
    OUTER, DISTANCE, MIDPOINT, DUAL, NORM, NORMALIZE, P_LERP, ELEMENTWISE, DOMAIN,
    FILLED, V_ITEM, P_ITEM, B_ITEM, X_ITEM, V_COMPONENTS, P_COORDINATES, B_COMPONENTS,
    X_COMPONENTS, V_DIMENSION, P_DIMENSION, B_DIMENSION, X_DIMENSION, B_GRADE, X_GRADE,
    V_ADD, V_RADD, V_SUB, V_RSUB, V_MUL, V_RMUL, V_DIV,
    P_ADD, P_RADD, P_SUB, P_RSUB, P_MUL, P_RMUL, P_DIV, V_NEG, V_ABS, B_NORM, X_NORM, X_DUAL, V_SLERP, V_LERP, REFLECT, REFRACT, FROM_FORMULA,
}
