//! Cartan classes: source state through the general Basic-backed model.
//! Each class was scaffolded with `just new-op --class`.
use crate::object::{
    attr,
    base::{self, Base},
    class::{self, ClassSpec, Layout, Shape},
    dict, list, slot,
};
use crate::{Args, Arith, Ctx, Op, Result, Ty, Value, op::pos};
use bela_core::Error;

pub static STANDARD_CARTAN_DUNDER_NEW: Op = Op::method(
    "Standard_Cartan.__new__",
    "sympy.liealgebras.cartan_type.Standard_Cartan.__new__",
    "Standard_Cartan",
    &[
        pos("cls", Ty::Any),
        pos("series", Ty::Any),
        pos("n", Ty::Any),
    ],
    Ty::Any,
    standard_new,
)
.staticmethod()
.borrow_objects();
fn standard_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cls = a.value(0);
    let obj = if c.host.exports_containers() {
        // The real Basic allocator preserves arbitrary caller-subclass nodes.
        base::call_on_class(
            c,
            Base::Named("sympy.core.basic", "Basic"),
            "__new__",
            vec![cls],
            vec![],
        )?
    } else {
        let identity = c.host.class_identity(&cls)?;
        let info = identity.info()?;
        let spec = class::spec(&format!("{}.{}", info.module, info.name))
            .ok_or_else(|| Error::Type("unregistered native Cartan class".into()))?;
        class::basic_new(c, spec, &identity, &[])?
    };
    attr::set(c, &obj, "n", a.value(2))?;
    attr::set(c, &obj, "series", a.value(1))?;
    Ok(obj)
}
fn typed_new(c: &Ctx<'_>, a: &Args, letter: &str, module: &'static str) -> Result<Value> {
    let n = a.value(1);
    let invalid = match letter {
        "A" => c.host.compare("<", &n, &Value::int(1))?,
        "B" => c.host.compare("<", &n, &Value::int(2))?,
        "C" | "D" => c.host.compare("<", &n, &Value::int(3))?,
        "E" => {
            c.host.compare("<", &n, &Value::int(6))? || c.host.compare(">", &n, &Value::int(8))?
        }
        "F" => condition(c, "!=", &n, &Value::int(4))?,
        "G" => condition(c, "!=", &n, &Value::int(2))?,
        _ => unreachable!(),
    };
    if invalid {
        let message = match letter {
            "A" => "n cannot be less than 1",
            "B" => "n cannot be less than 2",
            "C" | "D" => "n cannot be less than 3",
            "E" => "Invalid value of n",
            "F" => "n should be 4",
            "G" => "n should be 2",
            _ => unreachable!(),
        };
        return Err(Error::InvalidArgument(message.into()).into());
    }
    let n = match letter {
        "F" => Value::int(4),
        "G" => Value::int(2),
        _ => n,
    };
    base::call_on_class(
        c,
        Base::Imported(module, "Standard_Cartan", &STANDARD),
        "__new__",
        vec![a.value(0), Value::str(letter), n],
        vec![],
    )
}
macro_rules! constructors {
    ($($op:ident, $owner:literal, $module:literal, $letter:literal;)*) => {$ (
        pub static $op: Op = Op::method(concat!($owner,".__new__"), concat!("sympy.liealgebras.",$module,".",$owner,".__new__"), $owner,
            &[pos("cls", Ty::Any), pos("n", Ty::Any)], Ty::Any,
            |c,a| typed_new(c,a,$letter,concat!("sympy.liealgebras.",$module))).staticmethod().borrow_objects();
    )*};
}
constructors! {
    TYPEA_DUNDER_NEW,"TypeA","type_a","A";
    TYPEB_DUNDER_NEW,"TypeB","type_b","B";
    TYPEC_DUNDER_NEW,"TypeC","type_c","C";
    TYPED_DUNDER_NEW,"TypeD","type_d","D";
    TYPEE_DUNDER_NEW,"TypeE","type_e","E";
    TYPEF_DUNDER_NEW,"TypeF","type_f","F";
    TYPEG_DUNDER_NEW,"TypeG","type_g","G";
}

