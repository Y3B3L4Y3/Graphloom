use crate::edge::EdgeRef;
use crate::error::{GraphError, Result};
use crate::graph::Graph;
use crate::state::VmState;

pub struct PipelineStage {
    pub stage_id: u16,
    pub node_ids: Vec<u16>,
    pub edge_refs: Vec<EdgeRef>,
    pub completed: bool,
}

pub struct Pipeline {
    stages: Vec<PipelineStage>,
    current_stage: usize,
}

impl Pipeline {
    pub fn new() -> Self {
        Self {
            stages: Vec::new(),
            current_stage: 0,
        }
    }

    pub fn build_stages(&mut self, graph: &Graph, _vm: &VmState) {
        let mut level_map: Vec<(u16, u32)> = Vec::new();

        for node in &graph.nodes {
            let level = graph
                .incoming_edges(node.id)
                .len() as u32;
            level_map.push((node.id, level));
        }

        level_map.sort_by_key(|&(_, l)| l);

        let mut current_level = 0u32;
        let mut stage_nodes = Vec::new();

        for &(nid, level) in &level_map {
            if level != current_level && !stage_nodes.is_empty() {
                self.stages.push(PipelineStage {
                    stage_id: self.stages.len() as u16,
                    node_ids: std::mem::take(&mut stage_nodes),
                    edge_refs: Vec::new(),
                    completed: false,
                });
                current_level = level;
            }
            stage_nodes.push(nid);
        }

        if !stage_nodes.is_empty() {
            self.stages.push(PipelineStage {
                stage_id: self.stages.len() as u16,
                node_ids: stage_nodes,
                edge_refs: Vec::new(),
                completed: false,
            });
        }
    }

    pub fn capture_stage_edges(&mut self, stage_idx: usize, graph: &Graph, vm: &VmState) {
        if stage_idx >= self.stages.len() {
            return;
        }

        let stage = &mut self.stages[stage_idx];
        stage.edge_refs.clear();

        for &node_id in &stage.node_ids {
            for &edge_id in graph.incoming_edges(node_id) {
                if let Some(es) = vm.edge_state(edge_id) {
                    stage.edge_refs.push(es.as_ref());
                }
            }
        }
    }

    pub fn transfer_stage_data(&self, stage_idx: usize) -> Result<Vec<Vec<u8>>> {
        if stage_idx >= self.stages.len() {
            return Err(GraphError::ScheduleOverflow);
        }

        let stage = &self.stages[stage_idx];
        let mut results = Vec::new();

        for edge_ref in &stage.edge_refs {
            if edge_ref.is_valid() && edge_ref.len > 0 {
                let data = edge_ref.read_slice(0, edge_ref.len);
                results.push(data.to_vec());
            }
        }

        Ok(results)
    }

    pub fn complete_stage(&mut self, stage_idx: usize) {
        if let Some(stage) = self.stages.get_mut(stage_idx) {
            stage.completed = true;
            self.current_stage = stage_idx + 1;
        }
    }

    pub fn current_stage(&self) -> usize {
        self.current_stage
    }

    pub fn stage_count(&self) -> usize {
        self.stages.len()
    }

    pub fn is_complete(&self) -> bool {
        self.current_stage >= self.stages.len()
    }

    pub fn stage_node_count(&self, stage_idx: usize) -> usize {
        self.stages
            .get(stage_idx)
            .map(|s| s.node_ids.len())
            .unwrap_or(0)
    }

    pub fn reset(&mut self) {
        self.current_stage = 0;
        for stage in &mut self.stages {
            stage.completed = false;
            stage.edge_refs.clear();
        }
    }

    pub fn stage_edge_count(&self, stage_idx: usize) -> usize {
        self.stages
            .get(stage_idx)
            .map(|s| s.edge_refs.len())
            .unwrap_or(0)
    }
}
