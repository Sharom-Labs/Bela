//! Agent declarations; only the original shared rows project to the C ABI.
use crate::{Completeness, Evidence};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug)]
pub enum Ty {
    Expr,
    Symbol,
    Matrix,
    AugmentedMatrix,
    LinearFamily,
    ExprList,
    Eigenvalues,
    Factorization,
    JordanFactors,
    LuFactors,
    RootMultiplicities,
    ScalarDomain,
    Integer,
    Direction,
    Order,
    Precision,
    Approx,
    UnitText,
    UnitSystem,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checker {
    None,
    Equivalence,
    Roots,
    RootMultiplicities,
    Ode,
    FullSimplify,
    Derivative,
    IntegralEndpoints,
    PrimitiveWitness,
    UnitScale,
    DirectedLimit,
    TaylorResidual,
    Determinant,
    Inverse,
    RankNullity,
    FiniteEnumeration,
    IrreducibleFactors,
    SquareFreeFactors,
    CoprimeCofactors,
    JordanSimilarity,
    TriangularLu,
    CholeskyReconstruction,
    CharacteristicPolynomial,
}

macro_rules! declare {
    ($( $op:ident ($($param:ident : $ty:ident),*) -> $out:ident {
        id: $id:literal, owner: $owner:literal, checker: $check:ident,
        domain: $domain:literal, summary: $summary:literal, example: $example:literal
    })*) => {
        #[derive(Clone, Copy, Debug)]
        pub enum Op { $($op),* }
        pub const OPERATIONS: &[Declaration] = &[$(Declaration {
            op: Op::$op, id: $id, name: stringify!($op), owner: $owner,
            parameters: &[$((stringify!($param),Ty::$ty)),*], result: Ty::$out,
            checker: Checker::$check, domain: $domain, summary: $summary, example: $example,
        }),*];
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Declaration {
    pub op: Op,
    pub id: &'static str,
    pub name: &'static str,
    pub owner: &'static str,
    pub parameters: &'static [(&'static str, Ty)],
    pub result: Ty,
    pub checker: Checker,
    pub domain: &'static str,
    pub summary: &'static str,
    pub example: &'static str,
}

declare! {
    ConvertUnits(value: Expr, source: UnitText, target: UnitText, system: UnitSystem) -> Expr {
        id: "units.convert_to", owner: "physics", checker: UnitScale,
        domain: "bounded rational magnitude and explicit compatible standard unit expressions; SI, MKS, MKSA, cgs_gauss or natural; exact scales only", summary: "Convert an exact magnitude to the requested target unit.", example: "convert_to(36, km/h, m/s, SI) -> 10"
    }
    IntegralWitness(f: Expr, x: Symbol, lower: Expr, upper: Expr) -> ExprList {
        id: "calculus.integrate_certified", owner: "calculus", checker: PrimitiveWitness,
        domain: "finite rational endpoints; entire primitive or admitted positive-real chart including both endpoints; result [value, primitive]", summary: "Compute or check a definite integral with an explicit antiderivative witness.", example: "integrate_certified(exp(x), x, 0, 1) -> [exp(1)-1, exp(x)]"
    }
    BranchEquivalence(expr: Expr) -> Expr {
        id: "simplify.check_equivalence", owner: "simplification", checker: Equivalence,
        domain: "exact total arithmetic and entire trigonometric identities, or bounded branch-aware certified real point observations; no sampled global proof", summary: "Check exact equivalence or certify limited point agreement.", example: "check sin(x)^2 + cos(x)^2 = 1"
    }
    FactorList(f: Expr, x: Symbol) -> Factorization {
        id: "polys.factor_list", owner: "polynomials", checker: IrreducibleFactors,
        domain: "nonzero QQ[x] of degree at most 16; distinct monic irreducible linear or quadratic factors; rational unit", summary: "Check an irreducible polynomial factorization.", example: "check x²−1 with unit 1 and monic factors x−1 and x+1"
    }
    SqfList(f: Expr, x: Symbol) -> Factorization {
        id: "polys.sqf_list", owner: "polynomials", checker: SquareFreeFactors,
        domain: "nonzero QQ[x] of degree at most 16; monic square-free pairwise coprime blocks of distinct multiplicities", summary: "Check a square-free polynomial decomposition.", example: "check (x²−1)² with unit 1 and block x²−1 of multiplicity 2"
    }
    Cofactors(f: Expr, g: Expr, x: Symbol) -> ExprList {
        id: "polys.cofactors", owner: "polynomials", checker: CoprimeCofactors,
        domain: "bounded QQ[x] with at least one nonzero input; claim [monic gcd, first cofactor, second cofactor]", summary: "Check a polynomial GCD with both exact cofactors.", example: "check gcd(x²−1, x−1) with [x−1, x+1, 1]"
    }
    Jordan(matrix: Matrix) -> JordanFactors {
        id: "matrix.jordan_form", owner: "matrices", checker: JordanSimilarity,
        domain: "square exact rational matrices of size 1 through 6 with rational basis and Jordan form", summary: "Check a Jordan decomposition.", example: "check AP=PJ with invertible P and canonical block shape"
    }
    Lu(matrix: Matrix) -> LuFactors {
        id: "matrix.lu", owner: "matrices", checker: TriangularLu,
        domain: "square exact rational matrices of size 1 through 6; permutation maps row of PA to original row", summary: "Check a pivoted LU decomposition.", example: "check PA=LU with unit lower triangular L and upper triangular U"
    }
    Cholesky(matrix: Matrix) -> Matrix {
        id: "matrix.cholesky", owner: "matrices", checker: CholeskyReconstruction,
        domain: "square exact rational matrices of size 1 through 6 with rational lower triangular factor and nonnegative diagonal", summary: "Check a real Cholesky factor.", example: "check [[4,2],[2,2]] with lower factor [[2,0],[1,1]]"
    }
    SolveSet(equation: Expr, x: Symbol, domain: ScalarDomain) -> ExprList {
        id: "solvers.solveset", owner: "solvers", checker: Roots,
        domain: "one scalar unknown; real or complex domain; finite and empty sets only", summary: "Return the elements of a finite solution set, or decline a nonfinite or unresolved set.", example: "solveset(x**2-1, x, real) -> [-1, 1]"
    }
    LinearSolve(augmented: AugmentedMatrix) -> LinearFamily {
        id: "solvers.linear_solve", owner: "solvers", checker: RankNullity,
        domain: "up to six equations and six unknowns; exact rational augmented matrix", summary: "Certify an affine solution family or inconsistency.", example: "linear_solve([[1,1,2]]) -> rank 1, particular [2,0], basis [[-1,1]]"
    }
    FiniteSolve(equation: Expr, x: Symbol, domain: ExprList) -> ExprList {
        id: "solvers.finite_solve", owner: "solvers", checker: FiniteEnumeration,
        domain: "exact rational evaluation on an explicit finite domain of at most 64 distinct rational values", summary: "Enumerate all roots in an explicit finite domain.", example: "finite_solve(x**2-1,x,[0,1,2]) -> [1]"
    }
    Roots(f: Expr, x: Symbol) -> RootMultiplicities {
        id: "polys.roots", owner: "polynomials", checker: RootMultiplicities,
        domain: "univariate polynomial in the named symbol; unfiltered complex roots with encodable values", summary: "Find complete roots with exact multiplicities in the admitted fragment.", example: "roots((x-1)**2, x) -> [{value:1,multiplicity:2}]"
    }
    Summation(f: Expr, index: Symbol, lower: Integer, upper: Integer) -> Expr {
        id: "calculus.summation", owner: "calculus", checker: None,
        domain: "one inclusive, ordered integer range of at most 256 terms", summary: "Evaluate a finite symbolic sum.", example: "summation(i, i, 1, 3) -> 6"
    }
    IntegrateDefinite(f: Expr, x: Symbol, lower: Expr, upper: Expr) -> Expr {
        id: "calculus.integrate_definite", owner: "calculus", checker: IntegralEndpoints,
        domain: "bounded univariate rational polynomial with finite rational endpoints", summary: "Integrate over one oriented interval.", example: "integrate_definite(x, x, 2, 0) -> -2"
    }
    Diff(expr: Expr, x: Symbol) -> Expr {
        id: "calculus.diff", owner: "calculus", checker: Derivative,
        domain: "scalar expression and differentiation symbol", summary: "Differentiate once.", example: "diff(x**2, x) -> 2*x"
    }
    Solve(equation: Expr, x: Symbol) -> ExprList {
        id: "solvers.solve", owner: "solvers", checker: Roots,
        domain: "scalar equality or zero residual in one solving symbol", summary: "Solve for a scalar root set.", example: "solve(x**2-1, x) -> [-1, 1]"
    }
    Dsolve(equation: Expr, function: Expr) -> ExprList {
        id: "solvers.dsolve", owner: "solvers", checker: Ode,
        domain: "scalar ODE equality or zero residual, undefined function of one symbol", summary: "Find explicit scalar ODE solutions.", example: "dsolve(y'(x)-1, y(x)) -> [y(x)=C1+x]"
    }
    Limit(expr: Expr, x: Symbol, point: Expr, direction: Direction) -> Expr {
        id: "calculus.limit", owner: "calculus", checker: DirectedLimit,
        domain: "bounded analytic QQ germ at a finite rational point with certified denominator nonvanishing, or polynomial growth on the reciprocal chart at signed infinity", summary: "Compute a directed limit.", example: "limit(sin(x)/x, x, 0, '+') -> 1"
    }
    Series(expr: Expr, x: Symbol, point: Expr, order: Order) -> Expr {
        id: "calculus.series", owner: "calculus", checker: TaylorResidual,
        domain: "right-hand analytic QQ germ at a finite rational point, order 1 through 12; exact coefficient majorant", summary: "Compute a local series including its order term when present.", example: "series(exp(x), x, 0, 3) -> 1+x+x**2/2+O(x**3)"
    }
    Expand(expr: Expr) -> Expr {
        id: "algebra.expand", owner: "polynomials", checker: Equivalence,
        domain: "scalar expression; evidence certifies equivalence only", summary: "Expand a scalar expression.", example: "expand((x+1)**2) -> x**2+2*x+1"
    }
    Subs(expr: Expr, x: Symbol, replacement: Expr) -> Expr {
        id: "core.subs", owner: "core", checker: None,
        domain: "single scalar symbol substitution", summary: "Substitute a scalar expression for one symbol.", example: "subs(x**2, x, 3) -> 9"
    }
    Evaluate(expr: Expr, digits: Precision) -> Approx {
        id: "core.evaluate", owner: "core", checker: None,
        domain: "closed scalar real expression, decimal precision 2 through 50", summary: "Numerically evaluate a closed real expression.", example: "evaluate(1/3, 20) -> a rounded real"
    }
    Det(matrix: Matrix) -> Expr {
        id: "matrix.det", owner: "matrices", checker: Determinant,
        domain: "square exact rational matrix, size 1 through 6", summary: "Compute a determinant.", example: "det([[2,0],[0,3]]) -> 6"
    }
    Inv(matrix: Matrix) -> Matrix {
        id: "matrix.inv", owner: "matrices", checker: Inverse,
        domain: "nonsingular square exact rational matrix, size 1 through 6", summary: "Invert a matrix.", example: "inv([[2,0],[0,3]]) -> [[1/2,0],[0,1/3]]"
    }
    Eigenvals(matrix: Matrix) -> Eigenvalues {
        id: "matrix.eigenvals", owner: "matrices", checker: CharacteristicPolynomial,
        domain: "square exact rational matrix, size 1 through 6; all eigenvalues rational for exact coverage", summary: "Compute eigenvalues and algebraic multiplicities.", example: "eigenvals([[2,0],[0,2]]) -> [{value:2,multiplicity:2}]"
    }
    Trigsimp(expr: Expr) -> Expr {
        id: "simplify.trigsimp", owner: "simplification", checker: Equivalence,
        domain: "scalar expression; evidence certifies equivalence only", summary: "Simplify trigonometric expressions.", example: "trigsimp(sin(x)**2+cos(x)**2) -> 1"
    }
    FullSimplify(expr: Expr) -> Expr {
        id: "simplify.full_simplify", owner: "simplification", checker: FullSimplify,
        domain: "scalar expression; evidence certifies whole-result equivalence", summary: "Search for a shorter equivalent expression using applicable guarded identities.", example: "full_simplify(sin(x)**2+cos(x)**2) -> 1 for real x"
    }
}
impl Declaration {
    pub const fn check_only(&self) -> bool {
        matches!(
            self.op,
            Op::BranchEquivalence
                | Op::FactorList
                | Op::SqfList
                | Op::Cofactors
                | Op::Jordan
                | Op::Lu
                | Op::Cholesky
        )
    }
    pub const fn revision(&self) -> u32 {
        if matches!(self.op, Op::Eigenvals | Op::Series | Op::Limit) {
            2
        } else {
            1
        }
    }
    pub const fn default_minimum(&self) -> Evidence {
        Evidence::Unsupported
    }
    pub const fn has_c_surface(&self) -> bool {
        !self.check_only()
            && !matches!(
                self.op,
                Op::LinearSolve | Op::FiniteSolve | Op::ConvertUnits | Op::IntegralWitness
            )
    }
    pub fn row(&self) -> Value {
        let levels = if self.checker == Checker::None {
            vec!["unsupported", "failed"]
        } else {
            Evidence::ALL.map(Evidence::as_str).to_vec()
        };
        let surfaces: &[&str] = if self.has_c_surface() {
            &["c_schema_v1"]
        } else {
            &[]
        };
        let mut value = json!({"id":self.id,"revision":self.revision(),"name":self.name,"owner_lane":self.owner,
            "parameters":self.parameters.iter().map(|(name,t)| json!({"name":name,"type":format!("{t:?}"),"required":true})).collect::<Vec<_>>(),
            "result":format!("{:?}",self.result),"domain":self.domain,"unknown_conditions":"reject_or_preserve_explicit_guard",
            "purity":"context_read","determinism":"fixed_context_and_thread_parameters","context_affinity":"same_context",
            "cost":"bounded_native","checker":format!("{:?}",self.checker),"trace":false,"certificate":false,
            "evidence":{"levels":levels,"minimum_parameter":"minimum_evidence","default_minimum":self.default_minimum().as_str(),"fails_closed":true,"check_supported":false},
            "summary":self.summary,"example":self.example,"surfaces":surfaces,"status":"agent_pilot"});
        if self.check_only() {
            value["run_supported"] = json!(false);
        }
        if self.check_only()
            || matches!(
                self.op,
                Op::Eigenvals
                    | Op::Series
                    | Op::Limit
                    | Op::Inv
                    | Op::LinearSolve
                    | Op::ConvertUnits
                    | Op::IntegralWitness
            )
        {
            value["side_conditions"] = json!(self.domain);
            value["evidence"]["highest"] = json!("proved");
        }
        let coverage = match self.checker {
            Checker::Roots
            | Checker::RootMultiplicities
            | Checker::RankNullity
            | Checker::FiniteEnumeration => &Completeness::ALL[..],
            Checker::Ode => &[Completeness::Unknown, Completeness::SoundOnly],
            _ => &[Completeness::Unknown],
        };
        if coverage.contains(&Completeness::CompleteCertified)
            || matches!(self.op, Op::Series | Op::Limit | Op::BranchEquivalence)
        {
            value["certificate"] = json!(true);
        }
        value["evidence"]["completeness_levels"] =
            json!(coverage.iter().map(|v| v.as_str()).collect::<Vec<_>>());
        if let Some(audit) = crate::checker_audit::provenance(self.id) {
            value["evidence"]["audit"] = audit;
        }
        value
    }
}
pub fn declaration(id: &str) -> Option<&'static Declaration> {
    OPERATIONS.iter().find(|d| d.id == id)
}

/// Suggested browsing order for common agent requests, independent of manifest
/// serialization order and evidence policy.
pub const AGENT_DEMAND: &[&str] = &[
    "solvers.solve",
    "solvers.solveset",
    "calculus.integrate",
    "calculus.integrate_definite",
    "calculus.limit",
    "calculus.series",
    "simplify.simplify",
    "simplify.full_simplify",
    "simplify.trigsimp",
    "calculus.diff",
    "polys.factor",
    "algebra.expand",
    "polys.roots",
    "matrix.det",
    "matrix.inv",
    "matrix.eigenvals",
    "solvers.dsolve",
    "calculus.summation",
    "polys.gcd",
    "core.subs",
    "core.evaluate",
];
