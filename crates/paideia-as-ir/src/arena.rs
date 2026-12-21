//! Arena allocator for IR nodes (parallels [`paideia_as_ast::AstArena`]).
//!
//! [`paideia_as_ast::AstArena`]: paideia_as_ast::AstArena

use paideia_as_diagnostics::Span;
use smallvec::SmallVec;
use std::collections::HashSet;
use std::ops::Index;

use crate::addr_of::AddrOfSideTable;
use crate::binding_name::BindingNameTable;
use crate::call_meta::CallSideTable;
use crate::captures_table::CapturesTable;
use crate::closure_frame_meta::ClosureFrameMetaTable;
use crate::closure_meta::ClosureMetaTable;
use crate::module_field_ref::ModuleFieldRefTable;
use crate::constant_pool::ConstantPoolTable;
use crate::data::DataSideTable;
use crate::enum_layout::{
    EnumConsSideTable, EnumDiscriminantSideTable, EnumVariantPayloadTable, EnumVariantPrimitiveWidthTable, FinalisedEnumLayoutTable, MatchArmMetaSideTable,
    MatchDispatchMetaSideTable, MatchJumpTableArmValuesSideTable, MatchScrutineeTable,
};
use crate::fn_caps::{CallSiteRequiredCapsTable, FnDeclaredCapsTable};
use crate::handler_value::HandlerSideTable;
use crate::instr_owner::InstrOwnerTable;
use crate::instruction::InstructionSideTable;
use crate::int_match::IntMatchScrutineeTable;
use crate::store_form::{ArrayElemBytesTable, StoreFormTable};
use crate::lambda_param::LambdaParamTable;
use crate::lambda_param_enum_ty::LambdaParamEnumTypeTable;
use crate::let_meta::LetMetaTable;
use crate::literal_bytes::LiteralBytesTable;
use crate::literal_value::LiteralValueTable;
use crate::loop_meta::LoopMetaTable;
use crate::node::{IrKind, IrNodeData, IrNodeId};
use crate::record_layout::{FieldAccessSideTable, RecordLayoutTable, FinalisedLayoutTable};
use crate::return_record_layout::ReturnRecordLayoutTable;
use crate::sret_frame_slots::{CallerSretFrameBumpTable, CallerSretSlotTable};
use crate::symbol::SymbolTable;
use crate::trip_count::TripCountTable;
use crate::unroll_info::UnrollInfoTable;

