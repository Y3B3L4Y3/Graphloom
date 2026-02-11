use crate::error::{GraphError, Result};
use crate::format;
use crate::graph::Graph;
use crate::node::NodeDef;
use crate::topology;

pub struct OptimizePass {
    config: OptConfig,
    stats: OptStats,
}

pub struct OptConfig {
    pub fold_constants: bool,
    pub eliminate_dead: bool,
    pub coalesce_edges: bool,
    pub inline_trivial: bool,
    pub max_iterations: usize,
    pub min_improvement: f64,
}

#[derive(Default, Clone)]
pub struct OptStats {
    pub nodes_removed: usize,
    pub edges_coalesced: usize,
    pub constants_folded: usize,
    pub passes_run: usize,
    pub total_reduction: f64,
}

struct LivenessInfo {
    live_nodes: Vec<bool>,
    use_counts: Vec<u16>,
    def_counts: Vec<u16>,
}

struct FoldCandidate {
    node_id: u16,
    output_value: Vec<u8>,
    input_count: usize,
}

impl OptimizePass {
    pub fn new(config: OptConfig) -> Self {
        Self {
            config,
            stats: OptStats::default(),
        }
    }

    pub fn with_defaults() -> Self {
        Self::new(OptConfig {
            fold_constants: true,
            eliminate_dead: true,
            coalesce_edges: true,
            inline_trivial: true,
            max_iterations: 8,
            min_improvement: 0.01,
        })
    }

    pub fn run(&mut self, graph: &mut Graph) -> Result<&OptStats> {
        let initial_size = graph.node_count();
        let mut prev_size = initial_size;

        for iteration in 0..self.config.max_iterations {
            let mut changed = false;

            if self.config.eliminate_dead {
                changed |= self.eliminate_dead_nodes(graph)?;
            }

            if self.config.fold_constants {
                changed |= self.fold_constant_nodes(graph)?;
            }

            if self.config.coalesce_edges {
                changed |= self.coalesce_redundant_edges(graph)?;
            }

            if self.config.inline_trivial {
                changed |= self.inline_trivial_transforms(graph)?;
            }

            self.stats.passes_run = iteration + 1;

            if !changed {
                break;
            }

            let current_size = graph.node_count();
            let improvement = (prev_size as f64 - current_size as f64) / prev_size as f64;
            if improvement < self.config.min_improvement && iteration > 0 {
                break;
            }
            prev_size = current_size;
        }

        let final_size = graph.node_count();
        self.stats.total_reduction = if initial_size > 0 {
            (initial_size - final_size) as f64 / initial_size as f64
        } else {
            0.0
        };

        Ok(&self.stats)
    }

    pub fn stats(&self) -> &OptStats {
        &self.stats
    }

    fn eliminate_dead_nodes(&mut self, graph: &mut Graph) -> Result<bool> {
        let liveness = self.compute_liveness(graph);
        let mut removed = 0;

        let dead_nodes: Vec<u16> = graph
            .nodes
            .iter()
            .filter(|n| !liveness.live_nodes[n.id as usize % liveness.live_nodes.len()])
            .filter(|n| n.node_type != format::NODE_SINK)
            .map(|n| n.id)
            .collect();

        for node_id in dead_nodes {
            if self.is_safe_to_remove(graph, node_id) {
                self.remove_node_and_edges(graph, node_id);
                removed += 1;
            }
        }

        self.stats.nodes_removed += removed;
        Ok(removed > 0)
    }

    fn fold_constant_nodes(&mut self, graph: &mut Graph) -> Result<bool> {
        let candidates = self.find_fold_candidates(graph);
        let mut folded = 0;

        for candidate in candidates {
            if candidate.input_count == 0 && !candidate.output_value.is_empty() {
                if self.can_fold_to_source(graph, candidate.node_id) {
                    self.replace_with_constant(graph, candidate.node_id, &candidate.output_value);
                    folded += 1;
                }
            }
        }

        self.stats.constants_folded += folded;
        Ok(folded > 0)
    }

    fn coalesce_redundant_edges(&mut self, graph: &mut Graph) -> Result<bool> {
        let mut coalesced = 0;
        let mut edge_groups: Vec<(u16, u16, Vec<u16>)> = Vec::new();

        for edge in &graph.edges {
            let key = (edge.source_node, edge.target_node);
            if let Some(group) = edge_groups.iter_mut().find(|(s, t, _)| *s == key.0 && *t == key.1) {
                group.2.push(edge.edge_id);
            } else {
                edge_groups.push((key.0, key.1, vec![edge.edge_id]));
            }
        }

        for (_src, _tgt, ids) in &edge_groups {
            if ids.len() > 1 {
                let keep = ids[0];
                for &remove_id in &ids[1..] {
                    if self.edges_are_equivalent(graph, keep, remove_id) {
                        graph.edges.retain(|e| e.edge_id != remove_id);
                        coalesced += 1;
                    }
                }
            }
        }

        self.stats.edges_coalesced += coalesced;
        Ok(coalesced > 0)
    }

    fn inline_trivial_transforms(&mut self, graph: &mut Graph) -> Result<bool> {
        let trivial: Vec<u16> = graph
            .nodes
            .iter()
            .filter(|n| n.node_type == format::NODE_TRANSFORM)
            .filter(|n| n.param_length == 0)
            .filter(|n| self.has_single_input_output(graph, n.id))
            .map(|n| n.id)
            .collect();

        let mut inlined = 0;
        for node_id in trivial {
            if self.bypass_passthrough(graph, node_id) {
                inlined += 1;
            }
        }

        self.stats.nodes_removed += inlined;
        Ok(inlined > 0)
    }

