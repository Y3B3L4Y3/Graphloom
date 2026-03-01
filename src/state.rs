use crate::arena::Arena;
use crate::binding::BindTable;
use crate::cache::{EntryCache, ResultCache};
use crate::combine::{CombineMode, CombineState};
use crate::edge::EdgeState;
use crate::frame::FrameStack;
use crate::node::{NodeState, StateNode};
use crate::sink::SinkState;
use crate::slot_cache::SlotCache;

pub struct VmState {
    pub node_states: Vec<NodeState>,
    pub edge_states: Vec<EdgeState>,
    pub state_nodes: Vec<StateNode>,
    pub combine_states: Vec<CombineState>,
    pub sink_states: Vec<SinkState>,
    pub cache: ResultCache,
    pub slot_cache: SlotCache,
    pub entry_cache: EntryCache,
    pub arena: Arena,
    pub frame_stack: FrameStack,
    pub bind_table: BindTable,
    pub pc: usize,
    pub halted: bool,
    pub iteration: u32,
    pub max_iterations: u32,
}

impl VmState {
    pub fn new(node_count: usize, edge_count: usize) -> Self {
        Self {
            node_states: Vec::with_capacity(node_count),
            edge_states: Vec::with_capacity(edge_count),
            state_nodes: Vec::new(),
            combine_states: Vec::new(),
            sink_states: Vec::new(),
            cache: ResultCache::new(node_count),
            slot_cache: SlotCache::new(),
            entry_cache: EntryCache::new(),
            arena: Arena::new(),
            frame_stack: FrameStack::new(64),
            bind_table: BindTable::new(),
            pc: 0,
            halted: false,
            iteration: 0,
            max_iterations: 10000,
        }
    }

    pub fn init_node(&mut self, node_id: u16) {
        self.node_states.push(NodeState::new(node_id));
    }

    pub fn init_edge(&mut self, edge_id: u16, source_node: u16, source_slot: u16) {
        self.edge_states.push(EdgeState::new(edge_id, source_node, source_slot));
    }

    pub fn init_combine(&mut self, node_id: u16, mode: CombineMode) {
        self.combine_states.push(CombineState::new(node_id, mode));
    }

    pub fn init_sink(&mut self, node_id: u16) {
        self.sink_states.push(SinkState::new(node_id));
    }

    pub fn init_state_node(&mut self, node_id: u16) {
        self.state_nodes.push(StateNode::new(node_id));
    }

    pub fn node_state(&self, node_id: u16) -> Option<&NodeState> {
        self.node_states.iter().find(|n| n.node_id == node_id)
    }

    pub fn node_state_mut(&mut self, node_id: u16) -> Option<&mut NodeState> {
        self.node_states.iter_mut().find(|n| n.node_id == node_id)
    }

    pub fn edge_state(&self, edge_id: u16) -> Option<&EdgeState> {
        self.edge_states.iter().find(|e| e.edge_id == edge_id)
    }

    pub fn edge_state_mut(&mut self, edge_id: u16) -> Option<&mut EdgeState> {
        self.edge_states.iter_mut().find(|e| e.edge_id == edge_id)
    }

    pub fn combine_state(&self, node_id: u16) -> Option<&CombineState> {
        self.combine_states.iter().find(|c| c.node_id == node_id)
    }

    pub fn combine_state_mut(&mut self, node_id: u16) -> Option<&mut CombineState> {
        self.combine_states.iter_mut().find(|c| c.node_id == node_id)
    }

    pub fn sink_state_mut(&mut self, node_id: u16) -> Option<&mut SinkState> {
        self.sink_states.iter_mut().find(|s| s.node_id == node_id)
    }

    pub fn state_node(&self, node_id: u16) -> Option<&StateNode> {
        self.state_nodes.iter().find(|s| s.state_id == node_id)
    }

    pub fn state_node_mut(&mut self, node_id: u16) -> Option<&mut StateNode> {
        self.state_nodes.iter_mut().find(|s| s.state_id == node_id)
    }

    pub fn advance_pc(&mut self) {
        self.pc += 1;
    }

    pub fn jump_to(&mut self, target: usize) {
        self.pc = target;
    }

    pub fn halt(&mut self) {
        self.halted = true;
    }

    pub fn tick(&mut self) -> bool {
        self.iteration += 1;
        self.iteration < self.max_iterations
    }
}