/// Slab-allocated IR storage for one source file.
///
/// Uses a side-table approach for child pointers: `IrNodeData` remains at
/// 48 bytes (preserving the budget), while children are stored separately
/// in `children_table`. This design keeps small nodes (≤4 children) inline
/// via SmallVec while avoiding the 16-byte budget constraint of adding
/// SmallVec directly to IrNodeData.
#[derive(Debug, Default)]
pub struct IrArena {
    nodes: Vec<IrNodeData>,
    /// Side-table: children_table[node.index()] = SmallVec of child IrNodeIds.
    /// The common case (≤4 children) is inline; spill to heap for larger nodes.
    children_table: Vec<SmallVec<[IrNodeId; 4]>>,
    /// Side-table: per-node instruction payloads (m9 opt passes).
    instruction_table: InstructionSideTable,
    /// Side-table: instruction IrNodeId → owning function symbol name.
    /// PAS-DEBT-B3-001: consumed by `opt::tailcall` for self-recursion
    /// detection; elaborator populates it from `instr_to_lambda` +
    /// `SymbolTable`.
    instr_owner_table: InstrOwnerTable,
    /// Side-table: Handle IrNodeId → `HandlerInfo` (effect + op bodies).
    /// PAS-DEBT-B3-002 (#1515): consumed by `opt::tailcall` to detect
    /// tail-calls nested inside a handler op body. Elaborator moves its
    /// walker-owned table into the arena at the end of the effect pass;
    /// wire-up lands as B3-002b.
    handler_side_table: HandlerSideTable,
    /// Side-table: top-level function symbol → declared capability set.
    /// PAS-DEBT-B3-002 (#1515): consumed by `opt::tailcall` to reject
    /// TCO across a capability boundary. Absent entry → no cap evidence,
    /// checker stays silent.
    fn_declared_caps_table: FnDeclaredCapsTable,
    /// Side-table: Call IrNodeId → cap set the callee requires at that site.
    /// PAS-DEBT-B3-002 (#1515): companion of `fn_declared_caps_table`.
    call_site_required_caps_table: CallSiteRequiredCapsTable,
    /// Side-table: loop metadata (entry/exit labels) indexed by Loop node ID.
    loop_meta_table: LoopMetaTable,
    /// Side-table: compile-time-known trip counts indexed by Loop node ID.
    /// PAS-DEBT-B3-003 (#1516): consumed by `opt::unroll` to decide when
    /// (and by how much) to unroll a loop. Absent entry → symbolic /
    /// unknown → pass refuses to rewrite.
    trip_count_table: TripCountTable,
    /// Side-table: post-rewrite unroll metadata indexed by original Loop
    /// node ID. PAS-DEBT-B3-003 (#1516): written by `opt::unroll` after
    /// it duplicates a loop body; downstream stages consult it to reason
    /// about the unrolled shape + optional remainder-loop node.
    unroll_info_table: UnrollInfoTable,
    /// Side-table: constant pool for repeated 64-bit immediates (m1-010 pool-constants pass).
    constant_pool_table: ConstantPoolTable,
    /// Side-table: literal values (i64) indexed by Literal node ID.
    literal_value_table: LiteralValueTable,
    /// Side-table: literal byte payloads indexed by StringLiteral node ID.
    /// PA10-002: populated by elaborator; consumed by emitter for string interning.
    literal_bytes_table: LiteralBytesTable,
    /// Side-table: data entries (.rodata/.data/.bss) indexed by Let node ID.
    data_table: DataSideTable,
    /// Side-table: binding names for Let nodes indexed by Let node ID.
    binding_name_table: BindingNameTable,
    /// Side-table: lambda parameter node IDs indexed by Lambda node ID.
    /// PA8-m1-001c: tracks the parameter pattern nodes for each Lambda.
    lambda_param_table: LambdaParamTable,
    /// Side-table: let binding mutability metadata indexed by Let node ID.
    /// Phase 6 m5-002: tracks whether a let binding is mutable (let mut x : T = ...).
    let_meta_table: LetMetaTable,
    /// Side-table: top-level binding symbol table.
    symbol_table: SymbolTable,
    /// Side-table: field access metadata indexed by FieldAccess node ID.
    /// Phase 6 m3-002: populated by elaborator, consumed by EmitWalker.
    field_access_table: FieldAccessSideTable,
    /// Side-table: module-qualified field references indexed by FieldAccess node ID.
    /// Issue #1182: populated when receiver is a module name (not struct-typed binding);
    /// consumed by emit_field_access to emit RIP-relative store against bare exported symbol.
    module_field_ref_table: ModuleFieldRefTable,
    /// Side-table: record constructor type mapping indexed by RecordCons node ID.
    /// Phase 6 m3-004: maps RecordCons nodes to their RecordTypeId for layout lookup.
    record_layout_table: RecordLayoutTable,
    /// Side-table: enum constructor metadata indexed by EnumCons node ID.
    /// PA-r17-007: maps EnumCons nodes to their EnumTypeId and variant index.
    enum_cons_table: EnumConsSideTable,
    /// Side-table: finalised enum layouts indexed by EnumTypeId.
    /// PA-r17-007: populated during emission; consumed for register/stack form dispatch.
    enum_finalised_layouts: FinalisedEnumLayoutTable,
    /// Side-table: finalised record layouts indexed by RecordTypeId.
    /// Issue #1157: populated after record layout finalization; consumed for tight-pack encoding.
    finalised_record_layouts: FinalisedLayoutTable,
    /// Side-table: per-variant record payload type lookup indexed by (EnumTypeId, variant_idx).
    /// Issue #1054: populated during elaboration to enable type-directed code generation.
    enum_variant_payload_table: EnumVariantPayloadTable,
    /// Side-table: per-variant primitive payload width lookup indexed by (EnumTypeId, variant_idx).
    /// Issue #1160: populated during elaboration for tight-pack encoding of primitive payloads.
    enum_variant_primitive_widths: EnumVariantPrimitiveWidthTable,
    /// Side-table: enum discriminant extraction metadata indexed by EnumDiscriminant node ID.
    /// PA-r17-008: maps EnumDiscriminant nodes to their EnumTypeId for discriminant load emission.
    enum_disc_info_table: EnumDiscriminantSideTable,
    /// Side-table: match arm pattern metadata indexed by match arm IrNodeId.
    /// PA-r17-008: records variant_index, payload_binder, is_default for each arm.
    match_arm_meta_table: MatchArmMetaSideTable,
    /// Side-table: match scrutinee type mapping indexed by Match node ID.
    /// PA-r17-008: maps Match nodes to their scrutinee's EnumTypeId for layout dispatch.
    match_scrutinee_table: MatchScrutineeTable,
    /// Side-table: match dispatch strategy metadata indexed by Match node ID.
    /// PA-r15-009c (#1055): populated during elaboration for matches with @jump_table attribute.
    match_dispatch_meta_table: MatchDispatchMetaSideTable,
    /// Side-table: match jump-table arm values indexed by Match node ID.
    /// PA-r15-009b (#1032): populated during elaboration for matches with @jump_table attribute.
    /// Stores (arm_value, arm_idx) pairs for rodata jump-table synthesis.
    match_jump_table_arm_values_table: MatchJumpTableArmValuesSideTable,
    /// Side-table: address-of metadata indexed by Borrow node ID.
    /// PA10-006u: populated by elaborator for `& sym` in static initializers.
    addr_of_table: AddrOfSideTable,
    /// Side-table: set of Let node IDs marked as public (`pub let`).
    /// PA904: tracks which let bindings have explicit `pub` visibility for global export.
    public_lets: HashSet<IrNodeId>,
    /// Side-table: set of Let node IDs that are statement-scope (function-local bindings).
    /// Issue #1212: tracks which let bindings are `NodeKind::StmtLet` (statement-scope)
    /// vs. `NodeKind::Let` (module-scope), used to gate data-section emission.
    stmt_lets: HashSet<IrNodeId>,
    /// Instructions the elaborator synthesized to stage an imm64 through r11
    /// (the `mov r11, imm64` and the op reading it). The r11-liveness check treats them as transparent.
    r11_stage_instrs: HashSet<IrNodeId>,
    /// Instructions control reaches other than by falling through: function
    /// entries and label targets. Optimisers must not delete one or rewrite
    /// a window that spans one (#1646).
    control_entries: HashSet<IrNodeId>,
    /// Side-table: integer-scrutinee match metadata indexed by Match node ID.
    /// Issue #1210: populated by populate_int_match_meta for integer-scrutinee matches;
    /// consumed by visit_int_match to route around the enum-only pipeline.
    int_match_scrutinee: IntMatchScrutineeTable,
    store_forms: StoreFormTable,
    array_elem_bytes: ArrayElemBytesTable,
    /// Ordering comparisons with a signed operand; every other one compares unsigned (#1669).
    signed_compares: HashSet<IrNodeId>,
    /// Side-table: lambda parameter enum types indexed by (Lambda node ID, param_index).
    /// Issue #1156: populated by populate_lambda_param_enum_types for enum-typed parameters;
    /// consumed by register_nested_lambda_params to install (RAX, RDX) pair bindings.
    lambda_param_enum_types: LambdaParamEnumTypeTable,
    /// Side-table: call site metadata indexed by App node ID.
    /// PA-r17-004: populated by pre-emit pass; consumed by emit_walker for indirect/direct dispatch.
    call_sites: CallSideTable,
    /// Side-table: lambda capture analysis indexed by Lambda node ID.
    /// Issue #994: populated by check_linearity pass; consumed by elaborator to decide ClosureCons vs Lambda.
    captures: CapturesTable,
    /// Side-table: closure body Lambda metadata (mangled name, captures, env_size).
    /// Issue #1233: populated by elaborator; consumed by emit_walker for closure body emission.
    closure_meta: ClosureMetaTable,
    /// Side-table: caller Lambda frame layout (total_size, ClosureCons slot assignments).
    /// Issue #1233: populated by emit_walker pre-pass; consumed by prologue/epilogue + emit_closure_cons.
    closure_frame_meta: ClosureFrameMetaTable,
    /// paideia-as#1424 (R220.M10): per-turn wire-fingerprint entries staged
    /// for `.rodata` emission by the elaborator's `fingerprint_emit` pass.
    ///
    /// Kept as a flat `Vec` rather than a `DataSideTable` because each
    /// fingerprint is standalone (no owning IrNodeId — it lives beside a
    /// `pub let` binding whose own DataEntry already occupies the Let's
    /// IrNodeId slot). Emitters (ELF, PE) walk this vec after
    /// `data_table.iter()` and stream each entry into `.rodata` with the
    /// entry's symbol name intact. Iteration order is insertion order —
    /// the elaborator sorts entries by originating Let NodeId before
    /// pushing, so builds are byte-stable.
    fingerprint_entries: Vec<crate::DataEntry>,
    /// PAS-DEBT-B4-002 Slice A (paideia-as#1554): finalised `RecordLayout`
    /// for each item-level Let whose declared return type is a record.
    /// Populated by the elaborator's `populate_return_record_layouts`
    /// pass before `emit_walker::walk`; consumed inside the walker when
    /// it stamps `Symbol::return_record_layout` at Let-Lambda symbol
    /// construction. Empty on symbols whose return type is not a record
    /// or whose layout the pass could not fold.
    return_record_layout_table: ReturnRecordLayoutTable,
    /// PAS-DEBT-B4-002 Slice C (paideia-as#1554): caller-owned sret
    /// slot descriptor for each record-returning App node whose
    /// placement is Memory (or a register-return call whose caller
    /// wants to materialise the pair in a persistent slot). Populated
    /// by `return_record_cons_pass::populate_return_record_cons_slots`;
    /// consumed by `emit_call.rs` to emit `lea rdi, [rbp - disp]` in
    /// place of the Slice B transient `sub/lea/add` triplet, and by
    /// the same emit path (after CALL) to splice the caller-side
    /// pair-unpack via `sysv_caller_read_return_pair` /
    /// `ms_caller_read_return_reg`. Absent entry ⇒ Slice B fallback
    /// (transient slot for Memory; no post-CALL unpack for register).
    caller_sret_slot_table: CallerSretSlotTable,
    /// PAS-DEBT-B4-002 Slice C (paideia-as#1554): total padded bytes
    /// of caller-side sret slots per caller Lambda. Consumed by
    /// `emit_visit_lambda`'s prologue block to emit `sub rsp, N` after
    /// the frame-pointer prologue; `mov rsp, rbp` in `emit_ret`
    /// releases the whole area at exit (no matching `add rsp` needed
    /// for frame-pointer functions).
    caller_sret_frame_bump_table: CallerSretFrameBumpTable,
}

