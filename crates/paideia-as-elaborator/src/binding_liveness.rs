//! Which local names a function may still read at a point of its body (#1653, #1654).
//!
//! Positions come from one pre-order walk of the function's IR. A read is ordered
//! before a point only when the two sit in different statements of one `Action` that no
//! loop or handler encloses; every other placement counts as a later read, so the
//! answer errs towards live. An `unsafe` block reads every name.

use std::collections::{HashMap, HashSet};

use paideia_as_ir::instruction::RegId;
use paideia_as_ir::{IrArena, IrKind, IrNodeId, abi};

use crate::emit_pass_state::RspOwner;
use crate::emit_walker::EmitWalker;

/// Where a node sits in the function's pre-order walk.
#[derive(Clone, Copy, Debug)]
struct Place {
    kind: Option<IrKind>,
    parent: Option<IrNodeId>,
    depth: u32,
    /// Index among the parent's children.
    slot: usize,
    start: u32,
    /// Last pre-order index inside this node's subtree.
    end: u32,
}

#[derive(Default, Debug)]
pub(crate) struct BindingLiveness {
    function: Option<IrNodeId>,
    places: HashMap<IrNodeId, Place>,
    reads: HashMap<String, Vec<IrNodeId>>,
    /// Nodes that may read any name.
    opaque: Vec<IrNodeId>,
}

impl BindingLiveness {
    pub(crate) fn of_function(lambda: IrNodeId, arena: &IrArena) -> Self {
        let mut this = Self { function: Some(lambda), ..Self::default() };
        let mut definitions: HashSet<IrNodeId> = HashSet::new();
        let mut next = 0u32;
        // (node, parent, slot, subtree done)
        let mut stack: Vec<(IrNodeId, Option<IrNodeId>, usize, bool)> = vec![(lambda, None, 0, false)];
        while let Some((id, parent, slot, done)) = stack.pop() {
            if done {
                if let Some(p) = this.places.get_mut(&id) {
                    p.end = next - 1;
                }
                continue;
            }
            if this.places.contains_key(&id) {
                continue;
            }
            let kind = arena.get(id).map(|n| n.kind);
            let depth = parent.and_then(|p| this.places.get(&p)).map_or(0, |p| p.depth + 1);
            this.places.insert(id, Place { kind, parent, depth, slot, start: next, end: next });
            next += 1;
            // A guard hangs off its arm's side table, not its children, and runs before the body.
            let mut children = arena.children(id).to_vec();
            if let Some(guard) = arena.match_arm_meta().get(id).and_then(|m| m.guard) {
                children.insert(0, guard);
            }
            match kind {
                Some(IrKind::Lambda) => definitions.extend(arena.lambda_params().get(id).unwrap_or(&[])),
                // Statement lets carry their name as a leading `Var`.
                Some(IrKind::Let) if children.len() > 1 => {
                    definitions.insert(children[0]);
                }
                Some(IrKind::Var) if !definitions.contains(&id) => {
                    if let Some(name) = arena.binding_names().get(id) {
                        this.reads.entry(name.to_string()).or_default().push(id);
                    }
                }
                Some(IrKind::Unsafe) => this.opaque.push(id),
                _ => {}
            }
            stack.push((id, parent, slot, true));
            for (i, &child) in children.iter().enumerate().rev() {
                stack.push((child, Some(id), i, false));
            }
        }
        this
    }

    pub(crate) fn function(&self) -> Option<IrNodeId> {
        self.function
    }

    /// True when `name` may be read once `point` has been evaluated.
    pub(crate) fn read_after(&self, point: IrNodeId, name: &str) -> bool {
        self.read(point, name, false)
    }

    /// True when `name` may be read while or after `point` is evaluated.
    pub(crate) fn read_from(&self, point: IrNodeId, name: &str) -> bool {
        self.read(point, name, true)
    }

    fn read(&self, point: IrNodeId, name: &str, inside: bool) -> bool {
        let Some(&at) = self.places.get(&point) else { return true };
        let mut sites = self.reads.get(name).into_iter().flatten().chain(&self.opaque);
        sites.any(|site| self.may_follow(*site, at, inside))
    }

    /// May `site` run after the point at `at` starts (`inside`) or after it ends?
    fn may_follow(&self, site: IrNodeId, at: Place, inside: bool) -> bool {
        let Some(&s) = self.places.get(&site) else { return true };
        if at.start <= s.start && s.start <= at.end {
            return inside;
        }
        if s.start < at.start && at.end <= s.end {
            // Only an opaque block encloses a point, and it reads throughout.
            return true;
        }
        let (mut a, mut b) = (s, at);
        while a.depth > b.depth {
            let Some(up) = self.up(a) else { return true };
            a = up;
        }
        while b.depth > a.depth {
            let Some(up) = self.up(b) else { return true };
            b = up;
        }
        while a.parent != b.parent {
            let (Some(ua), Some(ub)) = (self.up(a), self.up(b)) else { return true };
            (a, b) = (ua, ub);
        }
        let Some(common) = a.parent.and_then(|p| self.places.get(&p)) else { return true };
        let ordered_before = a.slot < b.slot && matches!(common.kind, Some(IrKind::Action));
        !ordered_before || self.repeats(*common)
    }

