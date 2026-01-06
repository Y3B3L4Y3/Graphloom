use crate::combine::CombineMode;
use crate::decode::DecodedGraph;
use crate::dispatch::{self, DispatchResult};
use crate::error::{GraphError, Result};
use crate::format;
use crate::output::ExecutionResult;
use crate::pipeline::Pipeline;
use crate::state::VmState;
use crate::topology;

pub struct Vm {
    pub state: VmState,
    pub pipeline: Pipeline,
}

impl Vm {
    pub fn new(decoded: &DecodedGraph) -> Result<Self> {
        let graph = &decoded.graph;
        let node_count = graph.node_count();
        let edge_count = graph.edge_count();

        let mut state = VmState::new(node_count, edge_count);

        for node in &graph.nodes {
            state.init_node(node.id);

            match node.node_type {
                format::NODE_COMBINE => {
                    let mode_byte = decoded
                        .value_pool
                        .read_u8(node.param_offset)
                        .unwrap_or(0);
                    let mode = match mode_byte {
                        0x00 => CombineMode::Concat,
                        0x01 => CombineMode::Merge,
                        0x02 => CombineMode::Zip,
                        0x03 => CombineMode::Interleave,
                        0x04 => CombineMode::Select,
                        0x05 => CombineMode::Accumulate,
                        _ => CombineMode::Concat,
                    };
                    state.init_combine(node.id, mode);
                }
                format::NODE_SINK => {
                    state.init_sink(node.id);
                }
                format::NODE_STATE => {
                    state.init_state_node(node.id);
                }
                _ => {}
            }
        }

        for edge in &graph.edges {
            state.init_edge(edge.edge_id, edge.source_node, edge.source_slot);
        }

        let mut pipeline = Pipeline::new();
        pipeline.build_stages(graph, &state);

        Ok(Self { state, pipeline })
    }

    pub fn execute(&mut self, decoded: &DecodedGraph) -> Result<ExecutionResult> {
        let graph = &decoded.graph;
        let pool = &decoded.value_pool;
        let schedule = &decoded.schedule;

        if schedule.is_empty() {
            return self.execute_topological(decoded);
        }

        self.state.pc = 0;
        self.state.halted = false;
        self.state.iteration = 0;

        while !self.state.halted && self.state.pc < schedule.len() {
            if !self.state.tick() {
                break;
            }

            let instr = schedule
                .get(self.state.pc)
                .ok_or(GraphError::ScheduleOverflow)?
                .clone();

            match dispatch::dispatch(&instr, graph, &mut self.state, pool)? {
                DispatchResult::Halted => break,
                DispatchResult::Continue => {}
            }
        }

        Ok(ExecutionResult::collect(
            &self.state,
            graph.node_count(),
            graph.edge_count(),
        ))
    }

    fn execute_topological(&mut self, decoded: &DecodedGraph) -> Result<ExecutionResult> {
        let graph = &decoded.graph;
        let pool = &decoded.value_pool;

        let order = topology::topological_sort(graph)?;

        for &node_id in &order {
            if !self.state.tick() {
                break;
            }

            let incoming = graph.incoming_edges(node_id);
            for &edge_id in incoming {
                if let Some(edge_def) = graph.edges.iter().find(|e| e.edge_id == edge_id) {
                    let source = edge_def.source_node;
                    if let Some(ns) = self.state.node_state(source) {
                        let ptr = ns.data_ptr();
                        let len = ns.data_len();
                        let gen = ns.generation;

                        if let Some(es) = self.state.edge_state_mut(edge_id) {
                            es.capture_source(ptr, len, gen);
                            es.mark_transferred();
                        }
                    }
                }
            }

            crate::eval::eval_node(graph, node_id, &mut self.state, pool, false)?;
        }

        Ok(ExecutionResult::collect(
            &self.state,
            graph.node_count(),
            graph.edge_count(),
        ))
    }

    pub fn reset(&mut self) {
        self.state.pc = 0;
        self.state.halted = false;
        self.state.iteration = 0;
        self.state.cache.clear_all();
        self.state.slot_cache.clear();
        self.state.arena.reset();
        self.pipeline.reset();

        for ns in &mut self.state.node_states {
            ns.clear();
        }
    }
}