impl IrArena {
    /// Construct an empty arena.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Construct an arena pre-reserved for `n` nodes.
    #[must_use]
    pub fn with_capacity(n: usize) -> Self {
        Self {
            nodes: Vec::with_capacity(n),
            children_table: Vec::with_capacity(n),
            instruction_table: InstructionSideTable::new(),
            instr_owner_table: InstrOwnerTable::new(),
            handler_side_table: HandlerSideTable::new(),
            fn_declared_caps_table: FnDeclaredCapsTable::new(),
            call_site_required_caps_table: CallSiteRequiredCapsTable::new(),
            loop_meta_table: LoopMetaTable::new(),
            trip_count_table: TripCountTable::new(),
            unroll_info_table: UnrollInfoTable::new(),
            constant_pool_table: ConstantPoolTable::new(),
            literal_value_table: LiteralValueTable::new(),
            literal_bytes_table: LiteralBytesTable::new(),
            data_table: DataSideTable::new(),
            binding_name_table: BindingNameTable::new(),
            lambda_param_table: LambdaParamTable::new(),
            let_meta_table: LetMetaTable::new(),
            symbol_table: SymbolTable::new(),
            field_access_table: FieldAccessSideTable::new(),
            module_field_ref_table: ModuleFieldRefTable::new(),
            record_layout_table: RecordLayoutTable::new(),
            enum_cons_table: EnumConsSideTable::new(),
            enum_finalised_layouts: FinalisedEnumLayoutTable::new(),
            finalised_record_layouts: FinalisedLayoutTable::new(),
            enum_variant_payload_table: EnumVariantPayloadTable::new(),
            enum_variant_primitive_widths: EnumVariantPrimitiveWidthTable::new(),
            enum_disc_info_table: EnumDiscriminantSideTable::new(),
            match_arm_meta_table: MatchArmMetaSideTable::new(),
            match_scrutinee_table: MatchScrutineeTable::new(),
            match_dispatch_meta_table: MatchDispatchMetaSideTable::new(),
            match_jump_table_arm_values_table: MatchJumpTableArmValuesSideTable::new(),
            addr_of_table: AddrOfSideTable::new(),
            public_lets: HashSet::new(),
            stmt_lets: HashSet::new(),
            r11_stage_instrs: HashSet::new(),
            control_entries: HashSet::new(),
            int_match_scrutinee: IntMatchScrutineeTable::new(),
            store_forms: StoreFormTable::new(),
            array_elem_bytes: ArrayElemBytesTable::new(),
            signed_compares: HashSet::new(),
            lambda_param_enum_types: LambdaParamEnumTypeTable::new(),
            call_sites: CallSideTable::new(),
            captures: CapturesTable::new(),
            closure_meta: ClosureMetaTable::new(),
            closure_frame_meta: ClosureFrameMetaTable::new(),
            fingerprint_entries: Vec::new(),
            return_record_layout_table: ReturnRecordLayoutTable::new(),
            caller_sret_slot_table: CallerSretSlotTable::new(),
            caller_sret_frame_bump_table: CallerSretFrameBumpTable::new(),
        }
    }

    /// Allocate a new node with the supplied kind and span. The new node
    /// inherits the default `lin_class = Unrestricted` and
    /// `effect_row = EMPTY`. The elaborator may mutate those fields in
    /// later passes. No children are initially set.
    ///
    /// Returns the freshly-allocated [`IrNodeId`].
    pub fn alloc(&mut self, kind: IrKind, span: Span) -> IrNodeId {
        let next = self.nodes.len() + 1;
        let id = IrNodeId::new(u32::try_from(next).expect("more than u32::MAX nodes"))
            .expect("non-zero next index");
        self.nodes.push(IrNodeData::new(kind, span));
        self.children_table.push(SmallVec::new());
        id
    }

    /// Allocate a new node with the supplied kind, span, and immediate children.
    /// The new node inherits the default `lin_class = Unrestricted` and
    /// `effect_row = EMPTY`. The elaborator may mutate those fields in
    /// later passes.
    ///
    /// Returns the freshly-allocated [`IrNodeId`].
    pub fn alloc_with_children<I>(&mut self, kind: IrKind, span: Span, children: I) -> IrNodeId
    where
        I: IntoIterator<Item = IrNodeId>,
    {
        let next = self.nodes.len() + 1;
        let id = IrNodeId::new(u32::try_from(next).expect("more than u32::MAX nodes"))
            .expect("non-zero next index");
        self.nodes.push(IrNodeData::new(kind, span));
        self.children_table.push(children.into_iter().collect());
        id
    }