pub static STANDARD: ClassSpec = ClassSpec {
    key: "sympy.liealgebras.cartan_type.Standard_Cartan",
    name: "Standard_Cartan",
    module: "sympy.liealgebras.cartan_type",
    properties: &[],
    methods: &[
        &STANDARD_CARTAN_DUNDER_NEW,
        &super::lie7::RANK,
        &super::lie7::SERIES,
    ],
};
static STANDARD_SHAPE: Shape = Shape {
    class: &STANDARD,
    mro: &[],
    layout: Layout::BasicBacked,
};
macro_rules! classes {
    ($($spec:ident,$shape:ident,$owner:literal,$module:literal,[$($op:path),*];)*) => {$ (
        pub static $spec: ClassSpec = ClassSpec { key:concat!("sympy.liealgebras.",$module,".",$owner), name:$owner, module:concat!("sympy.liealgebras.",$module), properties:&[], methods:&[$(&$op),*] };
        static $shape: Shape = Shape { class:&$spec, mro:&[&STANDARD], layout:Layout::BasicBacked };
    )*};
}
classes! {
    TYPE_A,A_SHAPE,"TypeA","type_a",[TYPEA_DUNDER_NEW,super::lie7::A_DIMENSION,super::lie7::A_ROOTS,super::lie7::A_BASIS,super::lie7::A_LIE_ALGEBRA,super::lie8::A_BASIC,super::lie9::A_SIMPLE,super::lie9::A_HIGHEST,super::lie5::TYPEA_CARTAN_MATRIX,super::lie5::TYPEA_DYNKIN_DIAGRAM,super::lie13::A_POSITIVE];
    TYPE_B,B_SHAPE,"TypeB","type_b",[TYPEB_DUNDER_NEW,super::lie7::B_DIMENSION,super::lie7::B_ROOTS,super::lie7::B_BASIS,super::lie7::B_LIE_ALGEBRA,super::lie8::B_BASIC,super::lie9::B_SIMPLE,super::lie5::TYPEB_CARTAN_MATRIX,super::lie5::TYPEB_DYNKIN_DIAGRAM,super::lie13::B_POSITIVE];
    TYPE_C,C_SHAPE,"TypeC","type_c",[TYPEC_DUNDER_NEW,super::lie7::C_DIMENSION,super::lie7::C_ROOTS,super::lie7::C_BASIS,super::lie7::C_LIE_ALGEBRA,super::lie8::C_BASIC,super::lie9::C_SIMPLE,super::lie5::TYPEC_CARTAN_MATRIX,super::lie5::TYPEC_DYNKIN_DIAGRAM,super::lie13::C_POSITIVE];
    TYPE_D,D_SHAPE,"TypeD","type_d",[TYPED_DUNDER_NEW,super::lie7::D_DIMENSION,super::lie7::D_ROOTS,super::lie7::D_BASIS,super::lie7::D_LIE_ALGEBRA,super::lie8::D_BASIC,super::lie9::D_SIMPLE,super::lie5::TYPED_CARTAN_MATRIX,super::lie5::TYPED_DYNKIN_DIAGRAM,super::lie13::D_POSITIVE];
    TYPE_E,E_SHAPE,"TypeE","type_e",[TYPEE_DUNDER_NEW,super::lie7::E_DIMENSION,super::lie7::E_ROOTS,super::lie7::E_BASIS,super::lie8::E_BASIC,super::lie9::E_SIMPLE,super::lie5::TYPEE_CARTAN_MATRIX,super::lie5::TYPEE_DYNKIN_DIAGRAM,TYPEE_POSITIVE_ROOTS];
    TYPE_F,F_SHAPE,"TypeF","type_f",[TYPEF_DUNDER_NEW,super::lie7::F_DIMENSION,super::lie7::F_ROOTS,super::lie7::F_BASIS,super::lie8::F_BASIC,super::lie9::F_SIMPLE,super::lie5::TYPEF_CARTAN_MATRIX,super::lie5::TYPEF_DYNKIN_DIAGRAM,TYPEF_POSITIVE_ROOTS];
    TYPE_G,G_SHAPE,"TypeG","type_g",[TYPEG_DUNDER_NEW,super::lie7::G_DIMENSION,super::lie7::G_ROOTS,super::lie7::G_BASIS,super::lie7::G_SIMPLE_ROOT,super::lie7::G_POSITIVE_ROOTS,super::lie5::TYPEG_CARTAN_MATRIX,super::lie5::TYPEG_DYNKIN_DIAGRAM];
}

