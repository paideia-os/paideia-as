# paideia-as#1670: indexed stores into module arrays

## Fixed

- **#1670** `a[i] = v` into a module array is `lea r, [rip + a]` then `mov [r + i*w], v`, with
  `w` the array's element width (1, 2, 4 or 8 bytes). It wrote `mov [rip + a], v`: every index
  landed in slot 0, as in the kernel's `buddy_init`. A literal index is a displacement.
- Each `Store` records its l-value form at lowering (`StoreForm`); the walkers dispatched on the
  first child's kind, which is a name for `a = v`, `a[i] = v` and `*p = v` alike. `*p = v`
  became a register move.
- Refused with T0540 instead: `*p = v`, `p[i] = v` for a local `p`, and an index that is an
  expression. T0540's catalog text now names the shapes it refuses.
- New T0584: a literal index not below the array's declared length is refused; `g[4] = v` on
  `[u64; 4]` wrote into the next symbol. A computed index is not checked.

## Tests

- runtime `index_store_1670_value` (two slots, computed value, literal index, `[u32; N]`; -O0 and -O1).
- build_emit `index_store_1670` (the three refusals, and T0584 for `g[4]` on `[u64; 4]`).

paideia-os: `src/kernel/core/mm/buddy.pdx` changes (`buddy_init` stores at its index).

Closes paideia-os/paideia-as#1670.
