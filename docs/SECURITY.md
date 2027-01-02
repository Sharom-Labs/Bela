# Security policy

## Reporting a vulnerability

Use the **Report a vulnerability** form in this repository’s Security tab
to report security problems to the maintainers. Do not open a public issue or pull request for a vulnerability.

Include what you found, how to reproduce it, the affected version or commit,
and what an attacker could do with it. You should get a first response
within a week.

## Scope

Examples of what counts:

- memory unsafety or a crash reachable through the Python API;
- parsing untrusted input through a parser that promises not to execute code, read files,
  or use the network;
- unbounded memory or time from small inputs where sympy-Bela promises a limit
  (for example a work limit or deadline that is not enforced);
- problems in the released wheels or crates.

A wrong mathematical answer is a correctness bug, not a security problem:
report it in a public issue so it gets fixed quickly.

## Supported versions

Bela is pre-1.0. Fixes go into the next release; only the latest release is
supported.
