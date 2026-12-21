# paideia-as#1665: stack-form match scrutinee register

## Fixed

- **#1665** A match on a module enum over 16 bytes loads the object's address into a register
  no binding read from the match on holds (`scrutinee_base_reg`), not into RDI over the first
  parameter. The discriminant load, the pattern binders and the payload binder all read through
  it, and the binder pool leaves it out. No free register is U1658.
- A local enum over 16 bytes as a scrutinee is T0540: a `let` holds it as a register pair and a
  call passes only its first word, so the match read `[rdi]` from an unrelated address.

## Tests

- runtime `enum_scrutinee_1665_value` (first parameter read in an arm, after the match, and
  beside payload binders; -O0 and -O1).
- build_emit `enum_scrutinee_1665` (a `let`-bound scrutinee is refused).

paideia-os: no object changes.

Closes paideia-os/paideia-as#1665.
