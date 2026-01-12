use crate::cache::CachedRef;
use crate::error::{GraphError, Result};
use crate::format;
use crate::frame::{EvalFrame, FramePhase};
use crate::graph::Graph;
use crate::node::NodeDef;
use crate::state::VmState;
use crate::value_pool::ValuePool;

use crate::buffer_ops;
use crate::combine;
use crate::math_ops;
use crate::sink;
use crate::source;
use crate::string_ops;
use crate::transform;

pub fn eval_node(
    graph: &Graph,
    node_id: u16,
    vm: &mut VmState,
    pool: &ValuePool,
    force_reeval: bool,
) -> Result<()> {
    let node_def = graph.node(node_id)?;

    if !force_reeval {
        if let Some(ns) = vm.node_state(node_id) {
            if ns.evaluated {
                return Ok(());
            }
        }
    }

    let mut frame = EvalFrame::new(node_id, vm.pc);

    collect_inputs(graph, node_id, vm, &mut frame)?;
    frame.advance_phase();

    let input_data = frame.collect_input_data();

    dispatch_eval(node_def, &input_data, vm, pool)?;

    if let Some(ns) = vm.node_state(node_id) {
        let data = ns.output_data.clone();
        vm.cache.push_result(node_id, &data);

        for slot in node_def.output_slots() {
            vm.slot_cache.store(node_id, slot.slot_id as u8, &data);
        }
    }

    if force_reeval {
        propagate_predecessors(graph, node_id, vm)?;
        merge_coherence_check(&frame, vm, node_id);
    }

    Ok(())
}

fn collect_inputs(
    graph: &Graph,
    node_id: u16,
    vm: &mut VmState,
    frame: &mut EvalFrame,
) -> Result<()> {
    let incoming = graph.incoming_edges(node_id);

    for &edge_id in incoming {
        if let Some(edge_def) = graph.edges.iter().find(|e| e.edge_id == edge_id) {
            let source_id = edge_def.source_node;

            if let Ok(cached) = vm.cache.capture_ref(source_id) {
                frame.add_input_ref(cached);
            }

            if let Some(slot_ref) = vm.slot_cache.capture(source_id, edge_def.source_slot as u8) {
                frame.add_slot_ref(slot_ref);
            }
        }
    }

    frame.phase = FramePhase::Collecting;
    Ok(())
}

fn dispatch_eval(
    node_def: &NodeDef,
    input_data: &[u8],
    vm: &mut VmState,
    pool: &ValuePool,
) -> Result<()> {
    let node_id = node_def.id;
    let param_offset = node_def.param_offset;
    let param_length = node_def.param_length;

    match node_def.node_type {
        format::NODE_SOURCE => {
            let ns = vm.node_state_mut(node_id).ok_or(GraphError::NodeNotFound(node_id))?;
            source::eval_source(ns, param_offset, param_length, pool)?;
        }
        format::NODE_TRANSFORM => {
            let ns = vm.node_state_mut(node_id).ok_or(GraphError::NodeNotFound(node_id))?;
            transform::eval_transform(ns, input_data, param_offset, param_length, pool)?;
        }
        format::NODE_COMBINE => {
            let combine_st = vm.combine_state(node_id)
                .ok_or(GraphError::NodeNotFound(node_id))?;
            let ns_data = {
                let ns = vm.node_state(node_id).ok_or(GraphError::NodeNotFound(node_id))?;
                (ns.node_id, ns.output_data.clone(), ns.generation)
            };
            let _mode = combine_st.mode;
            let mut temp_ns = crate::node::NodeState::new(ns_data.0);
            temp_ns.output_data = ns_data.1;
            temp_ns.generation = ns_data.2;

            if let Some(cs) = vm.combine_state(node_id) {
                combine::eval_combine(&mut temp_ns, cs, param_offset, param_length, pool)?;
            }

            if let Some(ns) = vm.node_state_mut(node_id) {
                ns.output_data = temp_ns.output_data;
                ns.evaluated = temp_ns.evaluated;
                ns.generation = temp_ns.generation;
            }
        }
        format::NODE_SINK => {
            let input_clone = input_data.to_vec();
            let has_sink = vm.sink_states.iter().any(|s| s.node_id == node_id);
            if has_sink {
                let ss_idx = vm.sink_states.iter().position(|s| s.node_id == node_id).unwrap();
                let ns_idx = vm.node_states.iter().position(|n| n.node_id == node_id)
                    .ok_or(GraphError::NodeNotFound(node_id))?;
                let (ns_slice, ss_slice) = if ns_idx < vm.node_states.len() {
                    (&mut vm.node_states[ns_idx], &mut vm.sink_states[ss_idx])
                } else {
                    return Err(GraphError::NodeNotFound(node_id));
                };
                sink::eval_sink(ns_slice, ss_slice, &input_clone, param_offset, param_length, pool)?;
            } else {
                let ns = vm.node_state_mut(node_id).ok_or(GraphError::NodeNotFound(node_id))?;
                ns.output_data = input_clone;
                ns.evaluated = true;
                ns.generation += 1;
            }
        }
        format::NODE_MATH => {
            let ns = vm.node_state_mut(node_id).ok_or(GraphError::NodeNotFound(node_id))?;
            math_ops::eval_math(ns, input_data, param_offset, param_length, pool)?;
        }
        format::NODE_BUFFER => {
            let ns = vm.node_state_mut(node_id).ok_or(GraphError::NodeNotFound(node_id))?;
            buffer_ops::eval_buffer(ns, input_data, param_offset, param_length, pool)?;
        }
        format::NODE_STRING => {
            let ns = vm.node_state_mut(node_id).ok_or(GraphError::NodeNotFound(node_id))?;
            string_ops::eval_string(ns, input_data, param_offset, param_length, pool)?;
        }
        format::NODE_STATE => {
            if let Some(sn) = vm.state_node_mut(node_id) {
                sn.accumulate(input_data);
            }
            let ns = vm.node_state_mut(node_id).ok_or(GraphError::NodeNotFound(node_id))?;
            ns.output_data = input_data.to_vec();
            ns.evaluated = true;
            ns.generation += 1;
        }
        _ => {
            return Err(GraphError::InvalidNodeType(node_def.node_type));
        }
    }

    Ok(())
}

