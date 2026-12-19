"""Exact reviewed #30273 outcome from pinned master 33ba4758."""

EXPRESSION = "combine_kronecker(KroneckerProduct(A, B) + KroneckerProduct(B.T, A.T))"
LEGACY = "KroneckerProduct(MatAdd(MatrixSymbol(Str('A'), Symbol('m', integer=True), Symbol('n', integer=True)), Transpose(MatrixSymbol(Str('B'), Symbol('n', integer=True), Symbol('m', integer=True)))), MatAdd(MatrixSymbol(Str('B'), Symbol('n', integer=True), Symbol('m', integer=True)), Transpose(MatrixSymbol(Str('A'), Symbol('m', integer=True), Symbol('n', integer=True)))))"
MASTER = "MatAdd(KroneckerProduct(MatrixSymbol(Str('A'), Symbol('m', integer=True), Symbol('n', integer=True)), MatrixSymbol(Str('B'), Symbol('n', integer=True), Symbol('m', integer=True))), KroneckerProduct(Transpose(MatrixSymbol(Str('B'), Symbol('n', integer=True), Symbol('m', integer=True))), Transpose(MatrixSymbol(Str('A'), Symbol('m', integer=True), Symbol('n', integer=True)))))"