    /// Number of nodes allocated so far.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// `true` iff no nodes have been allocated.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Borrow the underlying slice of node data.
    #[must_use]
    pub fn as_slice(&self) -> &[IrNodeData] {
        &self.nodes
    }

    /// Return `None` if `id` was not minted by this arena.
    #[must_use]
    pub fn get(&self, id: IrNodeId) -> Option<&IrNodeData> {
        self.nodes.get(id.index())
    }

    /// Mutable access to the node data; the elaborator updates `lin_class`
    /// and `effect_row` through this.
    pub fn get_mut(&mut self, id: IrNodeId) -> Option<&mut IrNodeData> {
        self.nodes.get_mut(id.index())
    }

    /// Return the immediate children of a node in source order.
    /// Returns an empty slice if the node does not exist or has no children.
    #[must_use]
    pub fn children(&self, id: IrNodeId) -> &[IrNodeId] {
        self.children_table
            .get(id.index())
            .map(|sv| sv.as_slice())
            .unwrap_or(&[])
    }

    /// Return mutable access to the immediate children of a node.
    /// Allows builders to populate children after node creation.
    pub fn children_mut(&mut self, id: IrNodeId) -> Option<&mut SmallVec<[IrNodeId; 4]>> {
        self.children_table.get_mut(id.index())
    }

    /// Borrow the instruction side-table (read-only).
    #[must_use]
    pub fn instructions(&self) -> &InstructionSideTable {
        &self.instruction_table
    }

    /// Borrow the instruction side-table (mutable).
    pub fn instructions_mut(&mut self) -> &mut InstructionSideTable {
        &mut self.instruction_table
    }

    /// Borrow the instruction-owner side-table (read-only).
    /// PAS-DEBT-B3-001: maps instruction IrNodeId → owning function name.
    #[must_use]
    pub fn instr_owner(&self) -> &InstrOwnerTable {
        &self.instr_owner_table
    }

    /// Borrow the instruction-owner side-table (mutable).
    pub fn instr_owner_mut(&mut self) -> &mut InstrOwnerTable {
        &mut self.instr_owner_table
    }

    /// Borrow the handler side-table (read-only).
    /// PAS-DEBT-B3-002 (#1515): maps Handle IrNodeId → `HandlerInfo`.
    #[must_use]
    pub fn handler_side_table(&self) -> &HandlerSideTable {
        &self.handler_side_table
    }

    /// Borrow the handler side-table (mutable). Elaborator moves its
    /// walker-populated table here after effect-row analysis (B3-002b).
    pub fn handler_side_table_mut(&mut self) -> &mut HandlerSideTable {
        &mut self.handler_side_table
    }

    /// Borrow the function-declared-caps side-table (read-only).
    /// PAS-DEBT-B3-002 (#1515): consumed by `opt::tailcall`.
    #[must_use]
    pub fn fn_declared_caps(&self) -> &FnDeclaredCapsTable {
        &self.fn_declared_caps_table
    }

    /// Borrow the function-declared-caps side-table (mutable).
    pub fn fn_declared_caps_mut(&mut self) -> &mut FnDeclaredCapsTable {
        &mut self.fn_declared_caps_table
    }

    /// Borrow the call-site-required-caps side-table (read-only).
    /// PAS-DEBT-B3-002 (#1515): consumed by `opt::tailcall`.
    #[must_use]
    pub fn call_site_required_caps(&self) -> &CallSiteRequiredCapsTable {
        &self.call_site_required_caps_table
    }

    /// Borrow the call-site-required-caps side-table (mutable).
    pub fn call_site_required_caps_mut(&mut self) -> &mut CallSiteRequiredCapsTable {
        &mut self.call_site_required_caps_table
    }

    /// Borrow the loop metadata side-table (read-only).
    #[must_use]
    pub fn loop_meta(&self) -> &LoopMetaTable {
        &self.loop_meta_table
    }

    /// Borrow the loop metadata side-table (mutable).
    pub fn loop_meta_mut(&mut self) -> &mut LoopMetaTable {
        &mut self.loop_meta_table
    }

    /// Borrow the trip-count side-table (read-only).
    /// PAS-DEBT-B3-003 (#1516): maps a Loop IrNodeId → known trip count.
    #[must_use]
    pub fn trip_counts(&self) -> &TripCountTable {
        &self.trip_count_table
    }

    /// Borrow the trip-count side-table (mutable).
    pub fn trip_counts_mut(&mut self) -> &mut TripCountTable {
        &mut self.trip_count_table
    }

    /// Borrow the unroll-info side-table (read-only).
    /// PAS-DEBT-B3-003 (#1516): populated by `opt::unroll`.
    #[must_use]
    pub fn unroll_info(&self) -> &UnrollInfoTable {
        &self.unroll_info_table
    }

    /// Borrow the unroll-info side-table (mutable).
    pub fn unroll_info_mut(&mut self) -> &mut UnrollInfoTable {
        &mut self.unroll_info_table
    }

    /// Borrow the constant pool side-table (read-only).
    #[must_use]
    pub fn constant_pool(&self) -> &ConstantPoolTable {
        &self.constant_pool_table
    }

    /// Borrow the constant pool side-table (mutable).
    pub fn constant_pool_mut(&mut self) -> &mut ConstantPoolTable {
        &mut self.constant_pool_table
    }

    /// Borrow the literal value side-table (read-only).
    #[must_use]
    pub fn literal_values(&self) -> &LiteralValueTable {
        &self.literal_value_table
    }

    /// Borrow the literal value side-table (mutable).
    pub fn literal_values_mut(&mut self) -> &mut LiteralValueTable {
        &mut self.literal_value_table
    }

    /// Borrow the literal bytes side-table (read-only).
    /// PA10-002: provides access to raw byte payloads for StringLiteral nodes.
    #[must_use]
    pub fn literal_bytes(&self) -> &LiteralBytesTable {
        &self.literal_bytes_table
    }

    /// Borrow the literal bytes side-table (mutable).
    pub fn literal_bytes_mut(&mut self) -> &mut LiteralBytesTable {
        &mut self.literal_bytes_table
    }

    /// Borrow the data side-table (read-only).
    #[must_use]
    pub fn data(&self) -> &DataSideTable {
        &self.data_table
    }

    /// Borrow the data side-table (mutable).
    pub fn data_mut(&mut self) -> &mut DataSideTable {
        &mut self.data_table
    }

