# Exact standard-unit data

`standard.tsv` is regenerated offline by `generate.py` with SymPy 1.14.0
(BSD-3-Clause) and the adjacent pinned [CODATA 2022](../codata/README.md)
table. Columns are unit system, case-sensitive name, exact scale, and sparse
dimension vector. Scales use the source catalogue's gram-based metric
coordinates, or cm/g/s coordinates for Gaussian CGS. Keep all aliases for a
quantity consistent. Measured or printed-truncated constants and scales with
nonrational factors are not converted by approximating them. Exact SI defining
constants in the catalogue use CODATA's full decimals and exact rational
arithmetic, not SymPy's floating representations of those constants.

CGS electromagnetic coordinates include half powers in their dimension vectors.
Gaussian potential is energy per charge; the catalogue derives the volt and
siemens scales from the joule and the exact speed-of-light charge conversion.
This does not change the legacy SymPy-dialect unit catalogue.
Natural system conversion of rational mechanically dimensioned quantities is
performed in equivalent SI mechanical coordinates: equality of dimensions is
invariant under the invertible action/energy/velocity change of basis. The
exact-rational-magnitude interface does not evaluate `hbar` as a rational
number or identify physically distinct dimensions by setting constants to 1.
Affine `degC` and `degF` are explicit absolute-temperature units, not factors
in products and not the legacy SymPy-dialect temperature API.
