//! paideia-as-elaborator
//!
//! AST → IR lowering and (in later PRs) type/effect/capability checking
//! passes. See `design/toolchain/custom-assembler.md` §6.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod aggregate_return;
mod binding_liveness;
pub mod borrow_walker;
pub mod branch_merge;
pub mod cap_infer;
pub mod cap_walker;
pub mod capture;
pub mod check_bounds;
pub mod check_coherence;
pub mod closure_dispatch;
pub mod check_expr;
pub mod check_fn_ptr_sig;
pub mod check_handler;
pub mod check_lambda;
pub mod check_linearity;
pub mod check_match;
pub mod check_ordered;
pub mod check_pattern;
pub mod cast_shape;
pub mod check_pure;
pub mod data_encoder;
pub mod derive;
pub mod derive_fn_sig;
pub mod dsl_parser_registry;
pub mod duplicate_let;
pub mod effect_cap_coupling;
pub mod effect_fixedpoint;
pub mod effect_infer;
pub mod effect_unify;
pub mod effect_walker;
pub mod elab_builtin;
pub mod enum_layout_populator;
pub mod enum_registry;
pub mod enum_variant_payload_populator;
pub mod emit_arith_lambda;
pub mod emit_block_body;
mod emit_arg_moves;
pub mod emit_call;
pub mod emit_control_flow;
pub mod emit_enum_match;
pub mod emit_field_access;
pub mod emit_int_match;
#[cfg(test)]
pub mod emit_fixture;
pub mod emit_lambda;
pub mod emit_let;
pub mod emit_pass_state;
pub mod emit_store_record;
pub mod emit_visit_lambda;
pub mod emit_walker;
pub mod env;
pub mod file_module;
pub mod fingerprint_emit;
pub mod functor_apply;
pub mod hygiene;
pub mod imm64_expand;
pub mod incremental;
pub mod intrinsics;
pub mod kind;
pub mod last_use;
pub mod lifetime_walker;
pub mod linearity_ctx;
pub mod local_binding_table;
pub mod lower;
pub mod lower_type;
pub mod macro_expand;
pub mod macro_expand_pass;
pub mod macro_match;
pub mod modules;
pub mod mutation_walker;
pub mod name_resolution;
pub mod name_resolution_walker;
pub mod pack;
pub mod pattern_lower;
mod placeholder_emit;
pub mod populate;
pub mod return_record_cons_pass;
pub mod return_record_layout_pass;
pub mod position_index;
pub mod reflect_api;
pub mod rank_restrict;
pub mod region_elision;
pub mod region_inference;
pub mod resolve;
pub mod sharing;
pub mod sig_match;
pub mod splice;
pub mod stdlib_lowering;
pub mod string_intern;
pub mod struct_registry;
pub mod term_eval;
pub mod two_phase;
pub mod unsafe_walker;
pub mod walker_pass_state;

