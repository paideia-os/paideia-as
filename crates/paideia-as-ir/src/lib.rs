//! paideia-as-ir
//!
//! Typed-core IR for paideia-as. Parallels the AST arena pattern with a
//! single `IrArena` slab over `IrNodeData`. Every node carries a
//! substructural lattice class and an interned effect-row reference per
//! `design/toolchain/custom-assembler.md` §6.1.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod abi;
pub mod addr_of;
pub mod anf;
mod arena;
pub mod binding_name;
pub mod block_label;
pub mod borrow;
pub mod call_meta;
pub mod captures_table;
pub mod cast_meta;
pub mod closure_frame_meta;
pub mod closure_meta;
pub mod constant_pool;
pub mod data;
pub mod effect_rewrite;
pub mod enum_layout;
pub mod fn_caps;
pub mod handler_value;
pub mod instr_owner;
pub mod instruction;
pub mod int_match;
pub mod lambda_param;
pub mod lambda_param_enum_ty;
pub mod let_meta;
pub mod literal_bytes;
pub mod literal_value;
pub mod load_store;
pub mod loop_meta;
pub mod module_field_ref;
pub mod modules;
pub mod monomorphisation;
mod node;
pub mod operators;
pub mod opt;
pub mod parallel_move;
pub mod pretty;
pub mod record_layout;
pub mod return_record_layout;
pub mod rsp_flow;
pub mod section_attr;
pub mod store_form;
pub mod sret_frame_slots;
pub mod side_table;
pub mod string_literal;
pub mod symbol;
pub mod trip_count;
pub mod unroll_info;
pub mod walker;
pub mod walker_ctx;

pub use abi::{
    ArgClass, ArgSlot, ReturnSlot, MS_ARG_REGS, MS_SHADOW_SPACE_BYTES, XMM_ARG_REGS, XMM_RET,
    map_args, map_return,
};
pub use addr_of::{AddrOfMeta, AddrOfSideTable};
pub use anf::{AnfRewrite, is_atomic, normalise_operands};
pub use arena::IrArena;
pub use binding_name::BindingNameTable;
pub use borrow::{BorrowMeta, BorrowSideTable};
pub use call_meta::{CallMeta, CallSideTable};
pub use captures_table::{AnalyzedCapture, CapturesTable};
pub use cast_meta::CastSideTable;
pub use closure_frame_meta::{ClosureFrameMetaTable, FrameLayout};
pub use closure_meta::{CaptureMeta, CaptureKind, ClosureMeta, ClosureMetaTable};
pub use constant_pool::ConstantPoolTable;
pub use data::{DataEntry, DataSideTable, RelocSpec, RelocWidth, SectionKind};
pub use effect_rewrite::{
    HandlerTable, PerformRewrite, WithRewrite, rewrite_perform, rewrite_unsafe_passthrough,
    rewrite_with_save_restore,
};
pub use enum_layout::{
    EnumConsInfo, EnumConsSideTable, EnumDiscriminantSideTable, EnumLayout,
    EnumVariantPayloadTable, FinalisedEnumLayoutTable, EnumTypeId, MatchArmMeta, MatchArmMetaSideTable,
    MatchDispatchMeta, MatchDispatchMetaSideTable, MatchScrutineeTable, PatternBinding,
    PassingConvention,
};
pub use fn_caps::{CallSiteRequiredCapsTable, FnDeclaredCapsTable};
pub use handler_value::{HandlerInfo, HandlerSideTable, pretty_handler};
pub use instr_owner::InstrOwnerTable;
pub use instruction::{
    AluOp, ByteReg, Cond, CpuFeature, EncodingHint, InstrMode, Instruction, InstructionSideTable, IntWidth, Mnemonic,
    Operand,
    RegId, Scale, SegPrefix, SegReg,
};
pub use int_match::{IntMatchScrutinee, IntMatchScrutineeTable};
pub use lambda_param::LambdaParamTable;
pub use lambda_param_enum_ty::LambdaParamEnumTypeTable;
pub use let_meta::{AtomicOrdering, CallingConvention, InterruptAttr, LetInfo, LetMetaTable};
pub use literal_bytes::LiteralBytesTable;
pub use literal_value::LiteralValueTable;
pub use load_store::{
    LoadStoreInfo, LoadStoreSideTable, Signedness, Width, alloc_load, alloc_store,
};
pub use loop_meta::{LoopMeta, LoopMetaTable};
pub use module_field_ref::ModuleFieldRefTable;
pub use modules::{
    FieldKind, FunctorInfo, ModuleField, ModuleInfo, ModuleSideTable, pretty_module,
};
pub use monomorphisation::{MonoKey, MonomorphisationTable, TypeId};
pub use node::{EffectRowId, IrKind, IrNodeData, IrNodeId, LinClass};
pub use operators::{BINARY_OPERATORS, KNOWN_OPERATORS, UNARY_OPERATORS, is_binary_op, is_operator, is_unary_op};
pub use record_layout::{FieldAccessInfo, FieldAccessSideTable, FieldLayout, RecordLayout, RecordLayoutTable, RecordTypeId};
pub use return_record_layout::ReturnRecordLayoutTable;
pub use section_attr::{SectionAttr, SectionAttrTable};
pub use store_form::{ArrayShape, ArrayShapeTable, StoreForm, StoreFormTable};
pub use sret_frame_slots::{CallerSretFrameBumpTable, CallerSretSlot, CallerSretSlotTable};
pub use string_literal::{StringLiteralInfo, StringLiteralTable};
pub use symbol::{Symbol, SymbolKind, SymbolTable, Visibility};
pub use trip_count::TripCountTable;
pub use unroll_info::{UnrollInfo, UnrollInfoTable};
pub use walker::{IrWalker, walk};
pub use walker_ctx::WalkerCtx;

// Re-export smallvec for clients building child lists.
pub use smallvec::SmallVec;