    /// Borrow the fingerprint entry list (read-only).
    ///
    /// paideia-as#1424 (R220.M10). Populated by the elaborator's
    /// `fingerprint_emit` pass from `AstArena::item_fingerprint`. Each
    /// entry is a NUL-terminated byte string staged for `.rodata`
    /// emission under the symbol `fp_<name>`; emitters walk this vec
    /// after `data().iter()`.
    #[must_use]
    pub fn fingerprints(&self) -> &[crate::DataEntry] {
        &self.fingerprint_entries
    }

    /// Borrow the fingerprint entry list (mutable).
    pub fn fingerprints_mut(&mut self) -> &mut Vec<crate::DataEntry> {
        &mut self.fingerprint_entries
    }

    /// Borrow the binding name side-table (read-only).
    #[must_use]
    pub fn binding_names(&self) -> &BindingNameTable {
        &self.binding_name_table
    }

    /// Borrow the binding name side-table (mutable).
    pub fn binding_names_mut(&mut self) -> &mut BindingNameTable {
        &mut self.binding_name_table
    }

    /// Borrow the lambda parameter side-table (read-only).
    /// PA8-m1-001c: provides access to parameter node IDs for Lambda nodes.
    #[must_use]
    pub fn lambda_params(&self) -> &LambdaParamTable {
        &self.lambda_param_table
    }

    /// Borrow the lambda parameter side-table (mutable).
    pub fn lambda_params_mut(&mut self) -> &mut LambdaParamTable {
        &mut self.lambda_param_table
    }

    /// Borrow the let metadata side-table (read-only).
    /// Phase 6 m5-002: provides access to LetInfo for Let nodes.
    #[must_use]
    pub fn let_meta(&self) -> &LetMetaTable {
        &self.let_meta_table
    }

    /// Borrow the let metadata side-table (mutable).
    pub fn let_meta_mut(&mut self) -> &mut LetMetaTable {
        &mut self.let_meta_table
    }

    /// Borrow the symbol table (read-only).
    #[must_use]
    pub fn symbols(&self) -> &SymbolTable {
        &self.symbol_table
    }

    /// Borrow the symbol table (mutable).
    pub fn symbols_mut(&mut self) -> &mut SymbolTable {
        &mut self.symbol_table
    }

    /// Borrow the field access table (read-only).
    /// Phase 6 m3-002: provides access to FieldAccessInfo for FieldAccess nodes.
    #[must_use]
    pub fn field_access_info(&self) -> &FieldAccessSideTable {
        &self.field_access_table
    }

    /// Borrow the field access table (mutable).
    pub fn field_access_info_mut(&mut self) -> &mut FieldAccessSideTable {
        &mut self.field_access_table
    }

    /// Borrow the module-field-ref table (read-only).
    /// Issue #1182: provides field name for cross-module field assignments.
    #[must_use]
    pub fn module_field_refs(&self) -> &ModuleFieldRefTable {
        &self.module_field_ref_table
    }

    /// Borrow the module-field-ref table (mutable).
    pub fn module_field_refs_mut(&mut self) -> &mut ModuleFieldRefTable {
        &mut self.module_field_ref_table
    }

    /// Borrow the record layout table (read-only).
    /// Phase 6 m3-004: provides RecordTypeId for RecordCons nodes.
    #[must_use]
    pub fn record_layout_table(&self) -> &RecordLayoutTable {
        &self.record_layout_table
    }

    /// Borrow the record layout table (mutable).
    pub fn record_layout_table_mut(&mut self) -> &mut RecordLayoutTable {
        &mut self.record_layout_table
    }

    /// Borrow the return-record-layout table (read-only).
    ///
    /// PAS-DEBT-B4-002 Slice A (paideia-as#1554). Populated by the
    /// elaborator's `populate_return_record_layouts` pass; consumed by
    /// `emit_walker::walk` to stamp `Symbol::return_record_layout` at
    /// Let-Lambda symbol construction. See `return_record_layout.rs`
    /// for the "keyed by Let, not by Lambda" convention.
    #[must_use]
    pub fn return_record_layout_table(&self) -> &ReturnRecordLayoutTable {
        &self.return_record_layout_table
    }

    /// Borrow the return-record-layout table (mutable).
    pub fn return_record_layout_table_mut(&mut self) -> &mut ReturnRecordLayoutTable {
        &mut self.return_record_layout_table
    }

    /// Borrow the caller-side sret slot table (read-only).
    ///
    /// PAS-DEBT-B4-002 Slice C (paideia-as#1554). See
    /// `sret_frame_slots.rs` for the "keyed by App IrNodeId, absent =
    /// Slice B fallback" convention.
    #[must_use]
    pub fn caller_sret_slot_table(&self) -> &CallerSretSlotTable {
        &self.caller_sret_slot_table
    }

    /// Borrow the caller-side sret slot table (mutable).
    pub fn caller_sret_slot_table_mut(&mut self) -> &mut CallerSretSlotTable {
        &mut self.caller_sret_slot_table
    }

    /// Borrow the caller-side sret frame bump table (read-only).
    ///
    /// PAS-DEBT-B4-002 Slice C (paideia-as#1554). Keyed by caller
    /// Lambda IrNodeId; value is the total padded bytes of caller-
    /// side sret slots to reserve in the prologue.
    #[must_use]
    pub fn caller_sret_frame_bump_table(&self) -> &CallerSretFrameBumpTable {
        &self.caller_sret_frame_bump_table
    }

    /// Borrow the caller-side sret frame bump table (mutable).
    pub fn caller_sret_frame_bump_table_mut(&mut self) -> &mut CallerSretFrameBumpTable {
        &mut self.caller_sret_frame_bump_table
    }

    /// Borrow the enum cons side-table (read-only).
    /// PA-r17-007: provides EnumConsInfo for EnumCons nodes.
    #[must_use]
    pub fn enum_cons_info(&self) -> &EnumConsSideTable {
        &self.enum_cons_table
    }

    /// Borrow the enum cons side-table (mutable).
    pub fn enum_cons_info_mut(&mut self) -> &mut EnumConsSideTable {
        &mut self.enum_cons_table
    }

    /// Borrow the enum layout table (read-only).
    /// PA-r17-007: provides EnumLayout for enum types.
    #[must_use]
    pub fn enum_layout_table(&self) -> &FinalisedEnumLayoutTable {
        &self.enum_finalised_layouts
    }

