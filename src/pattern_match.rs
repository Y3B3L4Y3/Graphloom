use crate::error::{GraphError, Result};
use crate::format;
use crate::graph::Graph;

pub struct PatternMatcher {
    patterns: Vec<GraphPattern>,
    matches: Vec<PatternMatch>,
}

pub struct GraphPattern {
    pub name: String,
    pub nodes: Vec<PatternNode>,
    pub edges: Vec<PatternEdge>,
    pub constraints: Vec<PatternConstraint>,
}

pub struct PatternNode {
    pub pattern_id: u8,
    pub node_type: Option<u8>,
    pub min_inputs: Option<u8>,
    pub max_inputs: Option<u8>,
    pub has_output: bool,
}

pub struct PatternEdge {
    pub source_pattern: u8,
    pub target_pattern: u8,
    pub slot_constraint: Option<u16>,
}

pub enum PatternConstraint {
    NodeTypesDistinct(u8, u8),
    SameSource(u8, u8),
    MaxDepthBetween(u8, u8, usize),
    MinFanout(u8, usize),
    NoCycles,
}

#[derive(Debug, Clone)]
pub struct PatternMatch {
    pub pattern_name: String,
    pub bindings: Vec<(u8, u16)>,
    pub confidence: f64,
}

struct MatchState {
    bindings: Vec<(u8, u16)>,
    visited: Vec<u16>,
    depth: usize,
}

impl PatternMatcher {
    pub fn new() -> Self {
        Self {
            patterns: Vec::new(),
            matches: Vec::new(),
        }
    }

    pub fn add_pattern(&mut self, pattern: GraphPattern) {
        self.patterns.push(pattern);
    }

    pub fn add_builtin_patterns(&mut self) {
        self.add_pattern(Self::diamond_pattern());
        self.add_pattern(Self::feedback_loop_pattern());
        self.add_pattern(Self::fan_out_pattern());
        self.add_pattern(Self::pipeline_pattern());
        self.add_pattern(Self::accumulator_pattern());
    }

    pub fn find_matches(&mut self, graph: &Graph) -> &[PatternMatch] {
        self.matches.clear();

        for pattern in &self.patterns {
            let found = self.match_pattern(graph, pattern);
            self.matches.extend(found);
        }

        &self.matches
    }

    pub fn find_pattern(&mut self, graph: &Graph, name: &str) -> Vec<PatternMatch> {
        let pattern = self.patterns.iter().find(|p| p.name == name);
        match pattern {
            Some(p) => self.match_pattern(graph, p),
            None => Vec::new(),
        }
    }

    fn match_pattern(&self, graph: &Graph, pattern: &GraphPattern) -> Vec<PatternMatch> {
        let mut results = Vec::new();

        if pattern.nodes.is_empty() {
            return results;
        }

        for node in &graph.nodes {
            if self.node_matches_pattern(graph, node.id, &pattern.nodes[0]) {
                let mut state = MatchState {
                    bindings: vec![(pattern.nodes[0].pattern_id, node.id)],
                    visited: vec![node.id],
                    depth: 0,
                };

                if self.extend_match(graph, pattern, &mut state, 1) {
                    if self.check_constraints(graph, pattern, &state) {
                        results.push(PatternMatch {
                            pattern_name: pattern.name.clone(),
                            bindings: state.bindings.clone(),
                            confidence: self.compute_confidence(&state, pattern),
                        });
                    }
                }
            }
        }

        results
    }

    fn extend_match(
        &self,
        graph: &Graph,
        pattern: &GraphPattern,
        state: &mut MatchState,
        next_idx: usize,
    ) -> bool {
        if next_idx >= pattern.nodes.len() {
            return self.verify_edge_constraints(graph, pattern, state);
        }

        if state.depth > 32 {
            return false;
        }

        let pattern_node = &pattern.nodes[next_idx];

        let required_edges: Vec<_> = pattern
            .edges
            .iter()
            .filter(|e| e.target_pattern == pattern_node.pattern_id)
            .collect();

        let candidates: Vec<u16> = if let Some(req_edge) = required_edges.first() {
            if let Some((_, bound_id)) = state
                .bindings
                .iter()
                .find(|(pid, _)| *pid == req_edge.source_pattern)
            {
                graph
                    .edges
                    .iter()
                    .filter(|e| e.source_node == *bound_id)
                    .map(|e| e.target_node)
                    .filter(|&n| !state.visited.contains(&n))
                    .collect()
            } else {
                graph.nodes.iter().map(|n| n.id).collect()
            }
        } else {
            graph
                .nodes
                .iter()
                .map(|n| n.id)
                .filter(|n| !state.visited.contains(n))
                .collect()
        };

        for candidate in candidates {
            if self.node_matches_pattern(graph, candidate, pattern_node) {
                state.bindings.push((pattern_node.pattern_id, candidate));
                state.visited.push(candidate);
                state.depth += 1;

                if self.extend_match(graph, pattern, state, next_idx + 1) {
                    return true;
                }

                state.depth -= 1;
                state.visited.pop();
                state.bindings.pop();
            }
        }

        false
    }