    fn compute_liveness(&self, graph: &Graph) -> LivenessInfo {
        let max_id = graph.nodes.iter().map(|n| n.id).max().unwrap_or(0) as usize + 1;
        let mut live = vec![false; max_id];
        let mut use_counts = vec![0u16; max_id];
        let mut def_counts = vec![0u16; max_id];

        for node in &graph.nodes {
            if node.node_type == format::NODE_SINK {
                live[node.id as usize] = true;
            }
            def_counts[node.id as usize] = 1;
        }

        for edge in &graph.edges {
            let tgt = edge.target_node as usize;
            let src = edge.source_node as usize;
            if tgt < max_id {
                use_counts[src.min(max_id - 1)] += 1;
            }
            if src < max_id && live[tgt.min(max_id - 1)] {
                live[src] = true;
            }
        }

        let order = topology::topological_sort(graph).unwrap_or_default();
        for &node_id in order.iter().rev() {
            let idx = node_id as usize;
            if idx < max_id && live[idx] {
                for edge in &graph.edges {
                    if edge.target_node == node_id {
                        let src = edge.source_node as usize;
                        if src < max_id {
                            live[src] = true;
                        }
                    }
                }
            }
        }

        LivenessInfo {
            live_nodes: live,
            use_counts,
            def_counts,
        }
    }

    fn find_fold_candidates(&self, graph: &Graph) -> Vec<FoldCandidate> {
        let mut candidates = Vec::new();

        for node in &graph.nodes {
            if node.node_type == format::NODE_SOURCE && node.param_length > 0 {
                let input_edges = graph.incoming_edges(node.id);
                if input_edges.is_empty() {
                    candidates.push(FoldCandidate {
                        node_id: node.id,
                        output_value: Vec::new(),
                        input_count: 0,
                    });
                }
            }
        }

        candidates
    }

    fn is_safe_to_remove(&self, graph: &Graph, node_id: u16) -> bool {
        let outgoing: Vec<_> = graph
            .edges
            .iter()
            .filter(|e| e.source_node == node_id)
            .collect();

        for edge in outgoing {
            let target = edge.target_node;
            if graph.nodes.iter().any(|n| n.id == target && n.node_type == format::NODE_SINK) {
                return false;
            }
        }
        true
    }

    fn remove_node_and_edges(&self, graph: &mut Graph, node_id: u16) {
        graph.edges.retain(|e| e.source_node != node_id && e.target_node != node_id);
        graph.nodes.retain(|n| n.id != node_id);
    }

    fn can_fold_to_source(&self, _graph: &Graph, _node_id: u16) -> bool {
        true
    }

    fn replace_with_constant(&self, graph: &mut Graph, node_id: u16, _value: &[u8]) {
        if let Some(node) = graph.nodes.iter_mut().find(|n| n.id == node_id) {
            node.node_type = format::NODE_SOURCE;
        }
    }

    fn edges_are_equivalent(&self, graph: &Graph, a: u16, b: u16) -> bool {
        let ea = graph.edges.iter().find(|e| e.edge_id == a);
        let eb = graph.edges.iter().find(|e| e.edge_id == b);
        match (ea, eb) {
            (Some(ea), Some(eb)) => {
                ea.source_node == eb.source_node
                    && ea.source_slot == eb.source_slot
                    && ea.target_slot == eb.target_slot
            }
            _ => false,
        }
    }

    fn has_single_input_output(&self, graph: &Graph, node_id: u16) -> bool {
        let incoming = graph.edges.iter().filter(|e| e.target_node == node_id).count();
        let outgoing = graph.edges.iter().filter(|e| e.source_node == node_id).count();
        incoming == 1 && outgoing == 1
    }

    fn bypass_passthrough(&self, graph: &mut Graph, node_id: u16) -> bool {
        let incoming: Vec<_> = graph
            .edges
            .iter()
            .filter(|e| e.target_node == node_id)
            .cloned()
            .collect();
        let outgoing: Vec<_> = graph
            .edges
            .iter()
            .filter(|e| e.source_node == node_id)
            .cloned()
            .collect();

        if incoming.len() != 1 || outgoing.len() != 1 {
            return false;
        }

        let source = incoming[0].source_node;
        let target = outgoing[0].target_node;
        let target_slot = outgoing[0].target_slot;

        graph.edges.retain(|e| e.source_node != node_id && e.target_node != node_id);
        graph.nodes.retain(|n| n.id != node_id);

        let new_edge_id = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
        graph.edges.push(crate::edge::EdgeDef::new(
            new_edge_id,
            source,
            incoming[0].source_slot,
            target,
            target_slot,
        ));

        true
    }
}

impl OptConfig {
    pub fn conservative() -> Self {
        Self {
            fold_constants: true,
            eliminate_dead: true,
            coalesce_edges: false,
            inline_trivial: false,
            max_iterations: 3,
            min_improvement: 0.05,
        }
    }

    pub fn aggressive() -> Self {
        Self {
            fold_constants: true,
            eliminate_dead: true,
            coalesce_edges: true,
            inline_trivial: true,
            max_iterations: 16,
            min_improvement: 0.001,
        }
    }
}