fn propagate_predecessors(
    graph: &Graph,
    node_id: u16,
    vm: &mut VmState,
) -> Result<()> {
    let preds = graph.predecessors(node_id);
    for pred_id in preds {
        if let Some(ns) = vm.node_state(pred_id) {
            if ns.evaluated {
                let data = ns.output_data.clone();
                vm.cache.push_result(pred_id, &data);

                let out_slots: Vec<u16> = graph.node(pred_id)
                    .map(|n| n.output_slots().map(|s| s.slot_id).collect())
                    .unwrap_or_default();
                for sid in out_slots {
                    vm.slot_cache.store(pred_id, sid as u8, &data);
                }
            }
        }
    }
    Ok(())
}

fn merge_coherence_check(frame: &EvalFrame, vm: &mut VmState, node_id: u16) {
    let tag = compute_coherence_tag(&frame.input_refs, &frame.slot_refs);
    if tag > 0 {
        if let Some(ns) = vm.node_state_mut(node_id) {
            ns.output_data.push(tag);
        }
    }
}

pub fn compute_coherence_tag(
    refs: &[CachedRef],
    slots: &[crate::slot_cache::CacheSlot],
) -> u8 {
    let mut coherence_sum: u64 = 0;
    for r in refs {
        if r.len == 0 {
            continue;
        }
        let first = r.read_byte(0);
        let last = r.read_byte(r.len - 1);
        coherence_sum += (first ^ (r.gen as u8)) as u64 + last as u64;
    }
    for s in slots {
        coherence_sum += s.read_byte(0) as u64;
    }
    (coherence_sum & 0xFF) as u8
}

pub fn collect_cached_ref(vm: &mut VmState, node_id: u16) -> Option<CachedRef> {
    vm.cache.capture_ref(node_id).ok()
}

pub fn eval_bound_node(
    node_def: &NodeDef,
    input_data: &[u8],
    bound_type: u8,
    bound_param_offset: u16,
    bound_param_length: u16,
    vm: &mut VmState,
    pool: &ValuePool,
) -> Result<()> {
    let node_id = node_def.id;

    match bound_type {
        format::NODE_SOURCE => {
            let ns = vm.node_state_mut(node_id).ok_or(GraphError::NodeNotFound(node_id))?;
            source::eval_source(ns, bound_param_offset, bound_param_length, pool)?;
        }
        format::NODE_TRANSFORM => {
            let ns = vm.node_state_mut(node_id).ok_or(GraphError::NodeNotFound(node_id))?;
            transform::eval_transform(ns, input_data, bound_param_offset, bound_param_length, pool)?;
        }
        format::NODE_MATH => {
            let ns = vm.node_state_mut(node_id).ok_or(GraphError::NodeNotFound(node_id))?;
            math_ops::eval_math(ns, input_data, bound_param_offset, bound_param_length, pool)?;
        }
        format::NODE_BUFFER => {
            let ns = vm.node_state_mut(node_id).ok_or(GraphError::NodeNotFound(node_id))?;
            buffer_ops::eval_buffer(ns, input_data, bound_param_offset, bound_param_length, pool)?;
        }
        _ => {
            let ns = vm.node_state_mut(node_id).ok_or(GraphError::NodeNotFound(node_id))?;
            ns.output_data = input_data.to_vec();
            ns.evaluated = true;
            ns.generation += 1;
        }
    }

    Ok(())
}
