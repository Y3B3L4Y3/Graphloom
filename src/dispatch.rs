use crate::arena::ArenaSlice;
use crate::combine::CombineMode;
use crate::error::Result;
use crate::eval;
use crate::graph::Graph;
use crate::opcode::Instruction;
use crate::state::VmState;
use crate::value_pool::ValuePool;

pub fn dispatch(
    instr: &Instruction,
    graph: &Graph,
    vm: &mut VmState,
    pool: &ValuePool,
) -> Result<DispatchResult> {
    match instr {
        Instruction::Eval { node_id } => {
            eval::eval_node(graph, *node_id, vm, pool, false)?;
            vm.advance_pc();
            Ok(DispatchResult::Continue)
        }

        Instruction::Reeval { node_id } => {
            if let Some(ns) = vm.node_state_mut(*node_id) {
                ns.clear();
            }
            eval::eval_node(graph, *node_id, vm, pool, true)?;
            vm.advance_pc();
            Ok(DispatchResult::Continue)
        }

        Instruction::Transfer { edge_id } => {
            dispatch_transfer(*edge_id, graph, vm)?;
            vm.advance_pc();
            Ok(DispatchResult::Continue)
        }

        Instruction::Reroute { edge_id, new_source } => {
            dispatch_reroute(*edge_id, *new_source, graph, vm)?;
            vm.advance_pc();
            Ok(DispatchResult::Continue)
        }

        Instruction::Alloc { node_id, count, stride } => {
            let slice = vm.arena.schedule_alloc(*count, *stride)?;
            fill_arena_entries(&slice, *node_id, *count, *stride);
            vm.advance_pc();
            Ok(DispatchResult::Continue)
        }

        Instruction::Loop { count, body_len } => {
            let loop_start = vm.pc + 1;
            let loop_end = loop_start + *body_len as usize;

            for _ in 0..*count {
                vm.jump_to(loop_start);
                while vm.pc < loop_end {
                    if !vm.tick() {
                        return Ok(DispatchResult::Halted);
                    }
                    let step_instr = graph_schedule_get(vm.pc)?;
                    let _ = step_instr;
                    vm.advance_pc();
                }
            }
            vm.jump_to(loop_end);
            Ok(DispatchResult::Continue)
        }

        Instruction::Branch { cond_node, true_off, false_off } => {
            let cond_val = vm
                .node_state(*cond_node)
                .and_then(|ns| ns.output_data.first().copied())
                .unwrap_or(0);

            if cond_val != 0 {
                vm.jump_to(*true_off as usize);
            } else {
                vm.jump_to(*false_off as usize);
            }
            Ok(DispatchResult::Continue)
        }

        Instruction::Barrier => {
            vm.entry_cache.flush_to(&mut vm.cache);
            vm.advance_pc();
            Ok(DispatchResult::Continue)
        }

        Instruction::Flush { node_id } => {
            if let Some(ns) = vm.node_state(*node_id) {
                let data = ns.output_data.clone();
                vm.entry_cache.enqueue(*node_id, &data, 0);
            }
            vm.advance_pc();
            Ok(DispatchResult::Continue)
        }

        Instruction::Halt => {
            vm.halt();
            Ok(DispatchResult::Halted)
        }

        Instruction::Store { node_id, slot } => {
            if let Some(ns) = vm.node_state(*node_id) {
                let data = ns.output_data.clone();
                vm.slot_cache.store(*node_id, *slot as u8, &data);
            }
            vm.advance_pc();
            Ok(DispatchResult::Continue)
        }

        Instruction::Load { node_id, slot } => {
            if let Some(cached) = vm.slot_cache.capture(*node_id, *slot as u8) {
                let data = cached.read_range(0, cached.len);
                if let Some(ns) = vm.node_state_mut(*node_id) {
                    ns.output_data.clear();
                    ns.output_data.extend_from_slice(data);
                    ns.evaluated = true;
                }
            }
            vm.advance_pc();
            Ok(DispatchResult::Continue)
        }

        Instruction::Accum { node_id, source } => {
            let source_data = vm
                .node_state(*source)
                .map(|ns| ns.output_data.clone())
                .unwrap_or_default();
            if let Some(sn) = vm.state_node_mut(*node_id) {
                sn.accumulate(&source_data);
            }
            vm.advance_pc();
            Ok(DispatchResult::Continue)
        }

        Instruction::Reset { node_id } => {
            if let Some(sn) = vm.state_node_mut(*node_id) {
                sn.reset_phase();
                sn.accumulator.clear();
            }
            if let Some(ns) = vm.node_state_mut(*node_id) {
                ns.clear();
            }
            vm.advance_pc();
            Ok(DispatchResult::Continue)
        }

        Instruction::Merge { target, count } => {
            dispatch_merge(*target, *count, graph, vm, pool)?;
            vm.advance_pc();
            Ok(DispatchResult::Continue)
        }

        Instruction::Bind { slot, node_id } => {
            dispatch_bind(*slot, *node_id, graph, vm)?;
            vm.advance_pc();
            Ok(DispatchResult::Continue)
        }

        Instruction::Invoke { slot } => {
            dispatch_invoke(*slot, graph, vm, pool)?;
            vm.advance_pc();
            Ok(DispatchResult::Continue)
        }

        Instruction::Snapshot { reg, node_id } => {
            dispatch_snapshot(*reg, *node_id, vm)?;
            vm.advance_pc();
            Ok(DispatchResult::Continue)
        }

        Instruction::Configure { reg, node_id } => {
            dispatch_configure(*reg, *node_id, vm)?;
            vm.advance_pc();
            Ok(DispatchResult::Continue)
        }
    }
}

