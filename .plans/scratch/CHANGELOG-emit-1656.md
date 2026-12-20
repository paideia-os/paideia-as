# paideia-as#1656, #1619, #1644, #1646, #1612: wrong code and symbols

## Fixed

- **#1656** Labels belong to the `unsafe` block that declares them, so two
  functions may reuse a name. Each jump went to the last block's label
  before; the kernel's `screen_reader_tts` and `screen_reader_braille`
  objects jumped into another function. A duplicate inside one block is
  still U1609. (`paideia_as_ir::block_label`, `unsafe_walker::BlockLabels`)
- **#1619** `[rip + label]` and `label` operands address the block's label
  and resolve in `.text` without a relocation; they emitted a PC32
  relocation against an undefined global before.
- **#1644** Each ISR's register save, body and restore are contiguous inside
  its own symbol. Saves fell through into the next ISR, and bodies and
  `iretq` tails sat outside every symbol.
- **#1646** At `-O1` the optimiser walks program order, not id order, and
  never deletes a function entry or label target nor rewrites across one.
  A `push`/`pop` around a call statement was deleted; an entry `mov rax, rax`
  left a zero-size symbol (B1704); a label on a removed instruction sent its
  jump to offset 0. tailcall Pattern E now keeps its `push`
  (`push r; pop r; jmp f`); it popped the return address. fuse-load-store
  drops only the store.
- **#1612** The PAX linker rejects a name defined as code in one input and
  as data in another (new **B1712**). GNU ld links already fail on the clash
  since data became GLOBAL in v0.43.0; `--weak-binding` stays silent.

## Tests

- `build_emit::{block_labels_1656, label_address_1619, interrupt_layout_1644, optimize_layout_1646}`
- `opt::peephole` and `opt::tailcall` units; `resolve::tests` for B1712.