    /// Borrow the enum layout table (mutable).
    pub fn enum_layout_table_mut(&mut self) -> &mut FinalisedEnumLayoutTable {
        &mut self.enum_finalised_layouts
    }

    /// Borrow the finalised record layouts table (read-only).
    /// Issue #1157: provides RecordLayout for records used in tight-pack encoding.
    #[must_use]
    pub fn finalised_record_layouts(&self) -> &FinalisedLayoutTable {
        &self.finalised_record_layouts
    }

    /// Borrow the finalised record layouts table (mutable).
    pub fn finalised_record_layouts_mut(&mut self) -> &mut FinalisedLayoutTable {
        &mut self.finalised_record_layouts
    }

    /// Borrow the enum discriminant info side-table (read-only).
    /// PA-r17-008: provides EnumTypeId for EnumDiscriminant nodes.
    #[must_use]
    pub fn enum_disc_info(&self) -> &EnumDiscriminantSideTable {
        &self.enum_disc_info_table
    }

    /// Borrow the enum discriminant info side-table (mutable).
    pub fn enum_disc_info_mut(&mut self) -> &mut EnumDiscriminantSideTable {
        &mut self.enum_disc_info_table
    }

    /// Borrow the enum variant payload side-table (read-only).
    /// Issue #1054: provides RecordTypeId for per-variant payload lookup.
    #[must_use]
    pub fn enum_variant_payload_table(&self) -> &EnumVariantPayloadTable {
        &self.enum_variant_payload_table
    }

    /// Borrow the enum variant payload side-table (mutable).
    pub fn enum_variant_payload_table_mut(&mut self) -> &mut EnumVariantPayloadTable {
        &mut self.enum_variant_payload_table
    }

    /// Borrow the enum variant primitive width side-table (read-only).
    /// Issue #1160: provides byte width for per-variant primitive payload tight-pack encoding.
    #[must_use]
    pub fn enum_variant_primitive_widths(&self) -> &EnumVariantPrimitiveWidthTable {
        &self.enum_variant_primitive_widths
    }

    /// Borrow the enum variant primitive width side-table (mutable).
    pub fn enum_variant_primitive_widths_mut(&mut self) -> &mut EnumVariantPrimitiveWidthTable {
        &mut self.enum_variant_primitive_widths
    }

    /// Borrow the match arm metadata side-table (read-only).
    /// PA-r17-008: provides MatchArmMeta for match arm nodes.
    #[must_use]
    pub fn match_arm_meta(&self) -> &MatchArmMetaSideTable {
        &self.match_arm_meta_table
    }

    /// Borrow the match arm metadata side-table (mutable).
    pub fn match_arm_meta_mut(&mut self) -> &mut MatchArmMetaSideTable {
        &mut self.match_arm_meta_table
    }

    /// Borrow the match scrutinee type table (read-only).
    /// PA-r17-008: provides EnumTypeId for Match nodes.
    #[must_use]
    pub fn match_scrutinee_table(&self) -> &MatchScrutineeTable {
        &self.match_scrutinee_table
    }

    /// Borrow the match scrutinee type table (mutable).
    pub fn match_scrutinee_table_mut(&mut self) -> &mut MatchScrutineeTable {
        &mut self.match_scrutinee_table
    }

    /// Borrow the match dispatch metadata side-table (read-only).
    /// PA-r15-009c (#1055): provides MatchDispatchMeta for Match nodes with @jump_table.
    #[must_use]
    pub fn match_dispatch_meta(&self) -> &MatchDispatchMetaSideTable {
        &self.match_dispatch_meta_table
    }

    /// Borrow the match dispatch metadata side-table (mutable).
    pub fn match_dispatch_meta_mut(&mut self) -> &mut MatchDispatchMetaSideTable {
        &mut self.match_dispatch_meta_table
    }

    /// Borrow the match jump-table arm values side-table (read-only).
    /// PA-r15-009b (#1032): provides arm value/index pairs for rodata jump-table synthesis.
    #[must_use]
    pub fn match_jump_table_arm_values(&self) -> &MatchJumpTableArmValuesSideTable {
        &self.match_jump_table_arm_values_table
    }

    /// Borrow the match jump-table arm values side-table (mutable).
    pub fn match_jump_table_arm_values_mut(&mut self) -> &mut MatchJumpTableArmValuesSideTable {
        &mut self.match_jump_table_arm_values_table
    }

    /// Borrow the address-of side-table (read-only).
    /// PA10-006u: provides access to AddrOfMeta for Borrow nodes in static initializers.
    #[must_use]
    pub fn addr_of(&self) -> &AddrOfSideTable {
        &self.addr_of_table
    }

    /// Borrow the address-of side-table (mutable).
    pub fn addr_of_mut(&mut self) -> &mut AddrOfSideTable {
        &mut self.addr_of_table
    }

    /// Get the set of Let node IDs marked as public.
    #[must_use]
    pub fn public_lets(&self) -> &HashSet<IrNodeId> {
        &self.public_lets
    }

    /// Borrow the public_lets set (mutable).
    pub fn public_lets_mut(&mut self) -> &mut HashSet<IrNodeId> {
        &mut self.public_lets
    }

    /// Check if a Let node ID is marked as public.
    #[must_use]
    pub fn is_public_let(&self, id: IrNodeId) -> bool {
        self.public_lets.contains(&id)
    }

    /// Get the set of Let node IDs that are statement-scope (function-local).
    #[must_use]
    pub fn stmt_lets(&self) -> &HashSet<IrNodeId> {
        &self.stmt_lets
    }

    /// Borrow the stmt_lets set (mutable).
    pub fn stmt_lets_mut(&mut self) -> &mut HashSet<IrNodeId> {
        &mut self.stmt_lets
    }

    /// Check if a Let node ID is statement-scope (function-local).
    #[must_use]
    pub fn is_stmt_let(&self, id: IrNodeId) -> bool {
        self.stmt_lets.contains(&id)
    }

    /// Mark `id` as an elaborator-synthesized r11 staging instruction.
    pub fn mark_r11_stage(&mut self, id: IrNodeId) {
        self.r11_stage_instrs.insert(id);
    }

    /// Whether `id` was synthesized to stage an imm64 through r11.
    #[must_use]
    pub fn is_r11_stage(&self, id: IrNodeId) -> bool {
        self.r11_stage_instrs.contains(&id)
    }

    /// Mark `id` as a place control enters: a function entry or label target.
    pub fn mark_control_entry(&mut self, id: IrNodeId) {
        self.control_entries.insert(id);
    }

