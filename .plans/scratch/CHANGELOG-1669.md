# paideia-as#1669: unsigned comparisons

## Fixed

- **#1669** `<`, `<=`, `>` and `>=` compare unsigned (`b`/`be`/`a`/`ae`) unless an operand has a
  signed type, then signed (`l`/`le`/`g`/`ge`). Every one was signed: `1 < 2^63` was false.
  Wrong forms: `if` conditions and `if` values (`jcc`), comparison values (`let c = a < b`, tails),
  match guards (both go through `setcc`), and comparisons with an immediate. `while` conditions
  are not evaluated at all (placeholder); compare-and-branch fusion, the int-match jump-table
  bound and `==`/`!=` were already right.
- Lowering marks a comparison signed when an operand is a signed-suffixed literal, a cast to a
  signed type, a call returning one (qualified callees by their last segment), a field of a
  typed record, or a name declared with one: lambda parameters, `let`s, and match binders,
  which take their variant's payload or record field type (`for` binders are untyped).
- New T0583: an ordering comparison with one signed and one unsigned operand is refused; it
  compared signed. An unsuffixed literal takes the other operand's signedness.

## Tests

- runtime `unsigned_compare_1669_value` (each operator at 2^63 and 2^64-1 on both sides, in
  `if`, values, a guard, against an immediate, and an `i64` comparison that stays signed; -O0 and -O1).
- lowering `compare_sign_1669` (which comparisons are marked signed).
- runtime `binder_sign_1669_value` (an `i64` payload binder below zero).
- build_emit `mixed_sign_1669` (`i64 < u64`, `u64 < i64`, `u64 < 1i64` are T0583).

paideia-os: `src/kernel/core/entry.pdx` `entry_gt` now lowers to `seta`. The opcode canary
row `entry_gt has 0f 9f then setg` (`tools/gates/rules/canaries.tsv`) must become `0f 97 then seta`.

Closes paideia-os/paideia-as#1669.
