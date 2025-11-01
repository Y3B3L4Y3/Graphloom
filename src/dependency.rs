use crate::error::{GraphError, Result};
use crate::graph::Graph;

pub struct DependencyResolver {
    adj_matrix: Vec<Vec<bool>>,
    in_degree: Vec<u16>,
    exec_order: Vec<u16>,
    levels: Vec<Vec<u16>>,
    critical_path: Vec<u16>,
}

pub struct DependencyInfo {
    pub node_id: u16,
    pub level: usize,
    pub in_degree: u16,
    pub out_degree: u16,
    pub is_critical: bool,
    pub earliest_start: u32,
    pub latest_start: u32,
    pub slack: u32,
}

pub struct CriticalPath {
    pub nodes: Vec<u16>,
    pub total_weight: u32,
    pub bottleneck_node: Option<u16>,
}

impl DependencyResolver {
    pub fn new(max_nodes: usize) -> Self {
        Self {
            adj_matrix: vec![vec![false; max_nodes]; max_nodes],
            in_degree: vec![0; max_nodes],
            exec_order: Vec::new(),
            levels: Vec::new(),
            critical_path: Vec::new(),
        }
    }

    pub fn resolve(&mut self, graph: &Graph) -> Result<&[u16]> {
        self.reset(graph);
        self.build_adjacency(graph);
        self.compute_topological_order(graph)?;
        self.compute_levels(graph);
        self.compute_critical_path(graph);
        Ok(&self.exec_order)
    }

    pub fn execution_order(&self) -> &[u16] {
        &self.exec_order
    }

    pub fn levels(&self) -> &[Vec<u16>] {
        &self.levels
    }

    pub fn critical_path(&self) -> CriticalPath {
        CriticalPath {
            nodes: self.critical_path.clone(),
            total_weight: self.critical_path.len() as u32,
            bottleneck_node: self.critical_path.first().copied(),
        }
    }

    pub fn node_info(&self, graph: &Graph, node_id: u16) -> DependencyInfo {
        let idx = node_id as usize;
        let in_deg = if idx < self.in_degree.len() {
            self.in_degree[idx]
        } else {
            0
        };

        let out_deg = graph
            .edges
            .iter()
            .filter(|e| e.source_node == node_id)
            .count() as u16;

        let level = self
            .levels
            .iter()
            .position(|l| l.contains(&node_id))
            .unwrap_or(0);

        let is_critical = self.critical_path.contains(&node_id);

        let earliest = level as u32;
        let latest = if is_critical {
            earliest
        } else {
            earliest + 1
        };
        let slack = latest - earliest;

        DependencyInfo {
            node_id,
            level,
            in_degree: in_deg,
            out_degree: out_deg,
            is_critical,
            earliest_start: earliest,
            latest_start: latest,
            slack,
        }
    }

    pub fn parallel_groups(&self) -> Vec<Vec<u16>> {
        self.levels.clone()
    }

    pub fn can_execute_parallel(&self, a: u16, b: u16) -> bool {
        let a_idx = a as usize;
        let b_idx = b as usize;
        if a_idx >= self.adj_matrix.len() || b_idx >= self.adj_matrix.len() {
            return false;
        }
        !self.adj_matrix[a_idx][b_idx] && !self.adj_matrix[b_idx][a_idx]
    }

    fn reset(&mut self, graph: &Graph) {
        let n = graph.nodes.iter().map(|n| n.id).max().unwrap_or(0) as usize + 1;
        let size = n.min(self.adj_matrix.len());

        for row in &mut self.adj_matrix[..size] {
            for val in &mut row[..size] {
                *val = false;
            }
        }
        for deg in &mut self.in_degree[..size] {
            *deg = 0;
        }

        self.exec_order.clear();
        self.levels.clear();
        self.critical_path.clear();
    }

    fn build_adjacency(&mut self, graph: &Graph) {
        for edge in &graph.edges {
            let src = edge.source_node as usize;
            let tgt = edge.target_node as usize;
            if src < self.adj_matrix.len() && tgt < self.adj_matrix.len() {
                self.adj_matrix[src][tgt] = true;
                if tgt < self.in_degree.len() {
                    self.in_degree[tgt] += 1;
                }
            }
        }
    }

    fn compute_topological_order(&mut self, graph: &Graph) -> Result<()> {
        let n = graph.nodes.iter().map(|n| n.id).max().unwrap_or(0) as usize + 1;
        let mut in_deg: Vec<u16> = self.in_degree[..n.min(self.in_degree.len())].to_vec();
        let mut queue: Vec<u16> = Vec::new();

        for node in &graph.nodes {
            let idx = node.id as usize;
            if idx < in_deg.len() && in_deg[idx] == 0 {
                queue.push(node.id);
            }
        }

        queue.sort();

        while let Some(node_id) = queue.pop() {
            self.exec_order.push(node_id);

            let successors: Vec<u16> = graph
                .edges
                .iter()
                .filter(|e| e.source_node == node_id)
                .map(|e| e.target_node)
                .collect();

            for succ in successors {
                let idx = succ as usize;
                if idx < in_deg.len() {
                    in_deg[idx] = in_deg[idx].saturating_sub(1);
                    if in_deg[idx] == 0 {
                        queue.push(succ);
                        queue.sort();
                    }
                }
            }
        }

        if self.exec_order.len() != graph.nodes.len() {
            return Err(GraphError::CyclicDependency);
        }

        Ok(())
    }

    fn compute_levels(&mut self, graph: &Graph) {
        let n = graph.nodes.iter().map(|n| n.id).max().unwrap_or(0) as usize + 1;
        let mut node_level = vec![0usize; n];

        for &node_id in &self.exec_order {
            let predecessors: Vec<u16> = graph
                .edges
                .iter()
                .filter(|e| e.target_node == node_id)
                .map(|e| e.source_node)
                .collect();

            let max_pred_level = predecessors
                .iter()
                .map(|&p| node_level.get(p as usize).copied().unwrap_or(0))
                .max()
                .unwrap_or(0);

            let level = if predecessors.is_empty() {
                0
            } else {
                max_pred_level + 1
            };

            if (node_id as usize) < n {
                node_level[node_id as usize] = level;
            }

            while self.levels.len() <= level {
                self.levels.push(Vec::new());
            }
            self.levels[level].push(node_id);
        }
    }

    fn compute_critical_path(&mut self, graph: &Graph) {
        if self.levels.is_empty() {
            return;
        }

        let n = graph.nodes.iter().map(|n| n.id).max().unwrap_or(0) as usize + 1;
        let mut dist = vec![0u32; n];
        let mut prev = vec![u16::MAX; n];

        for &node_id in &self.exec_order {
            let idx = node_id as usize;
            if idx >= n {
                continue;
            }

            let successors: Vec<u16> = graph
                .edges
                .iter()
                .filter(|e| e.source_node == node_id)
                .map(|e| e.target_node)
                .collect();

            for succ in successors {
                let sidx = succ as usize;
                if sidx < n && dist[idx] + 1 > dist[sidx] {
                    dist[sidx] = dist[idx] + 1;
                    prev[sidx] = node_id;
                }
            }
        }

        let end_node = dist
            .iter()
            .enumerate()
            .max_by_key(|(_, &d)| d)
            .map(|(idx, _)| idx as u16)
            .unwrap_or(0);

        let mut path = Vec::new();
        let mut current = end_node;
        while current != u16::MAX && (current as usize) < n {
            path.push(current);
            current = prev[current as usize];
        }
        path.reverse();
        self.critical_path = path;
    }
}
