//! Cartan/root shapes reuse the existing Lie engine and read live rank fields.
use crate::context::readers::list;
use crate::op::{pos, varargs};
use crate::{Args, Ctx, NativeError, Op, Result, Ty, Value};
use matrix_owner::MatrixClass;
use std::sync::Arc;
use bela_core::Error;
use bela_liealgebras as lie;
use bela_liealgebras::CartanType;
use bela_liealgebras::Series;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
fn err(e: lie::Error) -> NativeError {
    match e {
        lie::Error::Value(s) => Error::InvalidArgument(s),
        lie::Error::Index(s) => Error::Index(s),
    }
    .into()
}
fn matrix(c: &Ctx<'_>, ct: &CartanType) -> Result<Value> {
    let m = ct.cartan_matrix().map_err(err)?;
    Ok(matrix_owner::values::from_arc(Arc::new((
        bela_core::matrix_data::Matrix::new(
            m.n,
            m.n,
            m.data.into_iter().map(|n| c.core.integer(n)).collect(),
        ),
        MatrixClass::MutableDense,
    ))))
}
fn live(c: &Ctx<'_>, v: &Value, series: Option<&str>) -> Result<CartanType> {
    let owned;
    let s = match series {
        Some(s) => s,
        None => {
            owned = c.string(&crate::object::attr::get(c, v, "series")?, "series")?;
            &owned
        }
    };
    let n = c.index(&crate::object::attr::get(c, v, "n")?, "n")?;
    let series = Series::from_letter(s)
        .ok_or_else(|| Error::InvalidArgument(format!("unknown Cartan series {s:?}")))?;
    CartanType::new(series, n).map_err(err)
}
fn parse(c: &Ctx<'_>, v: &Value) -> Result<Option<CartanType>> {
    let text = match v {
        Value::Str(s) => Some(s.to_string()),
        _ => c.host.str_arg(v),
    };
    let (letter, n) = if let Some(s) = text {
        let mut chars = s.chars();
        let letter = chars
            .next()
            .ok_or_else(|| Error::Index("string index out of range".into()))?
            .to_string();
        (letter, c.host.int(&Value::str(chars.as_str()))?)
    } else {
        if !matches!(v, Value::List(_))
            && !c
                .host
                .instance_of(v, &Value::Class("builtins.list".into()))?
        {
            return Err(Error::Type(
                "Argument must be a string (e.g. 'A3') or a list (e.g. ['A', 3])".into(),
            )
            .into());
        }
        let values = list(c, v).map_err(|_| {
            Error::Type("Argument must be a string (e.g. 'A3') or a list (e.g. ['A', 3])".into())
        })?;
        let a = values
            .first()
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        let b = values
            .get(1)
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        (c.string(a, "series").unwrap_or_default(), c.host.int(b)?)
    };
    let n = n
        .to_i64()
        .ok_or_else(|| Error::Overflow("Python int too large to convert to C long".into()))?;
    CartanType::generate(&letter, n).map_err(err)
}
fn kernel(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let method = a.op.name.rsplit('.').next().unwrap();
    // Exceptional fixed-rank matrices/diagrams do not consult live self.n.
    if let Some((series, rank)) = match a.op.receiver {
        Some("TypeF") => Some((Series::F, 4)),
        Some("TypeG") => Some((Series::G, 2)),
        _ => None,
    } {
        let ct = CartanType::new(series, rank).map_err(err)?;
        return if method == "cartan_matrix" {
            matrix(c, &ct)
        } else {
            Ok(Value::str(&ct.dynkin_diagram()))
        };
    }
    let raw = a.value(0);
    let ct = match a.op.receiver {
        None => parse(c, &raw)?.ok_or_else(|| {
            Error::Attribute(format!(
                "'NoneType' object has no attribute '{}'",
                if method == "CartanMatrix" {
                    "cartan_matrix"
                } else {
                    "dynkin_diagram"
                }
            ))
        })?,
        Some("WeylGroup") => live(c, &crate::object::attr::get(c, &raw, "cartan_type")?, None)?,
        Some(owner) => live(c, &raw, Some(&owner[owner.len() - 1..]))?,
    };
    Ok(match method {
        "cartan_matrix" | "CartanMatrix" => matrix(c, &ct)?,
        "dynkin_diagram" | "DynkinDiagram" => Value::str(&ct.dynkin_diagram()),
        _ => unreachable!(),
    })
}
// C-only fixture construction validates the real Cartan series/rank and
// preserves nominal class identity plus the actual runtime field shape.
pub static NEW: Op = Op::function(
    "_lie.new",
    "sympy_bela._lie.new",
    &[pos("class_name", Ty::Str), varargs("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        let name = c.string(&a.value(0), "class_name")?;
        if a.varargs.len() != 1 {
            return Err(Error::Type("invalid checked Lie fixture arguments".into()).into());
        }
        if matches!(name.as_str(), "RootSystem" | "WeylGroup") {
            // A migrated parent is constructed through its general class,
            // never a second legacy record owning another copy of its fields.
            if let Some(spec) = crate::object::class::all()
                .find(|s| s.name == name && s.module.starts_with("sympy.liealgebras."))
            {
                let cls = crate::object::base::global_value(
                    c,
                    spec.module,
                    spec.name,
                    Value::ClassIdentity(spec.identity()),
                )?;
                return crate::object::base::construct(c, &cls, a.varargs.clone(), vec![]);
            }
            let child = parse(c, &a.varargs[0])?
                .map(|ct| object(c, ct))
                .transpose()?
                .unwrap_or(Value::None);
            return Ok(Value::Shared(
                crate::record::new(&name, vec![("cartan_type".into(), child)])?.object(),
            ));
        }
        let letter = name
            .strip_prefix("Type")
            .ok_or_else(|| Error::Type("invalid checked Lie fixture class".into()))?;
        let series = Series::from_letter(letter)
            .ok_or_else(|| Error::Type("invalid checked Lie fixture series".into()))?;
        let ct = CartanType::new(series, c.index(&a.varargs[0], "n")?).map_err(err)?;
        object(c, ct)
    },
);
fn object(c: &Ctx<'_>, ct: CartanType) -> Result<Value> {
    let letter = ct.series.letter();
    let key = format!(
        "sympy.liealgebras.type_{}.Type{letter}",
        letter.to_lowercase()
    );
    let spec = crate::object::class::spec(&key).expect("registered Cartan class");
    let cls = crate::object::base::global_value(
        c,
        spec.module,
        spec.name,
        Value::ClassIdentity(spec.identity()),
    )?;
    crate::object::base::construct(c, &cls, vec![Value::int(ct.n)], vec![])
}
macro_rules! methods{($($id:ident,$owner:literal,$module:literal,$method:literal,[$($p:expr),*];)*)=>{$(
 pub static $id:Op=Op::method(concat!($owner,".",$method),concat!("sympy.liealgebras.",$module,".",$owner,".",$method),$owner,&[$($p),*],Ty::Any,kernel).borrow_objects();
)*};}
pub static CARTAN: Op = Op::function(
    "CartanMatrix",
    "sympy.liealgebras.cartan_matrix.CartanMatrix",
    &[pos("ct", Ty::Any)],
    Ty::Any,
    kernel,
);
pub static DYNKIN: Op = Op::function(
    "DynkinDiagram",
    "sympy.liealgebras.dynkin_diagram.DynkinDiagram",
    &[pos("t", Ty::Any)],
    Ty::Any,
    kernel,
);

methods! {
TYPEA_CARTAN_MATRIX,"TypeA","type_a","cartan_matrix",[pos("self",Ty::Any)];
TYPEB_CARTAN_MATRIX,"TypeB","type_b","cartan_matrix",[pos("self",Ty::Any)];
TYPEC_CARTAN_MATRIX,"TypeC","type_c","cartan_matrix",[pos("self",Ty::Any)];
TYPED_CARTAN_MATRIX,"TypeD","type_d","cartan_matrix",[pos("self",Ty::Any)];
TYPEE_CARTAN_MATRIX,"TypeE","type_e","cartan_matrix",[pos("self",Ty::Any)];
TYPEF_CARTAN_MATRIX,"TypeF","type_f","cartan_matrix",[pos("self",Ty::Any)];
TYPEG_CARTAN_MATRIX,"TypeG","type_g","cartan_matrix",[pos("self",Ty::Any)];
TYPEA_DYNKIN_DIAGRAM,"TypeA","type_a","dynkin_diagram",[pos("self",Ty::Any)];
TYPEB_DYNKIN_DIAGRAM,"TypeB","type_b","dynkin_diagram",[pos("self",Ty::Any)];
TYPEC_DYNKIN_DIAGRAM,"TypeC","type_c","dynkin_diagram",[pos("self",Ty::Any)];
TYPED_DYNKIN_DIAGRAM,"TypeD","type_d","dynkin_diagram",[pos("self",Ty::Any)];
TYPEE_DYNKIN_DIAGRAM,"TypeE","type_e","dynkin_diagram",[pos("self",Ty::Any)];
TYPEF_DYNKIN_DIAGRAM,"TypeF","type_f","dynkin_diagram",[pos("self",Ty::Any)];
TYPEG_DYNKIN_DIAGRAM,"TypeG","type_g","dynkin_diagram",[pos("self",Ty::Any)];
}