    fn up(&self, p: Place) -> Option<Place> {
        p.parent.and_then(|id| self.places.get(&id)).copied()
    }

    /// True when a loop or effect handler encloses `p`, so its statements run again.
    fn repeats(&self, mut p: Place) -> bool {
        loop {
            if matches!(p.kind, Some(IrKind::Loop | IrKind::While | IrKind::Handle)) {
                return true;
            }
            match self.up(p) {
                Some(up) => p = up,
                None => return false,
            }
        }
    }
}

/// Registers a block `let` takes, in allocation order.
const LET_POOL: [RegId; 4] = [abi::RCX, abi::RDX, abi::R8, abi::R9];

/// Where a match stages its payload when RDX is taken.
const PAYLOAD_SPARE: [RegId; 6] = [abi::R9, abi::RSI, abi::R8, abi::RCX, abi::R10, abi::R11];

/// Where a match stages a module stack-form scrutinee's address. RAX holds the discriminant.
/// Guards may clobber any of these: an arm after a guard reloads the address.
const SCRUTINEE_BASE: [RegId; 8] = [abi::RDI, abi::RSI, abi::R9, abi::R8, abi::RCX, abi::R10, abi::R11, abi::RDX];

impl EmitWalker {
    fn liveness(&mut self, arena: &IrArena) -> Option<&BindingLiveness> {
        let f = IrNodeId::new(self.state.current_function)?;
        if self.state.liveness.as_ref().and_then(BindingLiveness::function) != Some(f) {
            self.state.liveness = Some(BindingLiveness::of_function(f, arena));
        }
        self.state.liveness.as_ref()
    }

    /// Registers of bindings `read` reports live; every bound register outside a function.
    fn regs_read(&mut self, arena: &IrArena, read: impl Fn(&BindingLiveness, &str) -> bool) -> HashSet<RegId> {
        if self.liveness(arena).is_none() {
            return self.state.local_bindings.live_regs();
        }
        let live = self.state.liveness.as_ref().expect("built above");
        self.state.local_bindings.regs_where(|name| read(live, name))
    }

    /// The registers in `homes` whose bindings the call at `site` must keep. Inside an
    /// `unsafe` body every binding is kept: the hand-written asm after the call names registers.
    pub(crate) fn call_saves(&mut self, site: Option<IrNodeId>, homes: &[RegId], arena: &IrArena) -> Vec<RegId> {
        let live = match site {
            Some(app) if self.state.rsp_owner == RspOwner::Compiler => {
                self.regs_read(arena, |l, name| l.read_after(app, name))
            }
            _ => self.state.local_bindings.live_regs(),
        };
        homes.iter().copied().filter(|r| live.contains(r)).collect()
    }

    /// The register for the `let` at `at`, other than `avoid`; `None` when the pool is spent.
    /// The next pool register is kept unless a binding read from `at` on holds it (#1654).
    pub(crate) fn alloc_let_reg(&mut self, at: IrNodeId, avoid: Option<RegId>, arena: &IrArena) -> Option<RegId> {
        let next = self.state.scratch_count();
        if next >= LET_POOL.len() {
            return None;
        }
        let taken = self.regs_read(arena, |l, name| l.read_from(at, name));
        let bound = self.state.local_bindings.live_regs();
        let used = &self.state.scratch_assignment;
        let free = |r: &RegId| Some(*r) != avoid && !taken.contains(r);
        let rotated = || LET_POOL[next..].iter().chain(&LET_POOL[..next]);
        let reg = Some(&LET_POOL[next])
            .filter(|r| free(r) && !(used.contains(r) && bound.contains(r)))
            .or_else(|| rotated().find(|r| free(r) && !bound.contains(r) && !used.contains(r)))
            .or_else(|| rotated().find(|r| free(r)))
            .copied()?;
        self.state.assign_scratch(reg);
        Some(reg)
    }

    /// The register the match at `at` stages its scrutinee's payload in: RDX unless a binding
    /// read from the match on holds it (#1662), then `own` (the scrutinee's payload register),
    /// then a spare no binding holds; `None` when all are taken.
    pub(crate) fn payload_stage_reg(&mut self, at: IrNodeId, own: Option<RegId>, arena: &IrArena) -> Option<RegId> {
        if !self.regs_read(arena, |l, name| l.read_from(at, name)).contains(&abi::RDX) {
            return Some(abi::RDX);
        }
        if own.is_some() {
            return own;
        }
        let bound = self.state.local_bindings.live_regs();
        PAYLOAD_SPARE.into_iter().find(|r| !bound.contains(r))
    }

