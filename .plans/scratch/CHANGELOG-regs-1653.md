# CHANGELOG scratch — regs (paideia-as#1652, #1630, #1653, #1654)

### Fixed

- **#1652**: an unsafe function could lose instructions to another function's. Walker
  instruction ids derived as `node * k + s` landed on the nodes the unsafe walker allocates
  after the walk. `EmitWalker::derived_id(base, family, slot)` now hands out synthetic ids.
- **#1630**: `@abi("ms")` functions read their fifth and later parameters at
  `[rbp + 16 + stack_arg_disp]`. B1708 refuses `@no_frame` with MS stack parameters;
  MS unsafe bodies still read theirs through rsp.
- **#1653**: a call saved only the bindings in RCX, RDX, R8 and R9. It now saves every
  caller-saved register whose binding is read after the call, and only those
  (`binding_liveness`). MS callees do not save RSI or RDI. Statements inside `unsafe` bodies keep
  the old set, because their asm aligned rsp for it.
- **#1654**: a block `let` took the next of RCX, RDX, R8 and R9 even when a live parameter held
  it. `alloc_let_reg` skips registers read from the `let` on; T0527 when none is free.

### Changed

- B1708 and T0527 catalog text.
- `pair_arg_shared_home.pdx` compiles and returns 4: the pair `let` no longer takes the live
  parameter's register, which U1673 used to report.
- m3 byte snapshot: `handle_pf` drops a dead save, `idt_word0` keeps `type_attr`.
- Runtime harness: `run_with_driver` links a test's own C driver.

### Tests

- runtime: `derived_ids_1652_value`, `ms_stack_params_1630_value`, `call_liveness_1653_value`.
- build_emit: `derived_ids_1652` (node-count sweep), `ms_x64_5arg_no_frame_b1708`,
  `let_pool_spent_t0527`.
- elaborator: `binding_liveness` unit tests.

Closes paideia-os/paideia-as#1652. Closes paideia-os/paideia-as#1630.
Closes paideia-os/paideia-as#1653. Closes paideia-os/paideia-as#1654.
