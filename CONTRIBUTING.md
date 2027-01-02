# Contributing to sympy-Bela

Bela is a Rust computer algebra engine. The 0.1 release exposes the SymPy-compatible Python API. Contributions to the dialect, its engine, and the build are welcome.

## Start here

- Look through the Issues tab in this repository for a bug or improvement. Before working on a larger change, open an issue to discuss the approach.
- [Set up a checkout and run focused tests](docs/contributing/setup.md). Run the smallest useful test set for the change.
- To report a wrong answer, give a small runnable example, the observed result, and why the expected result is mathematically correct. Check [known differences](docs/differences-from-sympy.md) first.
- Report security vulnerabilities privately, as described in the [security policy](docs/SECURITY.md).

## Open a pull request

Keep each pull request focused. Explain the problem, the change, and the commands you ran to verify it. Add a regression test for a behaviour fix. For mathematical changes, state the domain, assumptions, and what happens when the result cannot be established. Do not weaken tests to make a run pass.

Only copy or consult permissively licensed source. Do not read or port GPL source; use LGPL software only as a black box. Follow the [licence rules](docs/contributing/licences.md) and credit your sources. If you used AI assistance, review the result, run the tests, and take responsibility for the contribution yourself.

## Licensing and conduct

Contributions are accepted under the same terms as sympy-Bela: MIT OR Apache-2.0 OR BSD-3-Clause. Add `Signed-off-by:` with `git commit -s` to certify the [Developer Certificate of Origin](https://developercertificate.org/). There is no separate agreement to sign.

Follow the [Code of Conduct](CODE_OF_CONDUCT.md) in issues, pull requests, and discussions.