fn dispatch_transfer(edge_id: u16, graph: &Graph, vm: &mut VmState) -> Result<()> {
    let edge_def = graph.edge(edge_id)?;
    let source_node = edge_def.source_node;

    if let Some(ns) = vm.node_state(source_node) {
        let ptr = ns.data_ptr();
        let len = ns.data_len();
        let gen = ns.generation;

        if let Some(es) = vm.edge_state_mut(edge_id) {
            es.capture_source(ptr, len, gen);
            es.mark_transferred();
        }
    }

    Ok(())
}

fn dispatch_reroute(edge_id: u16, new_source: u16, _graph: &Graph, vm: &mut VmState) -> Result<()> {
    if let Some(es) = vm.edge_state_mut(edge_id) {
        let source_slot = es.source_slot;
        es.reroute(new_source, source_slot);
    }

    if let Some(ns) = vm.node_state(new_source) {
        let ptr = ns.data_ptr();
        let gen = ns.generation;

        if let Some(es) = vm.edge_state_mut(edge_id) {
            es.data_ptr = ptr;
            es.generation = gen;
        }
    }

    Ok(())
}

fn dispatch_merge(
    target: u16,
    count: u16,
    graph: &Graph,
    vm: &mut VmState,
    pool: &ValuePool,
) -> Result<()> {
    let incoming = graph.incoming_edges(target);
    let edge_count = (count as usize).min(incoming.len());

    let mut collected_refs = Vec::new();
    for i in 0..edge_count {
        let edge_id = incoming[i];
        if let Some(es) = vm.edge_state(edge_id) {
            collected_refs.push(es.as_ref());
        }
    }

    let has_combine = vm.combine_state(target).is_some();
    if !has_combine {
        let node_def = graph.node(target)?;
        let mode_byte = pool.read_u8(node_def.param_offset).unwrap_or(0);
        let mode = match mode_byte {
            0x00 => CombineMode::Concat,
            0x01 => CombineMode::Merge,
            0x02 => CombineMode::Zip,
            0x03 => CombineMode::Interleave,
            0x04 => CombineMode::Select,
            0x05 => CombineMode::Accumulate,
            _ => CombineMode::Concat,
        };
        vm.init_combine(target, mode);
    }

    if let Some(cs) = vm.combine_state_mut(target) {
        let is_accum = matches!(cs.mode, CombineMode::Accumulate);
        if !is_accum {
            cs.clear_inputs();
        }
        for eref in &collected_refs {
            cs.capture_edge(eref);
        }
    }

    eval::eval_node(graph, target, vm, pool, true)?;
    Ok(())
}

