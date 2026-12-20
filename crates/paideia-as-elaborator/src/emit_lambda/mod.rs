//! Special-shape lambda emitters, closures and calls through a pointer.
//!
//! Extracted from `emit_walker.rs` during the v0.17 refactor. Hosts the
//! per-shape lambda lowerings (`identity`, `bitnot`, `cast`, `double`) plus
//! closure construction and the calls through a pointer.
//!
//! All functions are `impl EmitWalker` methods and share the walker's
//! internal state (`emit_inst`, `record_lambda_entry`, `current_mode`,
//! `state.local_bindings`, `emit_arg_moves`) via `pub(crate)`
//! visibility set on `EmitWalker`.
//!
//! # File layout
//!
//! Split out of `emit_lambda.rs` (paideia-as #1404). The sub-files:
//! - `special_shape` — one-shot special-shape lambdas (`identity`, `bitnot`,
//!   `cast`, `cast_with_shape`, `double`).
//! - `pointer_call` — `emit_pointer_call`, the one sequence behind closure
//!   calls and function-pointer calls (register, stack slot, record field,
//!   RIP-relative object).
//! - `closure_cons` — `emit_closure_cons`, the fat-pointer materializer
//!   for `ClosureCons` IR nodes (env writes + code_ptr LEA).

// --- Internal submodules ---
mod closure_cons;
pub(crate) mod pointer_call;
mod special_shape;

// No `pub use` re-exports needed: every function in this module is an
// `impl EmitWalker` method with `pub(crate)` visibility, so the methods
// remain callable as `walker.emit_identity_lambda(...)` etc. regardless
// of which sub-file houses the `impl` block. The module path
// `crate::emit_lambda` itself is preserved by the `pub mod emit_lambda;`
// declaration in `lib.rs`.