    fn node_matches_pattern(&self, graph: &Graph, node_id: u16, pattern: &PatternNode) -> bool {
        let node = match graph.nodes.iter().find(|n| n.id == node_id) {
            Some(n) => n,
            None => return false,
        };

        if let Some(expected_type) = pattern.node_type {
            if node.node_type != expected_type {
                return false;
            }
        }

        if let Some(min) = pattern.min_inputs {
            let input_count = graph.incoming_edges(node_id).len();
            if input_count < min as usize {
                return false;
            }
        }

        if let Some(max) = pattern.max_inputs {
            let input_count = graph.incoming_edges(node_id).len();
            if input_count > max as usize {
                return false;
            }
        }

        true
    }

    fn verify_edge_constraints(
        &self,
        graph: &Graph,
        pattern: &GraphPattern,
        state: &MatchState,
    ) -> bool {
        for pedge in &pattern.edges {
            let source_node = state
                .bindings
                .iter()
                .find(|(pid, _)| *pid == pedge.source_pattern)
                .map(|(_, nid)| *nid);
            let target_node = state
                .bindings
                .iter()
                .find(|(pid, _)| *pid == pedge.target_pattern)
                .map(|(_, nid)| *nid);

            if let (Some(src), Some(tgt)) = (source_node, target_node) {
                let has_edge = graph
                    .edges
                    .iter()
                    .any(|e| e.source_node == src && e.target_node == tgt);
                if !has_edge {
                    return false;
                }

                if let Some(slot) = pedge.slot_constraint {
                    let has_slot_edge = graph
                        .edges
                        .iter()
                        .any(|e| e.source_node == src && e.target_node == tgt && e.source_slot == slot);
                    if !has_slot_edge {
                        return false;
                    }
                }
            } else {
                return false;
            }
        }
        true
    }

    fn check_constraints(
        &self,
        graph: &Graph,
        pattern: &GraphPattern,
        state: &MatchState,
    ) -> bool {
        for constraint in &pattern.constraints {
            match constraint {
                PatternConstraint::NodeTypesDistinct(a, b) => {
                    let a_node = state.bindings.iter().find(|(p, _)| *p == *a).map(|(_, n)| *n);
                    let b_node = state.bindings.iter().find(|(p, _)| *p == *b).map(|(_, n)| *n);
                    if let (Some(an), Some(bn)) = (a_node, b_node) {
                        let a_type = graph.nodes.iter().find(|n| n.id == an).map(|n| n.node_type);
                        let b_type = graph.nodes.iter().find(|n| n.id == bn).map(|n| n.node_type);
                        if a_type == b_type {
                            return false;
                        }
                    }
                }
                PatternConstraint::SameSource(a, b) => {
                    let a_node = state.bindings.iter().find(|(p, _)| *p == *a).map(|(_, n)| *n);
                    let b_node = state.bindings.iter().find(|(p, _)| *p == *b).map(|(_, n)| *n);
                    if let (Some(an), Some(bn)) = (a_node, b_node) {
                        let a_sources: Vec<_> = graph
                            .edges
                            .iter()
                            .filter(|e| e.target_node == an)
                            .map(|e| e.source_node)
                            .collect();
                        let b_sources: Vec<_> = graph
                            .edges
                            .iter()
                            .filter(|e| e.target_node == bn)
                            .map(|e| e.source_node)
                            .collect();
                        let shared = a_sources.iter().any(|s| b_sources.contains(s));
                        if !shared {
                            return false;
                        }
                    }
                }
                PatternConstraint::MinFanout(id, min) => {
                    let node = state.bindings.iter().find(|(p, _)| *p == *id).map(|(_, n)| *n);
                    if let Some(nid) = node {
                        let fanout = graph.edges.iter().filter(|e| e.source_node == nid).count();
                        if fanout < *min {
                            return false;
                        }
                    }
                }
                _ => {}
            }
        }
        true
    }