    /// The register the match at `at` holds its stack-form scrutinee's address in: one no
    /// binding read from the match on holds, other than `payload`; `None` when all are taken (#1665).
    pub(crate) fn scrutinee_base_reg(&mut self, at: IrNodeId, payload: RegId, arena: &IrArena) -> Option<RegId> {
        let taken = self.regs_read(arena, |l, name| l.read_from(at, name));
        SCRUTINEE_BASE.into_iter().find(|r| *r != payload && !taken.contains(r))
    }
}

#[cfg(test)]
mod tests {
    use paideia_as_diagnostics::{FileId, Span};

    use super::*;

    struct Ir(IrArena);

    impl Ir {
        fn node(&mut self, kind: IrKind, children: &[IrNodeId]) -> IrNodeId {
            let span = Span::new(FileId::new(1).unwrap(), 0, 1);
            self.0.alloc_with_children(kind, span, children.iter().copied())
        }

        fn var(&mut self, name: &str) -> IrNodeId {
            let id = self.node(IrKind::Var, &[]);
            self.0.binding_names_mut().insert(id, name.to_string());
            id
        }

        fn call(&mut self, callee: &str, args: &[IrNodeId]) -> IrNodeId {
            let mut children = vec![self.var(callee)];
            children.extend_from_slice(args);
            self.node(IrKind::App, &children)
        }
    }

    #[test]
    fn a_read_in_an_earlier_statement_is_dead_after_a_call() {
        let mut ir = Ir(IrArena::new());
        let a = ir.var("a");
        let call = ir.call("f", &[]);
        let b = ir.var("b");
        let body = ir.node(IrKind::Action, &[a, call, b]);
        let lambda = ir.node(IrKind::Lambda, &[body]);
        let live = BindingLiveness::of_function(lambda, &ir.0);
        assert!(!live.read_after(call, "a"));
        assert!(live.read_after(call, "b"));
        assert!(!live.read_after(call, "f"), "the callee is read before the call returns");
    }

    #[test]
    fn a_loop_keeps_earlier_reads_live() {
        let mut ir = Ir(IrArena::new());
        let a = ir.var("a");
        let call = ir.call("f", &[]);
        let body = ir.node(IrKind::Action, &[a, call]);
        let cond = ir.var("c");
        let looped = ir.node(IrKind::While, &[cond, body]);
        let outer = ir.node(IrKind::Action, &[looped]);
        let lambda = ir.node(IrKind::Lambda, &[outer]);
        let live = BindingLiveness::of_function(lambda, &ir.0);
        assert!(live.read_after(call, "a"));
        assert!(live.read_after(call, "c"));
    }

    #[test]
    fn an_enclosing_expression_keeps_its_other_operands_live() {
        let mut ir = Ir(IrArena::new());
        let a = ir.var("a");
        let inner = ir.call("g", &[]);
        let outer = ir.call("f", &[a, inner]);
        let lambda = ir.node(IrKind::Lambda, &[outer]);
        let live = BindingLiveness::of_function(lambda, &ir.0);
        assert!(live.read_after(inner, "a"));
        assert!(!live.read_after(outer, "a"));
    }

    #[test]
    fn a_let_reads_its_right_hand_side_but_not_its_name() {
        let mut ir = Ir(IrArena::new());
        let name = ir.var("s");
        let a = ir.var("a");
        let let_node = ir.node(IrKind::Let, &[name, a]);
        let body = ir.node(IrKind::Action, &[let_node]);
        let lambda = ir.node(IrKind::Lambda, &[body]);
        let live = BindingLiveness::of_function(lambda, &ir.0);
        assert!(live.read_from(let_node, "a"));
        assert!(!live.read_after(let_node, "a"));
        assert!(!live.read_from(let_node, "s"));
    }

    #[test]
    fn an_unsafe_block_reads_every_name() {
        let mut ir = Ir(IrArena::new());
        let call = ir.call("f", &[]);
        let asm = ir.node(IrKind::Unsafe, &[]);
        let body = ir.node(IrKind::Action, &[call, asm]);
        let lambda = ir.node(IrKind::Lambda, &[body]);
        let live = BindingLiveness::of_function(lambda, &ir.0);
        assert!(live.read_after(call, "anything"));
    }

    #[test]
    fn a_point_outside_the_function_keeps_everything() {
        let mut ir = Ir(IrArena::new());
        let lambda = ir.node(IrKind::Lambda, &[]);
        let elsewhere = ir.call("f", &[]);
        let live = BindingLiveness::of_function(lambda, &ir.0);
        assert!(live.read_after(elsewhere, "a"));
    }
}
