"""Public names, members, keyword arguments, signatures and bases that
``just api-surface`` found missing or different, compared live with SymPy:
re-exported names, ``poly_from_expr``/``gff`` and function options,
``GroebnerBasis`` as a ``Basic``, SymPy's signature defaults, domain and
``DMP`` members and quirks, explicit ``None`` arguments told apart from
omitted ones (and failing where SymPy's fail), agca ideals, Gaussian
domains, ``Options``, ``manualintegrate`` rules and newly provided names.
SymPy's outcomes come from the reference cache."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome
from relational_display import assert_relational_display

from just.coverage._api_surface_rules import format_signature, signature_of

# --- from test_api_surface_fixes.py
REEXPORTS_AND_OPTIONS = [
    # names SymPy's packages re-export
    "mod('simplify').separatevars(x*y + x)",
    "mod('simplify').rcollect((x + y)*x + x, x)",
    "mod('simplify').kroneckersimp(KroneckerDelta(x, y)**2)",
    "mod('simplify').ratsimpmodprime((x + y**5 + y)/(x - y), [x*y**5 - x - y], x, y, order='lex')",
    "type(mod('simplify').EPath('/*')).__name__",
    "mod('simplify').epath('/*', [x, y])",
    "mod('core').check_assumptions(Integer(-1), positive=True)",
    "mod('core').failing_assumptions(Integer(-1), positive=True, integer=True)",
    "sorted(mod('core').common_assumptions([Integer(1), Integer(2)], ['positive', 'integer']).items())",
    "mod('core').trailing(48)",
    "mod('core').prod([2, 3, 4])",
    "mod('core').arity(lambda a, b: a)",
    "mod('solvers').check_assumptions(Integer(1), positive=True)",
    "mod('polys').apart_list(1/(x**2 - 1))",
    "mod('polys').assemble_partfrac_list(mod('polys').apart_list(1/(x**2 - 1)))",
    "mod('integrals').singularityintegrate(SingularityFunction(x, 1, 2), x)",
    "mod('logic.boolalg').integer_to_term(5, 4)",
    "mod('core.backend').var('zz')",
    "sorted(n for n in ['rep_innerproduct', 'rep_expectation', 'integrate_result', 'get_basis', 'enumerate_states'] if hasattr(mod('physics.quantum'), n))",
    # poly_from_expr and gff
    "poly_from_expr(x**2 + y)",
    "poly_from_expr(Poly(x + 1))",
    "poly_from_expr(x**2 + y, y, domain='QQ[x]')",
    "mod('polys.polytools').poly_from_expr(x*y, x)",
    "poly_from_expr(Integer(1))",
    "(lambda e: (str(e), e.seq, e.orig, e.origs))(catch(lambda: poly_from_expr(Integer(1))))",
    "gff(x**2 - x)",
    # options SymPy's functions accept
    "degree_list(x**2*y, gens=[x, y])",
    "degree_list(x**2*y, x, y, polys=True)",
    "degree_list(x**2*y, y, x)",
    "degree_list(Poly(x**2*y, x, y), y, x)",
    "degree_list(x**2*y, x, y, frac=True)",
    "viete(x**2 + 2*x + 1, None, x, domain='QQ')",
    "viete(a*x**2 + b*x + c, [r, s], x)",
    "viete(x**2 + 1, None, x, polys=True)",
    "symmetrize(x**2 + y**2, x, y, formal=True)",
    "symmetrize([x**2 + y**2, x*y + 1], x, y, symbols=symbols('p q'))",
    "symmetrize([x**2 + y**2, x - y], x, y, formal=True)",
    "symmetrize(x**2 + y**2, x, y, polys=True)",
    "symmetrize(x**2 + y**2, x, y, domain='QQ')",
    # Max / Min
    "(Max.zero, Max.identity, Min.zero, Min.identity)",
    "(Max(x, y).fdiff(1), Max(x, y, a).fdiff(2), Min(x, y).fdiff(2), Min(x, y, a).fdiff(1))",
    "Max(x, y).fdiff(3)",
    # Matrix
    "Matrix([[1, 2], [2, 3], [3, 4]]).solve_least_squares(Matrix([1, 2, 3]))",
    "Matrix([[1, 2], [2, 3], [3, 4]]).solve_least_squares(Matrix([1, 2, 3]), method='QR')",
    "Matrix([[1, 2], [2, 3], [3, 4]]).solve_least_squares(Matrix([1, 2, 3]), method='LDL')",
    "Matrix([[1, 2], [2, 3], [3, 4]]).solve_least_squares(Matrix([1, 2, 3]), method='LU')",
    "Matrix([[1, 2], [2, 4], [3, 6]]).solve_least_squares(Matrix([1, 2, 3]), method='PINV')",
    "Matrix([[1, x], [x, 3]]).solve_least_squares(Matrix([1, 2]), method='bogus')",
    "Matrix.from_dok(3, 3, {(0, 0): 1, (1, 2): 3, (2, 1): x})",
    "type(ImmutableMatrix.from_dok(2, 3, {(1, 2): 4})).__name__",
    "ImmutableMatrix.from_dok(2, 3, {(1, 2): 4})",
    "Matrix([[1, 2], [3, 4]]).inverse_BLOCK()",
    "(Matrix([0]).is_zero, SparseMatrix([0]).is_zero, Matrix.is_zero)",
    # other members
    "pi.approximation(Integer)",
    "Subs(x + y, x, 1).bound_symbols",
    "Derivative(f(x, y), y, x).canonical",
    "Derivative(f(x, y), y, x, y).canonical",
    "(exp_polar(x).exp, exp(x).exp)",
    "Complement.reduce(Interval(0, 2), Interval(1, 3))",
    "SymmetricDifference.reduce(Interval(0, 2), Interval(1, 3))",
    "Piecewise((x, x > 0), (0, True)).piecewise_integrate(x)",
    "PolynomialError().new()",
    "(Array([[1, 2]]).kind, Array([]).kind, Array([Symbol('q', commutative=False)]).kind)",
    "Array([1]).kind is mod('tensor.array.ndim_array').ArrayKind()",
    "str(mod('physics.quantum.cartesian').XKet('x').operators)",
    "mod('physics.quantum.state').Ket('k').operators",
    # DefinedFunction bases
    "[issubclass(c, mod('core.function').DefinedFunction) for c in (totient, mobius, primepi, carmichael, divisor_sigma, kronecker_symbol)]",
    "(totient(12), totient(r), mobius(30), primepi(100), divisor_sigma(12, 2), legendre_symbol(3, 7))",
    "(udivisor_sigma(12), primenu(30), primeomega(24), reduced_totient(12), jacobi_symbol(3, 7))",
    "issubclass(mod('functions.special.hyper').HyperRep_atanh, mod('core.function').DefinedFunction)",
    "hyperexpand(hyper([1, 1], [2], x))",
    # SymPy's parameter names, as keywords
    "mod('concrete.delta').deltasummation(KroneckerDelta(a, b), limit=(a, 0, 5))",
    "mod('concrete.delta').deltaproduct(KroneckerDelta(a, b) + 1, limit=(a, 1, 2))",
    "mod('concrete.summations').eval_sum_residue(1/(a**2 + 1), i_a_b=(a, -oo, oo))",
    "mod('polys.subresultants_qq_zz').euclid_amv(f=x**3 - x, g=x**2 + 1, x=x)",
    "mod('polys.subresultants_qq_zz').subresultants_amv(f=x**3 - x, g=x**2 + 1, x=x)",
    "mod('polys.subresultants_qq_zz').subresultants_sylv(f=x**3 - x, g=x**2 + 1, x=x)",
    "mod('polys.subresultants_qq_zz').modified_subresultants_sylv(f=x**3 - x, g=x**2 + 1, x=x)",
    "(mod('polys.subresultants_qq_zz').rotate_l(L=[1, 2, 3], k=1), mod('polys.subresultants_qq_zz').rotate_r(L=[1, 2, 3], k=1))",
]

# --- from test_api_surface_fixes_2.py
GROEBNER = [
    "isinstance(groebner([x**2 + y, x*y - 1], x, y), Basic)",
    "groebner([x**2 + y, x*y - 1], x, y, order='grevlex').args",
    "groebner([x**2 + y, x*y - 1], x, y, order='grevlex')",
    "Tuple(groebner([x**2 + y, x*y - 1], x, y, order='grevlex'))",
    "srepr(groebner([x**2 + y, x*y - 1], x, y))",
    "pretty(groebner([x**2 + y, x*y - 1], x, y, order='grevlex'))",
    "latex(groebner([x**2 + y, x*y - 1], x, y))",
    "sorted(groebner([x**2 + y, x*y - 1], x, y).free_symbols, key=str)",
    "sorted(groebner([x**2 + y, x*y - 1], x, y).atoms(), key=str)",
    "groebner([x**2 + y, x*y - 1], x, y).has(x)",
    "(lambda G: G.func(*G.args))(groebner([x**2 + y, x*y - 1], x, y, order='grevlex'))",
    "groebner([x**2 + y, x*y - 1], x, y).subs(y, 2)",
    "groebner([x**2 + y, x*y - 1], x, y).xreplace({y: x})",
    "groebner([x**2 + y, x*y - 1], x, y, order='grevlex') == groebner([x**2 + y, x*y - 1], x, y)",
    "groebner([x**2 + y, x*y - 1], x, y) == groebner([x**2 + y, x*y - 1], x, y)",
    "groebner([x**2 + y, x*y - 1], x, y) == [x + y**2, y**3 + 1]",
    "(lambda G: (list(G), G[0], len(G), G.exprs, G.gens, G.domain, G.order))(groebner([x**2 + y, x*y - 1], x, y))",
    "groebner([x**2 + y, x*y - 1], x, y, order='grevlex').fglm('lex')",
    "groebner([x**2 + y, x*y - 1], x, y).reduce(x**3)",
    "groebner([x**2 + y, x*y - 1], x, y).contains(x**2 + y)",
    "groebner([x**2 + y, x*y - 1], x, y).is_zero_dimensional",
    "groebner([], x)",
    "groebner([x**2 + y, x*y - 1], x, y, polys=True)",
    "GroebnerBasis([x**2 - 1], x).polys",
    "__import__('pickle').loads(__import__('pickle').dumps(groebner([x**2 + y], x, y, order='grevlex')))",
    "__import__('copy').deepcopy(groebner([x**2 + y], x, y, order='grevlex'))",
]

# SymPy's signatures (defaults as SymPy's objects), and calls using them
SIGNATURE_DEFAULTS = [
    "sig(simplify)",
    "sig(powsimp)",
    "sig(symbols)",
    "sig(count_ops)",
    "sig(mod('simplify.fu').fu)",
    "sig(cancel)",
    "sig(factor)",
    "[sig(getattr(mod('polys.rings'), n)) for n in ('ring', 'xring', 'vring')]",
    "[sig(getattr(mod('polys.fields'), n)) for n in ('field', 'xfield', 'vfield')]",
    "[sig(getattr(mod('concrete.guess'), n)) for n in ('find_simple_recurrence', 'guess_generating_function', 'guess_generating_function_rational', 'rationalize')]",
    "sig(mod('polys.polyfuncs').rational_interpolate)",
    "sig(mod('polys.specialpolys').random_poly)",
    "sig(mod('polys.matrices.eigen').dom_eigenvects)",
    "sig(mod('multipledispatch.conflict').edge)",
    "[sig(getattr(mod('holonomic'), n)) for n in ('from_meijerg', 'from_hyper', 'expr_to_holonomic')]",
    "[sig(f) for f in (difference_delta, mod('series.kauers').finite_diff, mod('series.formal').compute_fps)]",
    "[sig(f) for f in (mod('core.traversal').use, mod('core.traversal').walk, mod('simplify.simplify').bottom_up, mod('simplify.simplify').walk)]",
    "[sig(f) for f in (cse, mod('simplify.trigsimp').trigsimp_groebner, mod('core.evalf').pure_complex)]",
    "sig(mod('plotting.plot_implicit').plot_implicit)",
    "[sig(getattr(mod('tensor.tensor'), n)) for n in ('canon_bp', 'contract_metric', 'get_coeff', 'get_lines', 'riemann_cyclic', 'riemann_cyclic_replace', 'tensor_mul')]",
    "[sig(getattr(mod('tensor.array.expressions.from_array_to_matrix'), n)) for n in ('convert_array_to_matrix', 'identify_hadamard_products', 'identify_removable_identity_matrices', 'remove_identity_matrices')]",
    "[sig(getattr(mod('tensor.array.expressions.array_expressions'), n)) for n in ('get_rank', 'get_shape')]",
    "type(mod('core.traversal').walk).__name__",
    "list(mod('core.traversal').walk(x + y*a, Add, Mul))",
    "simplify(sin(x)**2 + cos(x)**2, ratio=1.7, measure=count_ops)",
    "powsimp(x**a*x**b, deep=False, combine='exp', force=False, measure=count_ops)",
    "symbols('p q', cls=Dummy)[0].is_Dummy",
    "symbols('p', cls=Function)",
    "count_ops(x + y*a, visual=True)",
    "mod('simplify.fu').fu(sin(x)**2 + cos(x)**2)",
    "cancel((x**2 - 1)/(x - 1), _signsimp=False)",
    "factor(x**2 - 1, deep=True)",
    "mod('polys.rings').ring('p q', ZZ)",
    "mod('polys.fields').xfield('p q', QQ)",
    "(lambda g: (mod('polys.rings').vring('pp qq', ZZ, lex), g['pp']*g['qq'])[1])(globals())",
    "(lambda g: (mod('polys.fields').vfield('uu', QQ), 1/g['uu'])[1])(globals())",
    "mod('concrete.guess').find_simple_recurrence([1, 1, 2, 3, 5, 8, 13])",
    "mod('concrete.guess').guess_generating_function([1, 2, 4, 8, 16, 32])",
    "mod('concrete.guess').guess_generating_function_rational([1, 2, 4, 8, 16, 32])",
    "mod('polys.polyfuncs').rational_interpolate([(1, 2), (2, 3), (3, 4)], 1)",
    "mod('holonomic').from_meijerg(meijerg(([], []), ([0], []), x))",
    "mod('multipledispatch.conflict').edge((int,), (object,))",
    "mod('tensor.tensor').canon_bp(Integer(2))",
]

# domain members, kinds and parameter names
DOMAIN_MEMBERS = [
    "ZZ.factorial(5)",
    "ZZ.log(ZZ(9), ZZ(2))",
    "QQ.log(1, 2)",
    "ZZ.free_module(2)",
    "ZZ.ideal(2)",
    "QQ.quotient_ring([1])",
    "ZZ / [2]",
    "(RR.dps, RR.precision, RR.tolerance, RR.has_default_precision, CC.dps, CC.precision)",
    "(GF(7).dom, GF(7).mod)",
    "(ZZ[x].gens, ZZ[x].symbols, ZZ[x].ngens, ZZ[x].domain, ZZ[x].order)",
    "(QQ.frac_field(x).gens, QQ.frac_field(x).order, ZZ.frac_field(x).factorial(3))",
    "[getattr(type(ZZ[x]), n) for n in ('gens', 'symbols', 'ngens', 'domain')]",
    "QQ.old_poly_ring(x).ideal(x**2)",
    "QQ.old_poly_ring(x) / [x**2]",
    "QQ.old_poly_ring(x).free_module(2)",
    "type(mod('polys.polyconfig').using).__name__",
    "sig(mod('polys.polyconfig').using)",
    "(lambda m: [m.using(groebner='f5b').__enter__(), m.query('groebner')])(mod('polys.polyconfig'))",
    "(lambda c: [next(c) for _ in range(5)])(mod('polys.numberfields.utilities').coeff_search(2, 1))",
    "sig(mod('polys.numberfields.utilities').coeff_search)",
    "[sig(getattr(mod('polys.densebasic'), n)) for n in ('poly_LC', 'poly_TC', 'dmp_LC', 'dup_LC')]",
    "mod('polys.densebasic').poly_LC(f=[ZZ(2), ZZ(1)], K=ZZ)",
    "[sig(getattr(mod('polys.ring_series'), n)) for n in ('rs_square', 'rs_trunc', 'rs_exp')]",
    "(lambda R, X: mod('polys.ring_series').rs_trunc(p1=X**3 + X + 1, x=X, prec=2))(*mod('polys.rings').ring('X', QQ))",
    "[sig(getattr(mod('matrices.expressions.matmul'), n)) for n in ('any_zeros', 'combine_one_matrices', 'combine_powers', 'distribute_monom', 'factor_in_front', 'merge_explicit', 'remove_ids')]",
    "sig(mod('matrices.expressions.blockmatrix').deblock)",
    "mod('matrices.expressions.matmul').remove_ids(mul=MatMul(MatrixSymbol('A', 2, 2), Identity(2)))",
]

# --- from test_api_surface_fixes_3.py
DOMAIN_QUIRKS = [
    "ZZ[x].factorial(3)",
    "ZZ.frac_field(x).factorial(3)",
    "type(ZZ.frac_field(x).factorial(3)).__name__",
    "QQ.factorial(3)",
    "ZZ.factorial(5), ZZ.factorial(Integer(4)), ZZ.factorial(2.5), ZZ.factorial(Rational(1, 2))",
    "ZZ.factorial('a')",
    "(ZZ.factorial(2000), ZZ.factorial(-1) == ZZ.factorial(1000))[1]",
    "repr(CC.tolerance), repr(RR.tolerance)",
    "type(CC.tolerance).__name__",
    "ZZ[x].dtype(6)",
    "ZZ[x].dtype({(1,): 2}), ZZ[x].dtype([((1,), 3)])",
    "ZZ[x].dtype(Integer(2))",
    "ZZ.frac_field(x).dtype(6)",
    "EX(1).foo",
    "EX.foo",
    "QQ.foo",
    "QQ(1).foo",
    "ZZ.foo",
    "ZZ[x].foo",
    "ZZ[x](1).foo",
    "ZZ.frac_field(x).foo",
    "ZZ.frac_field(x)(1).foo",
    "RR.foo",
    "CC.foo",
    "GF(5).foo",
    "QQ_I.foo",
    "ZZ_I.foo",
    "ZZ_I(1).foo",
    "QQ_I(1).foo",
    "QQ.algebraic_field(sqrt(2)).foo",
    "QQ.algebraic_field(sqrt(2))(1).foo",
    "Poly(x).rep.foo",
]

# An explicit None is passed on (and fails where SymPy's fails), unlike
# an omitted argument.
EXPLICIT_NONE = [
    "symbols('a', cls=None)",
    "symbols('a b', cls=None)",
    "var('a', cls=None)",
    "simplify(x, ratio=None)",
    "simplify(sin(x)**2 + cos(x)**2, ratio=None)",
    "simplify(x*y + x, ratio=None)",
    "simplify(factorial(x)/factorial(x - 1), ratio=None)",
    "simplify(factorial(x + 1), ratio=None)",
    "simplify(x, measure=None)",
    "simplify(sin(x)**2 + cos(x)**2, measure=None)",
    "simplify(x*y + x, ratio=oo)",
    "simplify(sin(x)**2 + cos(x)**2, ratio=Integer(2))",
    "mod('concrete.guess').rationalize(pi.evalf(), maxcoeff=None)",
    "difference_delta(a**2, a, step=None)",
    "difference_delta(a**2, a)",
    "mod('series.kauers').finite_diff(x**2, x, None)",
    "mod('series.kauers').finite_diff(x**2, x)",
    "mod('series.formal').compute_fps(exp(x), x, dir=None)",
    "mod('series.formal').compute_fps(exp(x), x, x0=None)",
    "cse([x*y + 1, x*y], order=None)",
    "cse([x*y + 1, x*y], ignore=None)",
    "use(x + 1, expand, args=None)",
    "mod('simplify.trigsimp').trigsimp_groebner(sin(x)**2, hints=None)",
    "prod([1, 2], start=None)",
    "prod([1, 2])",
    "mod('utilities.iterables').runs([1, 2, 1], op=None)",
    "list(mod('utilities.iterables').rotations([1, 2, 3], dir=None))",
    "list(mod('utilities.iterables').rotations([1, 2, 3]))",
    "str(mod('matrices.dense').list2numpy([1, 2], dtype=None).dtype)",
    "str(mod('matrices.dense').matrix2numpy(Matrix([1, 2]), dtype=None).dtype)",
    "str(mod('matrices.dense').list2numpy([1, 2]).dtype)",
    "next(numbered_symbols(prefix=None))",
    "next(numbered_symbols(exclude=None))",
    "nsimplify(0.5, constants=None)",
    "sqrtdenest(sqrt(5 + 2*sqrt(6)), max_iter=None)",
    "sqrtdenest(sqrt(5 + 2*sqrt(6)), max_iter=2.0)",
    "mod('simplify.simplify').nc_simplify(x, deep=None)",
    "limit(1/x, x, 0, dir=None)",
    "Limit(1/x, x, 0, dir=None)",
    "limit(1/x, x, 0, dir=Symbol('-'))",
    "mod('series.gruntz').gruntz(1/x, x, 0, dir=None)",
    "mod('core.symbol').uniquely_named_symbol('x', (x,), compare=None)",
    "mod('core.symbol').uniquely_named_symbol('x', exprs=None)",
    "Wild('w', exclude=None)",
    "Wild('w', properties=None)",
]

# Names SymPy's modules define that bela now provides
PROVIDED_NAMES = [
    "[f(3, 7) for f in (mod('ntheory.egyptian_fraction').egypt_greedy, mod('ntheory.egyptian_fraction').egypt_graham_jewett, mod('ntheory.egyptian_fraction').egypt_takenouchi, mod('ntheory.egyptian_fraction').egypt_golomb)]",
    "mod('ntheory.egyptian_fraction').egypt_greedy(4, 1)",
    "mod('ntheory.egyptian_fraction').egypt_harmonic(Rational(5, 2))",
    "mod('ntheory.egyptian_fraction').egypt_harmonic(Rational(1, 3))",
    "mod('physics.quantum.spin').m_values(Rational(3, 2))",
    "mod('physics.quantum.spin').m_values(1)",
    "type(mod('physics.quantum.spin').m_values(1)[0]).__name__",
    "mod('physics.quantum.spin').m_values(Rational(1, 3))",
    "mod('physics.quantum.spin').m_values(Symbol('j'))",
    "mod('physics.mechanics').vector.__name__.split('.', 1)[1]",
    "mod('physics.vector.functions').vsprint(mod('physics.vector').dynamicsymbols('q').diff())",
    "sorted(mod('physics.vector.functions').__all__)",
    "mod('tensor.array').ArrayKind(Integer.kind)",
    "'ArrayKind' in mod('tensor.array').__all__",
    "[(n, getattr(mod('polys.domains.groundtypes'), n)) for n in ('PythonInteger', 'PythonReal', 'PythonComplex', 'gmpy_gcd', 'gmpy_qdiv')]",
    "mod('polys.domains.groundtypes').python_gcd(12, 18)",
    "mod('polys.domains.groundtypes').factorial(10), mod('polys.domains.groundtypes').factorial(2.5)",
    "mod('polys.domains.groundtypes').GMPYInteger(3).__class__.__name__",
    "[getattr(mod('polys.rootisolation'), n) for n in ('Q1', 'Q2', 'Q3', 'Q4', 'A1', 'A2', 'A3', 'A4', 'OO')]",
    "[getattr(mod('ntheory.factor_'), n + '_msg') for n in ('trial_int', 'trial', 'rho', 'pm1', 'ecm', 'factor', 'fermat', 'complete')]",
    "mod('polys.euclidtools').HEU_GCD_MAX, mod('polys.heuristicgcd').HEU_GCD_MAX",
    "mod('matrices.eigen').eigenvals_error_message",
    "mod('printing.python').STRPRINT",
    "mod('polys.polyutils').illegal_types, mod('polys.polyutils').finf",
    "mod('sets.conditionset').adummy, mod('holonomic.holonomic').x_1, mod('assumptions.sathandlers').x",
    "sorted(map(str, mod('assumptions.predicates.common').binrelpreds.items()))",
    "mod('core.cache').USE_CACHE, mod('core.cache').scs, mod('core.cache').SYMPY_CACHE_SIZE",
    "mod('matrices.matrixbase').a2idx(-1, 3)",
    "mod('simplify.simplify').dotprodsimp(x*(x + 1) + x)",
    "mod('simplify.simplify').dotprodsimp(x*(x + 1) + x, withsimp=True)",
    "mod('simplify.simplify').dotprodsimp(x + 1, True)",
    "mod('simplify.simplify').dotprodsimp((x**2 - 1)/(x - 1) + (x**2 - 4)/(x - 2) + x*y, True)",
]

# Members bela now has
PROVIDED_MEMBERS = [
    "Poly(x**2 + 1).per(mod('polys.polyclasses').DMP([ZZ(1), ZZ(1)], ZZ), gens=[y])",
    "Poly(x**2 + 1).per(mod('polys.polyclasses').DMP([ZZ(1), ZZ(1)], ZZ))",
    "Poly(x*y + 1).per(mod('polys.polyclasses').DMP([[ZZ(2)]], ZZ), remove=0)",
    "Poly.new(Poly(x**2 + 1).rep, x)",
    "Poly.new(Poly(x**2 + 1).rep, x).args",
    "Poly.new(Poly(x**2 + 1).rep, x, y)",
    "Poly.new(3, x)",
    "Poly.new(mod('polys.polyclasses').DMP([QQ(1, 2), QQ(1)], QQ), y)",
    "RR.to_rational(RR(0.5)), RR.to_rational(RR(0.1)), RR.to_rational(RR(3.14159265))",
    "RR.to_rational(RR(0.1), limit=False)",
    "RealField(prec=20).to_rational(RealField(prec=20)(0.1))",
    "RR.to_rational(1.5)",
]

# --- from test_api_surface_fixes_4.py
# An explicit None is passed on and fails where SymPy's fails.
EXPLICIT_NONE_FAILURES = [
    "simplify(x*y + x, measure=None)",
    "use(x + 1, expand, kwargs=None)",
    "use(x + 1, sin, kwargs=None)",
    "use(x + 1, expand, kwargs=[1])",
    "use(x + 1, expand, level=1, args=None)",
    "use(x, expand, level=1, args=None)",
    "use(x + 1, print, kwargs=None)",
    "use(x + 1, expand, kwargs={'deep': False})",
    "interpolating_poly(3, x, X=None)",
    "interpolating_poly(3, x, Y=None)",
    "interpolating_poly(3, Integer(1), X=None)",
    "interpolating_poly(3, x, X=[1, 2])",
    "interpolating_poly(2, x, X=[1, 2], Y=[3, 4])",
    "interpolating_poly(2, x, X=[1, 2, 5], Y=[3])",
    "interpolating_poly(2, x, X=(x, 2))",
    "next(numbered_symbols(start=None))",
    "list(zip(range(2), numbered_symbols(start=None)))",
    "list(zip(range(3), numbered_symbols(start=1.5)))",
    "list(zip(range(3), numbered_symbols(start=True)))",
    "list(zip(range(3), numbered_symbols(start=2, exclude=[Symbol('x3')])))",
    "radsimp(1/(1 + sqrt(2)), max_terms=None)",
    "radsimp(x, max_terms=None)",
    "radsimp(1/(1 + sqrt(2) + sqrt(3)), max_terms=1)",
    "radsimp(1/(1 + sqrt(2)), max_terms=-1)",
    "radsimp(1/(1 + sqrt(2)), max_terms=2.5)",
    "mod('holonomic').expr_to_holonomic(sin(x), x, x0=None)",
    "mod('holonomic').expr_to_holonomic(x**2 + 1, x, x0=None)",
    "mod('holonomic').expr_to_holonomic(exp(x), x, x0=None, initcond=False)",
    "x.subs(None)",
    "list(mod('unify').unify(x, y, variables=None))",
    "list(mod('unify').unify(x, y, {}, variables=None))",
    "list(mod('unify').unify(x, x, {}, variables=None))",
    "list(mod('unify').unify(x + 1, y + 1, variables=[x]))",
    "mod('unify.usympy').deconstruct(x, None)",
]

# Rewrite rules are functions returning generators, as SymPy's.
REWRITE = [
    "type(mod('unify').rewriterule(x, y)).__name__",
    "mod('unify').rewriterule(x, y).__name__",
    "mod('unify').rewriterule(x, y).__qualname__",
    "type(mod('unify').rewriterule(x, y, variables=(x,))(Integer(3))).__name__",
    "list(mod('unify').rewriterule(x, y, variables=(x,))(Integer(3)))",
    "list(mod('unify.rewrite').rewriterule(x + y, x**y, [x, y], lambda x, y: x.is_integer)(a + 3))",
    "list(mod('unify').rewriterule(x, y, variables=(x,), condition=lambda x: False)(Integer(3)))",
    "list(mod('unify').rewriterule(x, y, variables=None)(x))",
    "type(mod('unify').rewriterule(x, y, variables=None)).__name__",
    "mod('unify').rewriterule(x, y)(1, 2, 3)",
]

# `ZZ.to_sympy` and `QQ.to_sympy` of what isn't an element, and
# `Poly.per` with no generators left
SHARED_DOMAINS = [
    "ZZ.to_sympy('3'), ZZ.to_sympy(3.5), ZZ.to_sympy(True)",
    "ZZ.to_sympy(None)",
    "QQ.to_sympy('3')",
    "QQ.to_sympy(3.5)",
    "QQ.to_sympy(None)",
    "QQ.to_sympy(True), QQ.to_sympy(QQ(1, 2)), ZZ.to_sympy(ZZ(-4))",
    "Poly(x**2 + 1).per(mod('polys.polyclasses').DMP([ZZ(3)], ZZ).to_list()[0], remove=0)",
    "Poly(x**2 + 1, x, domain=QQ).per(QQ(1, 2), remove=0)",
]

# Members bela now has: Gaussian domains, ANP and DMF
GI = "mod('polys.domains.gaussiandomains')"
PC = "mod('polys.polyclasses')"
POLYCLASS_MEMBERS = [
    "ZZ_I.imag_unit, ZZ_I.units, ZZ_I.mod, ZZ_I.dom",
    "QQ_I.imag_unit, QQ_I.units, QQ_I.mod, QQ_I.dom",
    "ZZ_I.normalize(ZZ_I(-1, 2)), ZZ_I.normalize(ZZ_I(-1, 2), ZZ_I(3), ZZ_I(0, 1))",
    "ZZ_I.normalize(ZZ_I(0)), ZZ_I.normalize(ZZ_I(2, -5))",
    "QQ_I.normalize",
    "ZZ_I.is_Exact, ZZ_I.is_Numerical, ZZ_I.has_assoc_Ring, ZZ_I.has_assoc_Field",
    f"[hasattr({GI}.GaussianDomain, n) for n in ('to_sympy', 'from_ZZ', 'from_QQ_python', 'canonical_unit', 'is_Exact')]",
    "ZZ_I.from_ZZ(ZZ(3), ZZ), QQ_I.from_QQ(QQ(1, 2), QQ), ZZ_I.canonical_unit(ZZ_I(-1, 2))",
    f"{GI}.GaussianInteger.new(1, 2), {GI}.GaussianRational.new(QQ(1, 2), 2)",
    "type(ZZ_I.imag_unit).__name__, ZZ_I(1, 2).base, QQ_I(1, 2).base",
    f"{PC}.ANP([QQ(1), QQ(2)], [QQ(1), QQ(0), QQ(-2)], QQ).to_sympy_dict()",
    f"{PC}.ANP([1, 2], [1, 0, -2], ZZ).convert(QQ)",
    f"{PC}.ANP([QQ(1), QQ(2)], [QQ(1), QQ(0), QQ(-2)], QQ).convert(QQ)",
    f"{PC}.ANP([QQ(1), QQ(2)], [QQ(1), QQ(0), QQ(-2)], QQ).per({PC}.DMP([QQ(3)], QQ))",
    f"{PC}.DMF(([[1]], [[2], [1]]), ZZ).ground_new(([[3]], [[1]]))",
    f"{PC}.DMF(([1, 1], [1, 2]), ZZ).per([2, 2], [2, 4])",
    f"{PC}.DMF(([1, 1], [1, 2]), ZZ).per([2, 2], [2, 4], cancel=False)",
    f"{PC}.DMF(([[1]], [[2], [1]]), ZZ).per([2, 2], [2, 4], kill=True)",
    f"{PC}.DMF(([1, 1], [1, 2]), ZZ).half_per([1, 2])",
    f"{PC}.DMF(([[1]], [[2], [1]]), ZZ).half_per([1, 2], kill=True)",
    f"{PC}.DMF(([1, 1], [1, 2]), ZZ).half_per([1, 2], kill=True)",
    f"(lambda t: (t[0], t[1], t[3], t[4], t[2]([1], [2])))({PC}.DMF(([1, 1], [1, 2]), ZZ).poly_unify({PC}.DMP([1, 3], ZZ)))",
    f"(lambda t: (t[0], t[1], t[3], t[4], t[2]([1], [2])))({PC}.DMF(([1, 1], [1, 2]), ZZ).poly_unify({PC}.DMP([QQ(1, 2), QQ(3)], QQ)))",
    f"(lambda t: (t[0], t[1], t[3], t[4]))({PC}.DMF(([1, 1], [1, 2]), ZZ).frac_unify({PC}.DMF(([1], [1, 3]), QQ)))",
    f"{PC}.DMF(([1, 1], [1, 2]), ZZ).frac_unify({PC}.DMP([1, 3], ZZ))",
    f"{PC}.DMF(([1, 1], [1, 2]), ZZ).poly_unify({PC}.DMP([[1]], ZZ))",
    "(lambda o: (o.domain, o.gens, o.all, o.auto, o.expand, o.sort, o.wrt))(mod('polys.polyoptions').Options((x,), {'domain': 'QQ'}))",
    "(lambda o: (o.field, o.order, o.include, o.gen, o.polys, o.method, o.modulus))(mod('polys.polyoptions').Options((x, y), {'field': True, 'order': 'grlex'}))",
    "type(mod('polys.polyoptions').Options.domain).__name__",
    "QQ.old_poly_ring(x).ideal(x).is_prime()",
    "QQ.old_poly_ring(x).ideal(x).radical()",
    "QQ.old_poly_ring(x).ideal(x).depth(), QQ.old_poly_ring(x).ideal(x).height()",
    "QQ.old_poly_ring(x).ideal(x).saturate(QQ.old_poly_ring(x).ideal(x))",
    "QQ.old_poly_ring(x).ideal(x**2).intersect(QQ.old_poly_ring(x).ideal(x**3))",
    "[hasattr(mod('polys.agca.ideals').Ideal, n) for n in ('contains', 'is_maximal', 'is_principal', 'reduce_element', 'union')]",
]

# --- from test_api_surface_fixes_5.py
# Round four's members, by behaviour.
IDEAL = "QQ.old_poly_ring(x).ideal"
OPTS = "mod('polys.polyoptions').Options"
IDEAL_GAUSSIAN_OPTIONS_MEMBERS = [
    f"{IDEAL}(x).is_maximal()",
    f"{IDEAL}(x).is_principal()",
    f"{IDEAL}(x).is_zero(), {IDEAL}(x).is_whole_ring()",
    f"{IDEAL}(x).union({IDEAL}(x**2))",
    f"{IDEAL}(x).contains(x**2)",
    f"{IDEAL}(x).quotient({IDEAL}(x**2))",
    f"{IDEAL}(x).is_primary()",
    f"{IDEAL}(x).is_radical()",
    f"{IDEAL}(x).subset([x**2])",
    "QQ.old_poly_ring(x, y).ideal(x).is_prime()",
    "ZZ_I.to_sympy(ZZ_I(1, 2)), QQ_I.to_sympy(QQ_I(QQ(1, 2), 2))",
    "ZZ_I.from_sympy(1 + 2*I), QQ_I.from_sympy(I/2)",
    "ZZ_I.from_ZZ_python(3, ZZ), ZZ_I.from_QQ(QQ(3), QQ)",
    "ZZ_I.inject(x)",
    "ZZ_I.is_negative(ZZ_I(-1)), ZZ_I.is_positive(ZZ_I(1))",
    "ZZ_I.canonical_unit(ZZ_I(0, -3)), QQ_I.canonical_unit(QQ_I(0, -3))",
    "ZZ_I.imag_unit**2, QQ_I.units",
    "ZZ_I.get_ring(), ZZ_I.get_field(), QQ_I.get_ring()",
    "QQ_I.as_AlgebraicField()",
    "type(ZZ_I.units[1]).__name__",
    f"{OPTS}((x,), {{'domain': 'QQ'}}).symmetric",
    f"{OPTS}((x,), {{'gaussian': True}}).domain",
    f"{OPTS}((x,), {{}}).extension, {OPTS}((x,), {{}}).frac",
    f"{OPTS}((x,), {{}}).formal, {OPTS}((x,), {{}}).greedy, {OPTS}((x,), {{}}).composite",
    f"{OPTS}((x,), {{}}).split, {OPTS}((x,), {{}}).series, {OPTS}((x,), {{}}).strict",
    f"{OPTS}((x,), {{}}).gaussian",
    f"sorted(n for n in dir({OPTS}) if not n.startswith('_'))",
    "mod('polys.polyclasses').ANP([1, 2], [1, 0, -2], QQ).to_sympy_dict()",
    "mod('polys.polyclasses').ANP([], [1, 0, -2], QQ).to_sympy_dict()",
]

# DMP's remaining methods.
D = "mod('polys.polyclasses').DMP"
K2 = "QQ.algebraic_field(sqrt(2))"
DMP_METHODS = [
    f"{D}([1, 2, 3], ZZ).all_coeffs(), {D}([1, 2, 3], ZZ).all_monoms(), {D}([1, 2, 3], ZZ).all_terms()",
    f"{D}([], ZZ).all_coeffs(), {D}([], ZZ).all_monoms(), {D}([], ZZ).all_terms()",
    f"{D}([QQ(1), QQ(0), QQ(3)], QQ).all_terms()",
    f"{D}([[1], [2]], ZZ).all_coeffs()",
    f"{D}([[1], [2]], ZZ).all_monoms()",
    f"{D}([[1], [2]], ZZ).all_terms()",
    f"{D}([1, 0, -2], ZZ).cauchy_upper_bound()",
    f"{D}([1, 0, -2], ZZ).cauchy_lower_bound()",
    f"{D}([QQ(1, 2), QQ(0), QQ(-3)], QQ).cauchy_upper_bound()",
    f"{D}([QQ(1, 2), QQ(0), QQ(-3)], QQ).cauchy_lower_bound()",
    f"{D}([1, 0, -2], ZZ).mignotte_sep_bound_squared()",
    f"{D}([[1], [2]], ZZ).cauchy_upper_bound()",
    f"{D}([[1], [2]], ZZ).mignotte_sep_bound_squared()",
    f"{D}([1, 0], ZZ).cauchy_lower_bound()",
    f"{D}([QQ(1, 2), QQ(1, 3)], QQ).clear_denoms()",
    f"{D}([[QQ(1, 2)], [QQ(1, 3), QQ(1, 5)]], QQ).clear_denoms()",
    f"{D}([1, 2], ZZ).clear_denoms()",
    f"{D}([1, 0, -2], ZZ).count_real_roots(), {D}([1, 0, -2], ZZ).count_real_roots(inf=0)",
    f"{D}([1, 0, -2], ZZ).count_real_roots(inf=QQ(-1), sup=QQ(3, 2))",
    f"{D}([1, 0, 1], ZZ).count_complex_roots(), {D}([1, 0, 0, -1], ZZ).count_complex_roots(inf=(0, 0), sup=(2, 2))",
    f"{D}([1, 0, 0, 0, 1], ZZ).deflate(), {D}([[1, 0, 0], [], [1]], ZZ).deflate()",
    f"{D}([], ZZ).deflate()",
    f"{D}([[1], [1, 0]], ZZ).eject(ZZ[y])",
    f"{D}([[1], [1, 0]], ZZ).eject(ZZ[y], front=True)",
    f"{D}([ZZ[y](y), ZZ[y](1)], ZZ[y]).inject()",
    f"{D}([ZZ[y](y), ZZ[y](1)], ZZ[y]).inject(front=True)",
    f"{D}([1, 2], ZZ).eq({D}([1, 2], ZZ)), {D}([1, 2], ZZ).eq({D}([1, 2], QQ))",
    f"{D}([1, 2], ZZ).eq({D}([1, 2], QQ), strict=True), {D}([1, 2], ZZ).eq({D}([1, 2], ZZ), strict=True)",
    f"{D}([1, 2], ZZ).ne({D}([1, 3], ZZ)), {D}([1, 2], ZZ).ne({D}([1, 2], QQ), strict=True)",
    f"{D}([1, 2], ZZ).eq(3), {D}([3], ZZ).eq(3), {D}([3], ZZ).ne(3, strict=True)",
    f"{D}([2, 0, -2], ZZ).factor_list_include()",
    f"{D}([[2], [0], [-2]], ZZ).factor_list_include()",
    f"{D}([-3], ZZ).factor_list_include(), {D}([], ZZ).factor_list_include()",
    f"{D}([2, 4, 2], ZZ).sqf_list_include(), {D}([2, 4, 2], ZZ).sqf_list_include(all=True)",
    f"{D}([QQ(1), QQ(2), QQ(1)], QQ).sqf_list_include()",
    f"{D}.from_monoms_coeffs([(2,), (0,)], [1, 3], 0, ZZ)",
    f"{D}.from_monoms_coeffs([(1, 1), (0, 2)], [QQ(1, 2), 3], 1, QQ)",
    f"{D}.from_sympy_list([Integer(1), Rational(1, 2)], 0, QQ)",
    f"{D}.from_sympy_list([[Integer(1)], [Integer(2), Integer(3)]], 1, ZZ)",
    f"{D}([1, 3, 2, 0], ZZ).gff_list(), {D}([QQ(1), QQ(-1), QQ(0)], QQ).gff_list()",
    f"{D}([[1], [2]], ZZ).gff_list()",
    f"{D}([1, 2], ZZ).ground_new(5), {D}([[1], [2]], ZZ).ground_new(5)",
    f"{D}([[1, 0], [1, 0, 0]], ZZ).homogeneous_order(), {D}([[1], [1, 0]], ZZ).homogeneous_order()",
    f"{D}([], ZZ).homogeneous_order(), {D}([3], ZZ).homogeneous_order()",
    f"{D}([[1], [1, 0, 0]], ZZ).homogenize(2), {D}([[1], [1, 0, 0]], ZZ).homogenize(1)",
    f"{D}([1, 1, 1], ZZ).homogenize(1), {D}([[1], [1, 0, 0]], ZZ).homogenize(0)",
    f"{D}([1, 2, 3], QQ).integrate(), {D}([1, 2, 3], QQ).integrate(m=2)",
    f"{D}([[1], [2, 3]], QQ).integrate(j=1), {D}([[1], [2, 3]], QQ).integrate(m=2, j=0)",
    f"{D}([1, 2], QQ).integrate(m=1.0)",
    f"{D}([1, 2], QQ).integrate(j=Integer(0))",
    f"{D}([1, 2], QQ).diff(m=1.0)",
    f"{D}([1, 2], QQ).diff(j=Integer(0))",
    f"{D}([1, 2], QQ).degree(j=1.0)",
    f"{D}([1, 0, -2], ZZ).intervals(), {D}([1, 0, -2], ZZ).intervals(eps=QQ(1, 100))",
    f"{D}([1, 0, -2], ZZ).intervals(inf=0), {D}([1, 0, -2], ZZ).intervals(sqf=True)",
    f"{D}([1, 0, 1], ZZ).intervals(all=True), {D}([1, 0, 1], ZZ).intervals(all=True, sqf=True)",
    f"{D}([1, -2, 1], QQ).intervals(), {D}([1, -2, 1], QQ).intervals(all=True)",
    f"{D}([[1], [2]], ZZ).intervals()",
    f"{D}([1, 0, -2], ZZ).refine_root(1, 2, eps=QQ(1, 100))",
    f"{D}([1, 0, -2], ZZ).refine_root(1, 2, steps=3), {D}([1, 0, -2], ZZ).refine_root(QQ(1), QQ(2), steps=1, fast=True)",
    f"{D}([[1], [2]], ZZ).refine_root(1, 2)",
    f"{D}([1, 1, 1], ZZ).is_cyclotomic, {D}([1, 0, 1], ZZ).is_cyclotomic, {D}([1, 2], ZZ).is_cyclotomic",
    f"{D}([[1], [1]], ZZ).is_cyclotomic, {D}([1, 1, 1], QQ).is_cyclotomic",
    f"{D}([1, 0, -2], ZZ).is_irreducible, {D}([1, 0, -1], ZZ).is_irreducible, {D}([[1], [0, 1]], ZZ).is_irreducible",
    f"{D}([1, 2, 3], ZZ).l2_norm_squared(), {D}([[1], [QQ(1, 2), 3]], QQ).l2_norm_squared()",
    "(lambda f: f.lift())(Poly(x + sqrt(2), x, extension=True).rep)",
    "(lambda f: f.norm())(Poly(x + sqrt(2), x, extension=True).rep)",
    "(lambda f: f.sqf_norm())(Poly(x**2 - 2, x, extension=sqrt(2)).rep)",
    "(lambda f: f.sqf_norm())(Poly(x + sqrt(2), x, extension=True).rep)",
    "(lambda f: f.lift())(Poly(x*y + sqrt(2), x, y, extension=True).rep)",
    "(lambda f: f.norm())(Poly(x*y + sqrt(2), x, y, extension=True).rep)",
    "(lambda f: f.sqf_norm())(Poly(x*y + sqrt(2), x, y, extension=True).rep)",
    f"{D}([1, 2], ZZ).lift()",
    f"{D}([1, 2], ZZ).norm()",
    f"{D}([1, 2], ZZ).sqf_norm()",
    f"{D}.new([1, 2], ZZ, 0), {D}.new([[QQ(1, 2)]], QQ, 1)",
    f"{D}([[[2], [1, 0]], [[]]], ZZ).permute([1, 0, 2]), {D}([[[2], [1, 0]], [[]]], ZZ).permute([1, 2, 0])",
    f"{D}([1, 2], ZZ).permute([0])",
    f"{D}([QQ(1), QQ(1), QQ(1)], QQ).revert(3), {D}([QQ(1), QQ(0), QQ(1)], QQ).revert(4)",
    f"{D}([1, 1, 1], ZZ).revert(3)",
    f"{D}([QQ(1), QQ(1), QQ(0)], QQ).revert(3)",
    f"{D}([[1], [1]], QQ).revert(3)",
    f"{D}([1, 2, 3], ZZ).shift(2), {D}([QQ(1), QQ(2), QQ(3)], QQ).shift(QQ(1, 2)), {D}([1, 2], ZZ).shift(Integer(3))",
    f"{D}([[1], [2, 3]], ZZ).shift(1)",
    f"{D}([[1], [2, 3]], ZZ).shift_list([1, 2]), {D}([1, 2, 3], ZZ).shift_list([2])",
    f"{D}([1, 2, 3, 4], ZZ).slice(1, 3), {D}([[1], [2, 3]], ZZ).slice(0, 1), {D}([[1], [2, 3]], ZZ).slice(0, 1, j=1)",
    f"{D}([1, 2, 3, 4], ZZ).slice(1, 3, j=0)",
    f"{D}([1, 2, 0, 0], ZZ).terms_gcd(), {D}([[1, 0], [2, 0, 0]], ZZ).terms_gcd(), {D}([], ZZ).terms_gcd()",
    f"{D}([1, 2], ZZ).to_best(), {D}([1, 2], ZZ).to_exact()",
    f"{D}([RR(1), RR(2.5)], RR).to_exact()",
    f"{D}([1, 2], ZZ).to_field(), {D}([QQ(2), QQ(4)], QQ).to_ring()",
    f"{D}([1, 2], ZZ).to_ring()",
    f"{D}([[ZZ[y](1)]], ZZ[y]).to_field()",
    f"{D}([QQ(1, 2), 2], QQ).to_sympy_list(), {D}([[1], [2, 3]], ZZ).to_sympy_list(), {D}([], ZZ).to_sympy_list()",
    f"[type(c).__name__ for c in {D}([QQ(1, 2), 2], QQ).to_sympy_list()]",
    f"{D}([1, 2], ZZ).to_tuple(), {D}([[QQ(1)], [QQ(2), QQ(3)]], QQ).to_tuple(), {D}([], ZZ).to_tuple()",
    f"{D}([1, 2, 3], ZZ).transform({D}([1, 1], ZZ), {D}([1, -1], ZZ))",
    f"{D}([1, 2, 3], ZZ).transform({D}([1, 1], QQ), {D}([QQ(1, 2), -1], QQ))",
    f"{D}([[1], [2]], ZZ).transform({D}([[1]], ZZ), {D}([[1]], ZZ))",
    f"{D}([1, 2], ZZ).transform({D}([[1]], ZZ), {D}([[1]], ZZ))",
    f"{K2}, {D}([{K2}(1), {K2}(0)], {K2}).lift()",
]

# manualintegrate's rules are dataclasses: constructible, compared by
# fields, evaluated natively.
MI = "mod('integrals.manualintegrate')"
MANUALINTEGRATE_RULES = [
    f"{MI}.PowerRule(x**2, x, x, 2)",
    f"{MI}.PowerRule(x**2, x, x, 2).eval(), {MI}.PowerRule(x**2, x, x, 2).contains_dont_know()",
    f"{MI}.PowerRule(x**2, x, x, 2) == {MI}.integral_steps(x**2, x)",
    f"{MI}.PowerRule(x**2, x, x, 2) == {MI}.PowerRule(x**2, x, x, 3)",
    f"{MI}.PowerRule(x**2, x, x, 2) == {MI}.NestedPowRule(x**2, x, x, 2)",
    f"{MI}.ConstantRule(1, x), {MI}.ConstantRule(1, x).eval()",
    f"{MI}.ConstantRule(Integer(3), x).eval(), {MI}.ConstantRule(y, x).eval()",
    f"{MI}.AddRule(x + 1, x, [{MI}.PowerRule(x, x, x, 1), {MI}.ConstantRule(1, x)]).eval()",
    f"{MI}.AddRule(x + 1, x, [{MI}.PowerRule(x, x, x, 1), {MI}.DontKnowRule(1, x)]).contains_dont_know()",
    f"{MI}.DontKnowRule(sin(x)/x**3, x).eval(), {MI}.DontKnowRule(x, x).contains_dont_know()",
    f"{MI}.ConstantTimesRule(3*x, x, 3, x, {MI}.PowerRule(x, x, x, 1)).eval()",
    f"{MI}.URule(sin(2*x), x, y, 2*x, {MI}.ConstantTimesRule(sin(y)/2, y, Rational(1, 2), sin(y), {MI}.SinRule(sin(y), y))).eval()",
    f"{MI}.ExpRule(exp(x), x, E, x).eval(), {MI}.ReciprocalRule(1/x, x, x).eval()",
    f"{MI}.ArctanRule(1/(x**2 + 1), x, Integer(1), Integer(1), Integer(1)).eval()",
    f"{MI}.PiecewiseRule(Piecewise((x, x > 0), (1, True)), x, [({MI}.PowerRule(x, x, x, 1), x > 0), ({MI}.ConstantRule(1, x), true)]).eval()",
    f"{MI}.RewriteRule(sin(x)*cos(x), x, sin(2*x)/2, {MI}.DontKnowRule(sin(2*x)/2, x)).eval()",
    f"{MI}.ChebyshevTRule(chebyshevt(2, x), x, 2).eval(), {MI}.LegendreRule(legendre(3, x), x, 3).eval()",
    f"{MI}.CiRule(cos(2*x)/x, x, Integer(2), Integer(0)).eval(), {MI}.ErfRule(exp(-x**2), x, Integer(-1), Integer(0), Integer(0)).eval()",
    f"{MI}.integral_steps(x*exp(x), x)",
    f"{MI}.integral_steps(x*exp(x), x).eval(), type({MI}.integral_steps(x*exp(x), x).v_step).__name__",
    f"{MI}.integral_steps(exp(x)*sin(x), x)",
    f"{MI}.integral_steps(exp(x)*sin(x), x).eval()",
    f"{MI}.Rule(x, x)",
    f"{MI}.AtomicRule(x, x)",
    f"{MI}.OrthogonalPolyRule(x, x, 2)",
    f"{MI}.IRule(x, x, 1, 2)",
    f"{MI}.PowerRule(x, x, x)",
    f"{MI}.PowerRule(x, x, x, 1, 2)",
    f"hash({MI}.PowerRule(x, x, x, 1))",
    f"list({MI}.URule.__dataclass_fields__), list({MI}.PartsRule.__dataclass_fields__)",
    f"{MI}.PowerRule(x, x, x, 1).base, {MI}.PowerRule(x, x, x, 1).exp",
    f"{MI}.URule.__match_args__, {MI}.CompleteSquareRule.__mro__[1].__name__",
    f"[c.__name__ for c in {MI}.ChebyshevTRule.__mro__]",
    f"sorted({MI}.Rule.__abstractmethods__), sorted({MI}.AtomicRule.__abstractmethods__), sorted({MI}.SinRule.__abstractmethods__)",
    f"{MI}.SinRule(sin(x), x).eval(), {MI}.SinRule(sin(x), x).contains_dont_know()",
]

# The module's rule functions, on an IntegralInfo.
II = f"{MI}.IntegralInfo"
MANUALINTEGRATE_RULES += [
    f"{MI}.{name}({II}({f}, x))"
    for name, fs in [
        ("power_rule", ["x**2", "2**x", "1/x", "x"]),
        ("add_rule", ["x + sin(x)"]),
        ("mul_rule", ["3*x**2", "x*sin(x)"]),
        ("constant_rule", ["Integer(3)", "y"]),
        ("fallback_rule", ["sin(x)/x"]),
        (
            "derivative_rule",
            ["Derivative(sin(x), x)", "Derivative(Function('f')(y), y)"],
        ),
        ("exp_rule", ["exp(x)", "exp(2*x + 1)"]),
        ("trig_rule", ["sin(x)", "sec(x)**2", "tan(x)", "x"]),
        ("hyperbolic_rule", ["sinh(x)", "tanh(x)", "x"]),
        ("parts_rule", ["x*exp(x)"]),
        ("substitution_rule", ["2*x*cos(x**2)", "x"]),
        ("partial_fractions_rule", ["1/(x**2 - 1)"]),
        ("cancel_rule", ["(x**2 - 1)/(x - 1)"]),
        ("distribute_expand_rule", ["(x + 1)*(x + 2)"]),
        ("trig_expand_rule", ["sin(2*x)", "x"]),
        ("trig_product_rule", ["sec(x)*tan(x)"]),
        ("trig_powers_products_rule", ["sin(x)**3*cos(x)**2"]),
        ("trig_sincos_rule", ["sin(x)**2*cos(x)", "x"]),
        ("trig_tansec_rule", ["tan(x)**3*sec(x)**2", "x"]),
        ("trig_cotcsc_rule", ["cot(x)*csc(x)**2", "x"]),
        ("trig_sindouble_rule", ["sin(2*x)*cos(x)", "x"]),
        ("trig_substitution_rule", ["sqrt(1 - x**2)", "x"]),
        ("quadratic_denom_rule", ["1/(x**2 + 2*x + 3)"]),
        ("sqrt_linear_rule", ["sqrt(2*x + 1)"]),
        ("sqrt_quadratic_rule", ["x/sqrt(x**2 + 2*x + 3)"]),
        ("inverse_trig_rule", ["1/sqrt(1 - x**2)", "1/(x**2 + 1)"]),
        ("nested_pow_rule", ["sqrt(x**2)"]),
        ("orthogonal_poly_rule", ["legendre(y, x)", "chebyshevt(y, x)"]),
        ("special_function_rule", ["exp(-x**2)", "sin(x)/x", "x"]),
        ("heaviside_rule", ["Heaviside(x - 1)"]),
        ("dirac_delta_rule", ["DiracDelta(x - 1)"]),
    ]
    for f in fs
]
MANUALINTEGRATE_RULES += [
    f"{MI}.inverse_trig_rule({II}(1/sqrt(1 - x**2), x), degenerate=False)",
    f"{MI}.sqrt_quadratic_rule({II}(2/sqrt(x**2 + 1), x), degenerate=False)",
    f"{MI}.power_rule((x**3, x)), {MI}.power_rule({II}(x**3, x)).eval()",
    f"[(p.name, p.default) for p in __import__('inspect').signature({MI}.inverse_trig_rule).parameters.values()]",
]

# Constructors with SymPy's signatures, and their behaviour.
SIG = "__import__('inspect').signature"
CG = "mod('codegen.ast')"
CN = "mod('codegen.cnodes')"
FN = "mod('codegen.fnodes')"
OP = "mod('physics.optics')"
QM = "mod('physics.quantum')"
MX = "mod('matrices.expressions')"
FA = "mod('matrices.expressions.factorizations')"
AR = "mod('tensor.array')"
PROVIDED_SIGNATURES = [
    *(
        f"{SIG}({m}.{c})"
        for m, c in [
            (CG, "Assignment"),
            (CG, "AssignmentBase"),
            (CG, "AddAugmentedAssignment"),
            (CG, "CodeBlock"),
            (CG, "CodegenAST"),
            (CN, "CommaOperator"),
            (CN, "PreIncrement"),
            (CN, "PostDecrement"),
            (FN, "Extent"),
            (FN, "literal_dp"),
            (FN, "literal_sp"),
            (OP, "FreeSpace"),
            (OP, "FlatRefraction"),
            (OP, "CurvedRefraction"),
            (OP, "FlatMirror"),
            (OP, "CurvedMirror"),
            (OP, "ThinLens"),
            (QM, "HilbertSpace"),
            (QM, "ComplexSpace"),
            (QM, "L2"),
            (QM, "FockSpace"),
            (QM, "TensorProductHilbertSpace"),
            (QM, "OuterProduct"),
            (QM, "Wavefunction"),
            (QM, "HBar"),
            ("mod('physics.quantum.pauli')", "SigmaX"),
            ("mod('physics.quantum.pauli')", "SigmaMinus"),
            (MX, "Transpose"),
            (MX, "Adjoint"),
            (MX, "DiagonalMatrix"),
            (MX, "DiagonalOf"),
            (FA, "LofLU"),
            (FA, "EigenValues"),
            (AR, "NDimArray"),
            (AR, "DenseNDimArray"),
            (AR, "SparseNDimArray"),
            (AR, "ImmutableDenseNDimArray"),
            (AR, "MutableDenseNDimArray"),
            (AR, "ImmutableSparseNDimArray"),
            (AR, "MutableSparseNDimArray"),
            ("mod('tensor.array.ndim_array')", "ImmutableNDimArray"),
            ("mod('tensor.array.mutable_ndim_array')", "MutableNDimArray"),
            ("mod('holonomic')", "HolonomicFunction"),
            ("mod('holonomic')", "HolonomicSequence"),
            ("mod('core.facts')", "FactKB"),
            ("mod('core')", "UnevaluatedExpr"),
            ("mod('plotting.intervalmath')", "interval"),
        ]
    ),
    f"{CG}.Assignment(x, 1), {CG}.AddAugmentedAssignment(x, y), {CG}.CodeBlock({CG}.Assignment(x, 1))",
    f"{CG}.Assignment(x)",
    f"{CG}.Assignment(x, 1, 2)",
    f"{CN}.PreIncrement(x), {CN}.CommaOperator(x, y), {FN}.Extent(1, 3)",
    f"{FN}.literal_dp(1.5), {FN}.literal_sp(Rational(1, 3), dps=5)",
    f"{OP}.FreeSpace(2), {OP}.FlatRefraction(1, 2), {OP}.CurvedRefraction(1, 2, 3)",
    f"{OP}.FlatMirror(), {OP}.CurvedMirror(2), {OP}.ThinLens(4)",
    f"{OP}.FreeSpace()",
    f"{OP}.FlatMirror(1)",
    f"{QM}.HilbertSpace(), {QM}.ComplexSpace(2), {QM}.FockSpace(), {QM}.L2(Interval(0, 1))",
    f"{QM}.ComplexSpace(2)*{QM}.FockSpace(), {QM}.ComplexSpace(2) + {QM}.L2(Interval(0, 1))",
    f"{QM}.ComplexSpace(2)**3, ({QM}.ComplexSpace(2)**3).func(*({QM}.ComplexSpace(2)**3).args)",
    f"{QM}.ComplexSpace()",
    f"{QM}.HBar(), {QM}.HBar() is {QM}.hbar",
    "mod('physics.quantum.pauli').SigmaX(), mod('physics.quantum.pauli').SigmaZ('q')",
    f"{QM}.OuterProduct({QM}.Ket('a'), {QM}.Bra('b'))",
    f"{QM}.Wavefunction(x**2, x), {QM}.Wavefunction(x**2, x)(2)",
    f"{MX}.Transpose(MatrixSymbol('A', 2, 3)), {MX}.Adjoint(MatrixSymbol('A', 2, 3)).shape",
    f"{MX}.DiagonalMatrix(MatrixSymbol('A', 3, 3)), {MX}.DiagonalOf(MatrixSymbol('A', 3, 3)).shape",
    f"{FA}.LofLU(MatrixSymbol('A', 3, 3)).shape, {FA}.EigenValues(MatrixSymbol('A', 3, 3))",
    f"{AR}.NDimArray([1, 2]), {AR}.MutableSparseNDimArray([1, 0, 2]), {AR}.NDimArray([1, 2], (1, 2))",
    f"{AR}.ImmutableSparseNDimArray([0, 3]), {AR}.MutableDenseNDimArray([1, 2, 3, 4], (2, 2))",
    f"{AR}.ImmutableDenseNDimArray()",
    f"{AR}.Array([[1, 2], [3, 4]]).func(*{AR}.Array([[1, 2], [3, 4]]).args)",
    "UnevaluatedExpr(x + x), UnevaluatedExpr(x, foo=1)",
    "mod('core.facts').FactKB()",
    f"{SIG}(mod('polys.polyerrors').ComputationFailed)",
    "degree_list(1)",
    "gcd_list([Integer(2), Integer(4)], polys=True)",
    "groebner([1])",
]

CASES = (
    REEXPORTS_AND_OPTIONS
    + GROEBNER
    + SIGNATURE_DEFAULTS
    + DOMAIN_MEMBERS
    + DOMAIN_QUIRKS
    + EXPLICIT_NONE
    + PROVIDED_NAMES
    + PROVIDED_MEMBERS
    + EXPLICIT_NONE_FAILURES
    + REWRITE
    + SHARED_DOMAINS
    + POLYCLASS_MEMBERS
    + IDEAL_GAUSSIAN_OPTIONS_MEMBERS
    + DMP_METHODS
    + MANUALINTEGRATE_RULES
    + PROVIDED_SIGNATURES
)


def sig(f):
    return format_signature(signature_of(f))


def _catch(fn):
    try:
        fn()
    except Exception as e:  # noqa: BLE001 - returned for inspection
        return e
    return None


def run(M, src):
    ns = public(M)
    a, b, c, r, s = M.symbols("a b c r s")
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        a=a,
        b=b,
        c=c,
        r=r,
        s=s,
        f=M.Function("f"),
        sig=sig,
        catch=_catch,
        mod=lambda name: importlib.import_module(f"{M.__name__}.{name}"),
    )
    try:
        v = eval(src, ns)
        return v if isinstance(v, str) else str(v)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert_relational_display(run(sympy_bela, src), expected)
