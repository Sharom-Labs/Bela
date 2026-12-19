# CODATA 2022

`2022-source.txt` is the unmodified 2022 CODATA adjustment ASCII table from
<https://physics.nist.gov/cuu/Constants/Table/allascii.txt>. The NIST-distributed
factual table is public domain in the US (see <https://www.nist.gov/disclaimer>).
SHA-256: `77fb90e66c40db3e6eb16630bc9c88e4c7c8beddbe5e71be406f2f26e3f67e67`.

Regenerate from the repository root with `uv run --offline just/gen_constants.py`.
An explicitly supplied local copy can be passed as the positional argument.
The TSV fields are name, decimal value (including any ellipsis), standard
uncertainty, unit (empty if dimensionless), exact flag, defined flag and
ellipsis flag. The generator's SI classification follows BIPM SI Brochure §2.2;
no brochure text or mathematical-constant digit sequences are bundled.
