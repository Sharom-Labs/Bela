"""BlockDiagMatrix's blocks and blockshape against SymPy."""

import sympy
import sympy_bela.sympy as sympy_bela


def test_blocks_and_blockshape():
    matrix = sympy_bela.BlockDiagMatrix(sympy_bela.Identity(2), sympy_bela.Identity(1))
    source = sympy.BlockDiagMatrix(sympy.Identity(2), sympy.Identity(1))
    assert str(matrix.blocks) == str(source.blocks)
    assert str(matrix.blockshape) == str(source.blockshape)