    /// Whether control can reach `id` other than from the instruction before it.
    #[must_use]
    pub fn is_control_entry(&self, id: IrNodeId) -> bool {
        self.control_entries.contains(&id)
    }

    /// Borrow the integer-scrutinee match side-table (read-only).
    /// Issue #1210: provides access to IntMatchScrutinee for Match nodes.
    #[must_use]
    pub fn int_match_scrutinee(&self) -> &IntMatchScrutineeTable {
        &self.int_match_scrutinee
    }

    /// Borrow the integer-scrutinee match side-table (mutable).
    pub fn int_match_scrutinee_mut(&mut self) -> &mut IntMatchScrutineeTable {
        &mut self.int_match_scrutinee
    }

    /// The l-value form of each Store node.
    #[must_use]
    pub fn store_forms(&self) -> &StoreFormTable {
        &self.store_forms
    }

    /// Borrow the store-form side-table (mutable).
    pub fn store_forms_mut(&mut self) -> &mut StoreFormTable {
        &mut self.store_forms
    }

    /// The element width of each array-typed `let`.
    #[must_use]
    pub fn array_elem_bytes(&self) -> &ArrayElemBytesTable {
        &self.array_elem_bytes
    }

    /// Borrow the array element-width side-table (mutable).
    pub fn array_elem_bytes_mut(&mut self) -> &mut ArrayElemBytesTable {
        &mut self.array_elem_bytes
    }

    /// Mark the comparison `id` as signed.
    pub fn mark_signed_compare(&mut self, id: IrNodeId) {
        self.signed_compares.insert(id);
    }

    /// Whether the comparison `id` has a signed operand.
    #[must_use]
    pub fn is_signed_compare(&self, id: IrNodeId) -> bool {
        self.signed_compares.contains(&id)
    }

    /// Borrow the lambda parameter enum types side-table (read-only).
    /// Issue #1156: provides access to EnumTypeId for lambda parameters.
    #[must_use]
    pub fn lambda_param_enum_types(&self) -> &LambdaParamEnumTypeTable {
        &self.lambda_param_enum_types
    }

    /// Borrow the lambda parameter enum types side-table (mutable).
    pub fn lambda_param_enum_types_mut(&mut self) -> &mut LambdaParamEnumTypeTable {
        &mut self.lambda_param_enum_types
    }

    /// Borrow the call sites side-table (read-only).
    /// PA-r17-004: provides access to CallMeta for App nodes.
    #[must_use]
    pub fn call_sites(&self) -> &CallSideTable {
        &self.call_sites
    }

    /// Borrow the call sites side-table (mutable).
    pub fn call_sites_mut(&mut self) -> &mut CallSideTable {
        &mut self.call_sites
    }

    /// Borrow the captures side-table (read-only).
    /// Issue #994: provides analyzed captures for lambda nodes.
    #[must_use]
    pub fn captures(&self) -> &CapturesTable {
        &self.captures
    }

    /// Borrow the captures side-table (mutable).
    pub fn captures_mut(&mut self) -> &mut CapturesTable {
        &mut self.captures
    }

    /// Borrow the closure metadata side-table (read-only).
    /// Issue #1233: provides ClosureMeta for closure body Lambda nodes.
    #[must_use]
    pub fn closure_meta(&self) -> &ClosureMetaTable {
        &self.closure_meta
    }

    /// Borrow the closure metadata side-table (mutable).
    pub fn closure_meta_mut(&mut self) -> &mut ClosureMetaTable {
        &mut self.closure_meta
    }

    /// Borrow the closure frame layout side-table (read-only).
    /// Issue #1233: provides FrameLayout for caller Lambda nodes containing ClosureCons nodes.
    #[must_use]
    pub fn closure_frame_meta(&self) -> &ClosureFrameMetaTable {
        &self.closure_frame_meta
    }

    /// Borrow the closure frame layout side-table (mutable).
    pub fn closure_frame_meta_mut(&mut self) -> &mut ClosureFrameMetaTable {
        &mut self.closure_frame_meta
    }
}

impl Index<IrNodeId> for IrArena {
    type Output = IrNodeData;