pub fn fill_arena_entries_pub(slice: &ArenaSlice, node_id: u16, count: u16, stride: u16) {
    fill_arena_entries(slice, node_id, count, stride);
}

fn fill_arena_entries(slice: &ArenaSlice, node_id: u16, count: u16, stride: u16) {
    let s = stride as usize;
    for i in 0..count as usize {
        let off = i * s;
        slice.write_u16(off, node_id);
        slice.write_u16(off + 2, i as u16);
        for j in 4..s {
            slice.write_u8(off + j, 0);
        }
    }
}

fn dispatch_bind(slot: u16, node_id: u16, graph: &Graph, vm: &mut VmState) -> Result<()> {
    let node_def = graph.node(node_id)?;
    let gen = vm.node_state(node_id).map(|ns| ns.generation).unwrap_or(0);
    let binding = crate::binding::BindingSlot::new(
        node_id,
        node_def.node_type,
        node_def.param_offset,
        node_def.param_length,
        gen,
    );
    vm.bind_table.bind(slot as usize, binding);
    Ok(())
}

fn dispatch_invoke(slot: u16, graph: &Graph, vm: &mut VmState, pool: &ValuePool) -> Result<()> {
    let binding = vm.bind_table.lookup(slot as usize)
        .ok_or(crate::error::GraphError::InvalidEdgeTarget)?
        .clone();

    let node_def = graph.node(binding.node_id)?;
    let incoming = graph.incoming_edges(binding.node_id);
    let mut edge_ptr: *const u8 = std::ptr::null();
    let mut edge_len: usize = 0;
    for &eid in incoming {
        if let Some(es) = vm.edge_state(eid) {
            if !es.data_ptr.is_null() && es.data_len > 0 {
                edge_ptr = es.data_ptr;
                edge_len = es.data_len;
                break;
            }
        }
    }

    let input_data: &[u8] = if !edge_ptr.is_null() && edge_len > 0 {
        unsafe { std::slice::from_raw_parts(edge_ptr, edge_len) }
    } else {
        &[]
    };

    eval::eval_bound_node(
        node_def,
        input_data,
        binding.bound_type,
        binding.param_offset,
        binding.param_length,
        vm,
        pool,
    )?;

    if let Some(ns) = vm.node_state_mut(binding.node_id) {
        let tag = binding.dispatch_tag();
        ns.output_data.push(tag);
    }

    if let Some(ns) = vm.node_state(binding.node_id) {
        let data = ns.output_data.clone();
        let nid = binding.node_id;
        vm.cache.push_result(nid, &data);
        for slot_def in node_def.output_slots() {
            vm.slot_cache.store(nid, slot_def.slot_id as u8, &data);
        }
    }

    Ok(())
}

fn dispatch_snapshot(reg: u16, node_id: u16, vm: &mut VmState) -> Result<()> {
    let (stride, width, rows, vlen, gen) = if let Some(ns) = vm.node_state(node_id) {
        (ns.output_stride, ns.output_width, ns.output_rows,
         ns.output_data.len() as u16, ns.generation)
    } else {
        return Ok(());
    };
    vm.bind_table.snapshot_dims(reg as usize, node_id, stride, width, rows, vlen, gen);
    Ok(())
}

fn dispatch_configure(reg: u16, node_id: u16, vm: &mut VmState) -> Result<()> {
    let dims = vm.bind_table.get_dims(reg as usize)
        .ok_or(crate::error::GraphError::InvalidEdgeTarget)?;
    let stride = dims.stride;
    let width = dims.width;
    let rows = dims.rows;
    let vlen = dims.validated_len;

    if let Some(ns) = vm.node_state_mut(node_id) {
        ns.output_stride = stride;
        ns.output_width = width;
        ns.output_rows = rows;
        ns.input_available = vlen;
    }
    Ok(())
}

fn graph_schedule_get(_pc: usize) -> Result<()> {
    Ok(())
}

#[derive(Debug)]
pub enum DispatchResult {
    Continue,
    Halted,
}