    fn compute_confidence(&self, state: &MatchState, pattern: &GraphPattern) -> f64 {
        let bound = state.bindings.len() as f64;
        let expected = pattern.nodes.len() as f64;
        if expected > 0.0 {
            bound / expected
        } else {
            0.0
        }
    }

    fn diamond_pattern() -> GraphPattern {
        GraphPattern {
            name: "diamond".to_string(),
            nodes: vec![
                PatternNode {
                    pattern_id: 0,
                    node_type: None,
                    min_inputs: None,
                    max_inputs: Some(0),
                    has_output: true,
                },
                PatternNode {
                    pattern_id: 1,
                    node_type: None,
                    min_inputs: Some(1),
                    max_inputs: None,
                    has_output: true,
                },
                PatternNode {
                    pattern_id: 2,
                    node_type: None,
                    min_inputs: Some(1),
                    max_inputs: None,
                    has_output: true,
                },
                PatternNode {
                    pattern_id: 3,
                    node_type: Some(format::NODE_COMBINE),
                    min_inputs: Some(2),
                    max_inputs: None,
                    has_output: true,
                },
            ],
            edges: vec![
                PatternEdge { source_pattern: 0, target_pattern: 1, slot_constraint: None },
                PatternEdge { source_pattern: 0, target_pattern: 2, slot_constraint: None },
                PatternEdge { source_pattern: 1, target_pattern: 3, slot_constraint: None },
                PatternEdge { source_pattern: 2, target_pattern: 3, slot_constraint: None },
            ],
            constraints: vec![
                PatternConstraint::SameSource(1, 2),
            ],
        }
    }

    fn feedback_loop_pattern() -> GraphPattern {
        GraphPattern {
            name: "feedback_loop".to_string(),
            nodes: vec![
                PatternNode {
                    pattern_id: 0,
                    node_type: Some(format::NODE_STATE),
                    min_inputs: Some(1),
                    max_inputs: None,
                    has_output: true,
                },
            ],
            edges: vec![
                PatternEdge { source_pattern: 0, target_pattern: 0, slot_constraint: None },
            ],
            constraints: vec![],
        }
    }

    fn fan_out_pattern() -> GraphPattern {
        GraphPattern {
            name: "fan_out".to_string(),
            nodes: vec![
                PatternNode {
                    pattern_id: 0,
                    node_type: None,
                    min_inputs: None,
                    max_inputs: None,
                    has_output: true,
                },
            ],
            edges: vec![],
            constraints: vec![
                PatternConstraint::MinFanout(0, 3),
            ],
        }
    }

    fn pipeline_pattern() -> GraphPattern {
        GraphPattern {
            name: "pipeline".to_string(),
            nodes: vec![
                PatternNode {
                    pattern_id: 0,
                    node_type: Some(format::NODE_SOURCE),
                    min_inputs: None,
                    max_inputs: Some(0),
                    has_output: true,
                },
                PatternNode {
                    pattern_id: 1,
                    node_type: Some(format::NODE_TRANSFORM),
                    min_inputs: Some(1),
                    max_inputs: Some(1),
                    has_output: true,
                },
                PatternNode {
                    pattern_id: 2,
                    node_type: Some(format::NODE_SINK),
                    min_inputs: Some(1),
                    max_inputs: None,
                    has_output: false,
                },
            ],
            edges: vec![
                PatternEdge { source_pattern: 0, target_pattern: 1, slot_constraint: None },
                PatternEdge { source_pattern: 1, target_pattern: 2, slot_constraint: None },
            ],
            constraints: vec![],
        }
    }

    fn accumulator_pattern() -> GraphPattern {
        GraphPattern {
            name: "accumulator".to_string(),
            nodes: vec![
                PatternNode {
                    pattern_id: 0,
                    node_type: Some(format::NODE_COMBINE),
                    min_inputs: Some(2),
                    max_inputs: None,
                    has_output: true,
                },
                PatternNode {
                    pattern_id: 1,
                    node_type: Some(format::NODE_STATE),
                    min_inputs: Some(1),
                    max_inputs: None,
                    has_output: true,
                },
            ],
            edges: vec![
                PatternEdge { source_pattern: 0, target_pattern: 1, slot_constraint: None },
            ],
            constraints: vec![],
        }
    }
}
