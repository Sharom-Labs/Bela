//! Geometry's seeded draws use the shared CPython stream, including gauss cache.
use crate::op::{Lit, opt, pos};
use crate::{Args, Ctx, NativeError, Op, Result, Ty, Value};
use bela_geometry::GeomRng;
struct Rng<'a> {
    source: bela_native_ntheory_support::primitive_source::TypedSource<'a>,
    error: Option<NativeError>,
}
impl GeomRng for Rng<'_> {
    fn random(&mut self) -> f64 {
        match self.source.draw() {
            Ok(x) => x,
            Err(e) => {
                self.error = Some(e);
                0.5
            }
        }
    }
    fn gauss(&mut self, mu: f64, sigma: f64) -> f64 {
        match self.source.gauss(mu, sigma) {
            Ok(x) => x,
            Err(e) => {
                self.error = Some(e);
                0.0
            }
        }
    }
}
fn random_point(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let seed = a.value(1);
    let source = if seed.is_none() {
        Value::Builtin("_stdlib_random")
    } else {
        c.host.random_new(&seed)?
    };
    let mut rng = Rng {
        source: bela_native_ntheory_support::primitive_source::typed(
            c.host.random_source(&source)?,
        ),
        error: None,
    };
    let result = super::geometry::invoke_rng(c, a, "random_point", "first", Some(&mut rng));
    if let Some(error) = rng.error {
        Err(error)
    } else {
        result
    }
}
macro_rules! random_points{($($id:ident,$owner:literal,$module:literal;)*)=>{$(
 pub static $id:Op=Op::method(concat!($owner,".random_point"),concat!("sympy.geometry.",$module,".",$owner,".random_point"),$owner,&[pos("self",Ty::Any),opt("seed",Ty::Any,Lit::None)],Ty::Any,random_point);
)*};}
random_points! {LINE,"LinearEntity","line";ELLIPSE,"Ellipse","ellipse";PLANE,"Plane","plane";}