    fn index(&self, id: IrNodeId) -> &Self::Output {
        &self.nodes[id.index()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paideia_as_diagnostics::FileId;

    fn span() -> Span {
        Span::new(FileId::new(1).unwrap(), 0, 1)
    }

    #[test]
    fn alloc_returns_increasing_ids() {
        let mut a = IrArena::new();
        let a1 = a.alloc(IrKind::Placeholder, span());
        let a2 = a.alloc(IrKind::Module, span());
        assert_eq!(a1.get(), 1);
        assert_eq!(a2.get(), 2);
    }

    #[test]
    fn index_returns_node_data() {
        let mut a = IrArena::new();
        let id = a.alloc(IrKind::Lambda, span());
        assert_eq!(a[id].kind, IrKind::Lambda);
        assert_eq!(a[id].span, span());
    }

    #[test]
    fn get_mut_allows_elaborator_to_update_class_and_effects() {
        let mut a = IrArena::new();
        let id = a.alloc(IrKind::Let, span());
        let d = a.get_mut(id).unwrap();
        d.lin_class = crate::node::LinClass::Linear;
        d.effect_row = crate::node::EffectRowId(7);
        assert_eq!(a[id].lin_class, crate::node::LinClass::Linear);
        assert_eq!(a[id].effect_row, crate::node::EffectRowId(7));
    }

    #[test]
    fn len_and_empty_track_state() {
        let mut a = IrArena::new();
        assert!(a.is_empty());
        a.alloc(IrKind::Placeholder, span());
        assert_eq!(a.len(), 1);
    }

    #[test]
    fn var_and_literal_have_no_children() {
        let mut a = IrArena::new();
        let var_id = a.alloc(IrKind::Var, span());
        let lit_id = a.alloc(IrKind::Literal, span());
        assert!(a.children(var_id).is_empty());
        assert!(a.children(lit_id).is_empty());
    }

    #[test]
    fn let_has_one_child() {
        let mut a = IrArena::new();
        let value_id = a.alloc(IrKind::Var, span());
        let let_id = a.alloc_with_children(IrKind::Let, span(), [value_id]);
        assert_eq!(a.children(let_id).len(), 1);
        assert_eq!(a.children(let_id)[0], value_id);
    }

    #[test]
    fn app_has_callee_plus_args() {
        let mut a = IrArena::new();
        let callee_id = a.alloc(IrKind::Var, span());
        let arg1_id = a.alloc(IrKind::Literal, span());
        let arg2_id = a.alloc(IrKind::Literal, span());
        let app_id = a.alloc_with_children(IrKind::App, span(), [callee_id, arg1_id, arg2_id]);
        let children = a.children(app_id);
        assert_eq!(children.len(), 3);
        assert_eq!(children[0], callee_id);
        assert_eq!(children[1], arg1_id);
        assert_eq!(children[2], arg2_id);
    }

    #[test]
    fn empty_module_has_no_items_children() {
        let mut a = IrArena::new();
        let mod_id = a.alloc(IrKind::Module, span());
        assert!(a.children(mod_id).is_empty());
    }

    #[test]
    fn module_with_items_has_item_children() {
        let mut a = IrArena::new();
        let item1 = a.alloc(IrKind::Var, span());
        let item2 = a.alloc(IrKind::Literal, span());
        let item3 = a.alloc(IrKind::Var, span());
        let mod_id = a.alloc_with_children(IrKind::Module, span(), [item1, item2, item3]);
        let children = a.children(mod_id);
        assert_eq!(children.len(), 3);
        assert_eq!(children[0], item1);
        assert_eq!(children[1], item2);
        assert_eq!(children[2], item3);
    }

    #[test]
    fn children_mut_allows_building_children_after_alloc() {
        let mut a = IrArena::new();
        let child1 = a.alloc(IrKind::Var, span());
        let child2 = a.alloc(IrKind::Literal, span());
        let parent_id = a.alloc(IrKind::Let, span());

        // Add children after allocation
        {
            let children = a.children_mut(parent_id).unwrap();
            children.push(child1);
            children.push(child2);
        }

        let result_children = a.children(parent_id);
        assert_eq!(result_children.len(), 2);
        assert_eq!(result_children[0], child1);
        assert_eq!(result_children[1], child2);
    }

    #[test]
    fn size_budget_assertion() {
        // IrNodeData is 20 bytes (u8 + u8 + u32 + 12-byte Span with alignment).
        // Phase-1 AC budget: ≤ 48 bytes. Side-table keeps IrNodeData clean.
        assert!(std::mem::size_of::<IrNodeData>() <= 48);
    }

    #[test]
    fn closure_cons_node_kind_and_children() {
        let mut a = IrArena::new();
        let capture1 = a.alloc(IrKind::Var, span());
        let capture2 = a.alloc(IrKind::Var, span());
        let closure_cons_id = a.alloc_with_children(IrKind::ClosureCons, span(), [capture1, capture2]);

        let node = a.get(closure_cons_id).unwrap();
        assert_eq!(node.kind, IrKind::ClosureCons);

        let children = a.children(closure_cons_id);
        assert_eq!(children.len(), 2);
        assert_eq!(children[0], capture1);
        assert_eq!(children[1], capture2);
    }

    #[test]
    fn closure_meta_populate_and_read() {
        use crate::closure_meta::{CaptureMeta, CaptureKind, ClosureMeta};

        let mut a = IrArena::new();
        let lambda_id = IrNodeId::new(42).unwrap();

        let meta = ClosureMeta {
            mangled_name: "closure_test_42".to_string(),
            captures: vec![
                CaptureMeta {
                    name: "x".to_string(),
                    offset: 0,
                    kind: CaptureKind::Consume,
                },
                CaptureMeta {
                    name: "y".to_string(),
                    offset: 8,
                    kind: CaptureKind::Reference,
                },
            ],
            env_size: 16,
        };

        a.closure_meta_mut().insert(lambda_id, meta.clone());

        let retrieved = a.closure_meta().get(lambda_id);
        assert!(retrieved.is_some());
        let m = retrieved.unwrap();
        assert_eq!(m.mangled_name, "closure_test_42");
        assert_eq!(m.captures.len(), 2);
        assert_eq!(m.captures[0].name, "x");
        assert_eq!(m.captures[1].name, "y");
        assert_eq!(m.env_size, 16);
    }

    #[test]
    fn closure_meta_empty_entry_returns_none() {
        let a = IrArena::new();
        let lambda_id = IrNodeId::new(999).unwrap();
        assert!(a.closure_meta().get(lambda_id).is_none());
    }

    #[test]
    fn closure_frame_meta_populate_and_read() {
        use crate::closure_frame_meta::FrameLayout;

        let mut a = IrArena::new();
        let caller_lambda_id = IrNodeId::new(100).unwrap();

        let mut layout = FrameLayout::new();
        layout.total_size = 64;
        let cc_id = IrNodeId::new(10).unwrap();
        layout.assign_slot(cc_id, 0, 16);

        a.closure_frame_meta_mut().insert(caller_lambda_id, layout);

        let retrieved = a.closure_frame_meta().get(caller_lambda_id);
        assert!(retrieved.is_some());
        let layout_ref = retrieved.unwrap();
        assert_eq!(layout_ref.total_size, 64);
        assert_eq!(layout_ref.fat_offset(cc_id), Some(0));
        assert_eq!(layout_ref.env_offset(cc_id), Some(16));
    }

    #[test]
    fn closure_frame_meta_empty_entry_returns_none() {
        let a = IrArena::new();
        let lambda_id = IrNodeId::new(888).unwrap();
        assert!(a.closure_frame_meta().get(lambda_id).is_none());
    }

    #[test]
    fn closure_frame_meta_mutable_access() {
        use crate::closure_frame_meta::FrameLayout;

        let mut a = IrArena::new();
        let caller_lambda_id = IrNodeId::new(200).unwrap();

        let layout = FrameLayout::new();
        a.closure_frame_meta_mut().insert(caller_lambda_id, layout);

        {
            let layout_mut = a.closure_frame_meta_mut().get_mut(caller_lambda_id);
            assert!(layout_mut.is_some());
            let lm = layout_mut.unwrap();
            lm.total_size = 32;
            let cc_id = IrNodeId::new(20).unwrap();
            lm.assign_slot(cc_id, 0, 16);
        }

        let layout_final = a.closure_frame_meta().get(caller_lambda_id).unwrap();
        assert_eq!(layout_final.total_size, 32);
        assert_eq!(layout_final.get_slot(IrNodeId::new(20).unwrap()), Some((0, 16)));
    }

    #[test]
    fn closure_cons_with_no_captures() {
        let mut a = IrArena::new();
        let closure_cons_id = a.alloc(IrKind::ClosureCons, span());

        let node = a.get(closure_cons_id).unwrap();
        assert_eq!(node.kind, IrKind::ClosureCons);

        let children = a.children(closure_cons_id);
        assert!(children.is_empty());
    }
}