pub static TYPEE_POSITIVE_ROOTS: Op = Op::method(
    "TypeE.positive_roots",
    "sympy.liealgebras.type_e.TypeE.positive_roots",
    "TypeE",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| exceptional_roots(c, &a.value(0), true),
)
.borrow_objects();
pub static TYPEF_POSITIVE_ROOTS: Op = Op::method(
    "TypeF.positive_roots",
    "sympy.liealgebras.type_f.TypeF.positive_roots",
    "TypeF",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| exceptional_roots(c, &a.value(0), false),
)
.borrow_objects();
fn condition(c: &Ctx<'_>, op: &str, a: &Value, b: &Value) -> Result<bool> {
    c.host.truthy(&c.host.rich_compare(op, a, b)?)
}
fn own_list(items: Vec<Value>) -> Value {
    Value::Shared(list::new(items).object())
}
fn rational(c: &Ctx<'_>, module: &'static str, p: i64) -> Result<Value> {
    base::call_global(
        c,
        module,
        "Rational",
        vec![Value::int(p), Value::int(2)],
        vec![],
        |c, args| {
            Ok(Value::Expr(c.core.rational(
                c.host.index_integer(&args[0])?,
                c.host.index_integer(&args[1])?,
            )?))
        },
    )
}
fn insert(c: &Ctx<'_>, result: &Value, k: &mut i64, row: Value) -> Result<()> {
    *k += 1;
    slot::set_item(c, result, Value::int(*k), row)
}
fn exceptional_roots(c: &Ctx<'_>, this: &Value, e_series: bool) -> Result<Value> {
    let module = if e_series {
        "sympy.liealgebras.type_e"
    } else {
        "sympy.liealgebras.type_f"
    };
    let n = attr::get(c, this, "n")?;
    let mut selected = 0;
    let mut negative = Value::None;
    let mut positive = Value::None;
    if e_series {
        negative = rational(c, module, -1)?;
        positive = if c.host.exports_containers() {
            let singleton = base::global_value(c, module, "S", Value::None)?;
            attr::get(c, &singleton, "Half")?
        } else {
            Value::Expr(c.core.rational(1, 2)?)
        };
        for candidate in [6, 7, 8] {
            if condition(c, "==", &n, &Value::int(candidate))? {
                selected = candidate;
                break;
            }
        }
        if selected == 0 {
            return Ok(Value::None);
        }
    }
    let result = Value::Shared(dict::new(dict::Flavor::Dict).object());
    let mut k = 0;
    let one = Value::int(1);
    let outer = if e_series && selected == 8 {
        n.clone()
    } else {
        crate::raw_ops::binary(c, Arith::Sub, &n, &one)?
    };
    let outer = c
        .host
        .index_integer(&outer)?
        .to_i64()
        .ok_or(Error::Memory)?;
    for i in 0..outer {
        let inner = if e_series && selected != 8 {
            crate::raw_ops::binary(c, Arith::Sub, &n, &one)?
        } else {
            n.clone()
        };
        let inner = c
            .host
            .index_integer(&inner)?
            .to_i64()
            .ok_or(Error::Memory)?;
        for j in i + 1..inner {
            let row = attr::call(c, this, "basic_root", vec![Value::int(i), Value::int(j)])?;
            let row = crate::object::copy::adopt_snapshot(c, c.host.adopt(&row)?)?;
            insert(c, &result, &mut k, row)?;
            let row = attr::call(c, this, "basic_root", vec![Value::int(i), Value::int(j)])?;
            let row = crate::object::copy::adopt_snapshot(c, c.host.adopt(&row)?)?;
            slot::set_item(
                c,
                &row,
                Value::int(if e_series { i } else { j }),
                one.clone(),
            )?;
            insert(c, &result, &mut k, row)?;
        }
    }
    if !e_series {
        let end = c.host.index_integer(&n)?.to_i64().ok_or(Error::Memory)?;
        for i in 0..end {
            let row = repeated(c, &n, Value::int(0))?;
            slot::set_item(c, &row, Value::int(i), one.clone())?;
            insert(c, &result, &mut k, row)?;
        }
        let half = rational(c, module, 1)?;
        let row = repeated(c, &n, half)?;
        insert(c, &result, &mut k, row)?;
        for i in 1..4 {
            let half = rational(c, module, 1)?;
            let row = repeated(c, &n, half)?;
            let negative = rational(c, module, -1)?;
            slot::set_item(c, &row, Value::int(i), negative)?;
            insert(c, &result, &mut k, row)?;
        }
        for signs in [
            [1, 1, -1, -1],
            [1, -1, 1, -1],
            [1, -1, -1, 1],
            [1, -1, -1, -1],
        ] {
            let mut row = Vec::new();
            for sign in signs {
                row.push(rational(c, module, sign)?);
            }
            insert(c, &result, &mut k, own_list(row))?;
        }
        return Ok(result);
    }
    if selected == 7 {
        insert(
            c,
            &result,
            &mut k,
            own_list(
                [0, 0, 0, 0, 0, 1, 1, 0]
                    .into_iter()
                    .map(Value::int)
                    .collect(),
            ),
        )?;
    }
    // The source intentionally keeps mutating this row between product terms.
    let mut root = vec![positive.clone(); 5];
    root.extend([negative.clone(), negative.clone(), positive.clone()]);
    let width = selected as usize - 1;
    let product = if c.host.exports_containers() {
        let mut ranges = Vec::new();
        for _ in 0..width {
            ranges.push(
                c.host
                    .call_function("builtins", "range", vec![Value::int(2)], vec![])?,
            );
        }
        let itertools = base::global_value(c, module, "itertools", Value::None)?;
        let function = attr::get(c, &itertools, "product")?;
        let product = c.host.call_object(&function, ranges)?;
        c.host.iterator(&product)?
    } else {
        let mut mask = 0usize;
        Value::iter(move || {
            if mask == 1 << width {
                return Ok(None);
            }
            let row = (0..width)
                .map(|i| Value::int(((mask >> (width - i - 1)) & 1) as i64))
                .collect();
            mask += 1;
            Ok(Some(Value::Tuple(row)))
        })
    };
    while let Some(item) = c.host.next_object(&product)? {
        let bits = crate::context::readers::unpack(c, &item, width)?;
        let mut sum = bits[0].clone();
        for bit in &bits[1..] {
            sum = crate::raw_ops::binary(c, Arith::Add, &sum, bit)?;
        }
        let parity = crate::raw_ops::remainder(c, &sum, &Value::int(2))?;
        if condition(c, "==", &parity, &Value::int(0))? {
            for (i, bit) in bits.iter().enumerate() {
                if condition(c, "==", bit, &one)? {
                    root[i] = if i < 5 {
                        negative.clone()
                    } else {
                        positive.clone()
                    };
                }
            }
            insert(c, &result, &mut k, own_list(root.clone()))?;
        }
    }
    Ok(result)
}
fn repeated(c: &Ctx<'_>, n: &Value, item: Value) -> Result<Value> {
    if c.host.exports_containers() {
        let repeated = c
            .host
            .binary_object("*", &Value::List(vec![item]), n)?
            .ok_or_else(|| Error::Type("sequence multiplication is unsupported".into()))?;
        return crate::object::copy::adopt_snapshot(c, c.host.adopt(&repeated)?);
    }
    if !matches!(n, Value::Int(_) | Value::Bool(_)) && !c.host.supports_index(n)? {
        return Err(Error::Type(format!(
            "can't multiply sequence by non-int of type '{}'",
            c.host.type_name(n)
        ))
        .into());
    }
    let n = c.host.index_integer(n)?.to_i64().ok_or_else(|| {
        Error::Overflow(format!(
            "cannot fit '{}' into an index-sized integer",
            c.host.type_name(n)
        ))
    })?;
    let count = usize::try_from(n).unwrap_or(0);
    let mut items = Vec::new();
    items.try_reserve_exact(count).map_err(|_| Error::Memory)?;
    items.resize(count, item);
    Ok(own_list(items))
}
crate::register_ops! { STANDARD_CARTAN_DUNDER_NEW, TYPEA_DUNDER_NEW, TYPEB_DUNDER_NEW, TYPEC_DUNDER_NEW, TYPED_DUNDER_NEW, TYPEE_DUNDER_NEW, TYPEF_DUNDER_NEW, TYPEG_DUNDER_NEW, TYPEE_POSITIVE_ROOTS, TYPEF_POSITIVE_ROOTS, }
crate::register_classes! { STANDARD, TYPE_A, TYPE_B, TYPE_C, TYPE_D, TYPE_E, TYPE_F, TYPE_G, }
crate::register_shapes! { STANDARD_SHAPE, A_SHAPE, B_SHAPE, C_SHAPE, D_SHAPE, E_SHAPE, F_SHAPE, G_SHAPE, }