pub use borrow_walker::{BorrowKind, BorrowWalker};
pub use branch_merge::{S_BRANCH_MISMATCH, merge_branches};
pub use cap_infer::{
    C_EFFECT_REQUIRES_CAP, C_MISSING_CAP, check_capabilities, compose_caps,
};
pub use duplicate_let::{check_duplicate_lets, check_symbol_collisions};
pub use effect_cap_coupling::check_effect_cap_coupling;
pub use cap_walker::CapWalker;
pub use capture::{CaptureKind, CapturedBinding, analyze_captures};
pub use check_bounds::{
    BoundCache, BoundResolution, T_UNSATISFIED_BOUND, resolve_bound, unsatisfied_bound_diagnostic,
};
pub use check_expr::{InferOutcome, check_annotation, infer_node};
pub use check_fn_ptr_sig::{T_FN_PTR_SIG_MISMATCH, check_fn_ptr_assignment};
pub use check_handler::{F_HANDLER_MISMATCH, HandlerImpl, check_handler, check_resume};
pub use check_lambda::{S_ILLEGAL_CAPTURE, T_FN_PTR_WITH_CAPTURES, check_lambda};
pub use closure_dispatch::convert_closure_lets;
pub use check_linearity::{
    LinearityWalker, S_NEVER_USED, S_OVERUSED, validate_scope, walk_expr_for_scope,
};
pub use check_match::{
    ArmPattern, ExhaustivenessResult, M_MATCH_EXHAUSTIVENESS, check_exhaustiveness,
    exhaustiveness_diagnostic,
};
pub use check_ordered::{OrderedEntry, OrderedLog, S_OUT_OF_ORDER};
pub use check_pattern::is_irrefutable;
pub use check_pure::{F_PURE_VIOLATION, check_pure};
pub use derive::{DeriveKind, SyntheticImpl, synthesise_derive};
pub use dsl_parser_registry::{
    DslParserEntry, DslParserRegistry,
    M_DSL_PARSER_BAD_ARITY, M_DSL_PARSER_DUPLICATE, M_DSL_PARSER_NOT_LAMBDA,
    M_DSL_PARSER_UNKNOWN,
};
pub use effect_fixedpoint::{
    F_FIXPOINT_DIVERGED, FixedPointConfig, FixedPointOutcome, FnCall, FnPerform, FnSlot, FnUnit,
    run_fixed_point,
};
pub use effect_infer::{
    F_UNHANDLED_EFFECT, RowOutcome, call_row, check_no_unhandled, compose_rows, handle_row,
    infer_call_row_polymorphic, infer_or_check_call_row, perform_row,
};
pub use effect_unify::{
    CallUnifyOutcome, F_HANDLER_ORDER, F_ROW_MISMATCH, call_site_instantiate_and_unify,
    check_handler_order, instantiate_fresh_tail, unify_call_row,
};
pub use effect_walker::EffectRowWalker;
pub use emit_walker::{EmitPassState, EmitWalker};
pub use env::{Symbol, TypeEnv};
pub use file_module::{
    M_FILE_NAME_MISMATCH, M_MULTIPLE_TOP_MODULES, M_NO_TOP_MODULE, expected_module_name,
    validate_file_module_mapping,
};
pub use fingerprint_emit::{
    FINGERPRINT_ALIGN, FINGERPRINT_SYMBOL_PREFIX, populate_fingerprints,
};
pub use functor_apply::{ApplyKey, apply_functor, elaborate_functor_body};
pub use hygiene::{HygieneCache, HygienicName, MacroId};
pub use intrinsics::{IntrinsicSignature, TypeKind, all_intrinsics, lookup_intrinsic};
pub use kind::type_kind;
pub use last_use::LastUseAnalyzer;
pub use lifetime_walker::LifetimeWalker;
pub use linearity_ctx::{Binding, LinearityCtx};
pub use local_binding_table::{LocalBindingTable, BindingEntry, BindingHome};
pub use lower::{LoweringResult, lower_ast_to_ir};
pub use lower::lambda_param_enum_ty::populate_lambda_param_enum_types;
pub use lower::let_meta_ty::populate_let_meta_ty;
pub use macro_expand::{
    ExpansionOutcome, FragmentName, M_MACRO_EFFECT_VIOLATION, M_RECURSION_LIMIT,
    M_TEMPLATE_REP_MISUSE, M_UNBOUND_META, MAX_EXPANSION_DEPTH, MacroExpansion,
    bindings_by_name, check_depth, expand_macro, expand_reflective, expand_reflective_hygienic,
    expand_template,
};
pub use macro_expand_pass::{M_MACRO_NOT_FOUND, run_macro_expand_directives};
// Note: [`macro_expand_pass`] also re-defines the M0308 constant for
// its own emit site. That constant is intentionally kept module-local
// to avoid a name-collision with [`macro_match::M_NO_MATCH`] at the
// crate re-export layer — external callers reach the code through
// [`macro_match::M_NO_MATCH`] as before.
pub use macro_match::{
    InvocationMatch, M_NO_MATCH, M_REP_COUNT_MISMATCH, MatchBinding, RuleMatch, StructuredMatch,
    match_invocation, match_rule, match_structured,
};
pub use modules::{
    FieldBinding, S_LINEAR_FIELD_OVERUSED, TypedValue, ValueRef, elaborate_structure,
};
pub use mutation_walker::MutationWalker;
pub use name_resolution::{NameResolutionTable, Span};
pub use name_resolution_walker::{
    NameResolutionPassState, NameResolutionTableWriter, NameResolutionWalker,
};
pub use pack::{
    M_UNPACK_NOT_PACKED, PackedValue, elaborate_let_module, elaborate_pack, elaborate_unpack,
};
pub use pattern_lower::{lower_ident_pattern, lower_record_pattern, lower_tuple_pattern};
pub use placeholder_emit::placeholder_for;
pub use populate::{PopulateContext, populate_instruction_table};
pub use position_index::{ByteOffset, FileId, PositionEntry, PositionIndex};
pub use rank_restrict::{
    SubLanguage, T_RANK_VIOLATION, TypeShape, check_rank_restricted, contains_forall,
    is_prenex, max_rank, rank_of,
};
pub use reflect_api::{TypeCache, children, kind, span, type_of};
pub use region_elision::{
    ElisionResult, L_AMBIGUOUS_LIFETIME_ELISION, ambiguous_elision_diagnostic, elide_lifetimes,
};
pub use region_inference::RegionInferenceWalker;
pub use resolve::{HygienicEnv, ResolveValue};
pub use sharing::{M_SHARING_VIOLATED, check_sharing_constraints};
pub use sig_match::{M_SIG_KIND_MISMATCH, M_SIG_MISSING_DECL, match_signature};
pub use splice::{splice, splice_with_hygiene, splice_with_type_check};
pub use enum_layout_populator::finalise_enum_layouts;
pub use enum_registry::{EnumRegistry, build_enum_registry};
pub use enum_variant_payload_populator::finalise_enum_variant_payloads;
pub use return_record_cons_pass::populate_return_record_cons_slots;
pub use return_record_layout_pass::populate_return_record_layouts;
pub use struct_registry::{StructRegistry, build_struct_registry};
pub use two_phase::{TwoPhaseReservation, activate_reservation, reserve_two_phase_borrow};
pub use unsafe_walker::{BlockLabels, OperandError, UnsafeWalker, parse_operand_from_ast, resolve_mnemonic};
pub use walker_pass_state::{PositionIndexWriter, WalkerPassState};
