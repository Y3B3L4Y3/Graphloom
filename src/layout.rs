use crate::error::{GraphError, Result};
use crate::format;
use crate::graph::Graph;
use crate::topology;

pub struct LayoutPlanner {
    config: LayoutConfig,
    assignments: Vec<MemoryAssignment>,
    regions: Vec<MemoryRegion>,
}

pub struct LayoutConfig {
    pub alignment: usize,
    pub cache_line_size: usize,
    pub max_region_size: usize,
    pub enable_coalescing: bool,
    pub prefer_locality: bool,
}

#[derive(Debug, Clone)]
pub struct MemoryAssignment {
    pub node_id: u16,
    pub region_id: usize,
    pub offset: usize,
    pub size: usize,
    pub alignment: usize,
}

#[derive(Debug, Clone)]
pub struct MemoryRegion {
    pub id: usize,
    pub base_offset: usize,
    pub capacity: usize,
    pub used: usize,
    pub node_ids: Vec<u16>,
    pub access_frequency: u32,
}

struct LayoutScore {
    locality: f64,
    fragmentation: f64,
    utilization: f64,
    total: f64,
}

struct NodePlacement {
    node_id: u16,
    estimated_size: usize,
    access_count: u32,
    predecessors: Vec<u16>,
    successors: Vec<u16>,
}

impl LayoutPlanner {
    pub fn new(config: LayoutConfig) -> Self {
        Self {
            config,
            assignments: Vec::new(),
            regions: Vec::new(),
        }
    }

    pub fn with_defaults() -> Self {
        Self::new(LayoutConfig {
            alignment: 8,
            cache_line_size: 64,
            max_region_size: 65536,
            enable_coalescing: true,
            prefer_locality: true,
        })
    }

    pub fn plan(&mut self, graph: &Graph) -> Result<&[MemoryAssignment]> {
        self.assignments.clear();
        self.regions.clear();

        let placements = self.analyze_nodes(graph);
        let ordered = self.compute_placement_order(graph, &placements);

        for placement in &ordered {
            self.assign_node(placement)?;
        }

        if self.config.enable_coalescing {
            self.coalesce_small_regions();
        }

        Ok(&self.assignments)
    }

    pub fn assignments(&self) -> &[MemoryAssignment] {
        &self.assignments
    }

    pub fn regions(&self) -> &[MemoryRegion] {
        &self.regions
    }

    pub fn total_memory(&self) -> usize {
        self.regions.iter().map(|r| r.used).sum()
    }

    pub fn utilization(&self) -> f64 {
        let capacity: usize = self.regions.iter().map(|r| r.capacity).sum();
        let used: usize = self.regions.iter().map(|r| r.used).sum();
        if capacity > 0 {
            used as f64 / capacity as f64
        } else {
            0.0
        }
    }

    pub fn score(&self) -> f64 {
        let s = self.compute_score();
        s.total
    }

    fn analyze_nodes(&self, graph: &Graph) -> Vec<NodePlacement> {
        let mut placements = Vec::new();

        for node in &graph.nodes {
            let size = self.estimate_node_memory(node.node_type, node.param_length);
            let access = self.estimate_access_frequency(graph, node.id);
            let preds: Vec<u16> = graph
                .edges
                .iter()
                .filter(|e| e.target_node == node.id)
                .map(|e| e.source_node)
                .collect();
            let succs: Vec<u16> = graph
                .edges
                .iter()
                .filter(|e| e.source_node == node.id)
                .map(|e| e.target_node)
                .collect();

            placements.push(NodePlacement {
                node_id: node.id,
                estimated_size: size,
                access_count: access,
                predecessors: preds,
                successors: succs,
            });
        }

        placements
    }

    fn compute_placement_order(
        &self,
        graph: &Graph,
        placements: &[NodePlacement],
    ) -> Vec<NodePlacement> {
        let topo_order = topology::topological_sort(graph).unwrap_or_default();
        let mut ordered: Vec<NodePlacement> = Vec::new();

        for &node_id in &topo_order {
            if let Some(p) = placements.iter().find(|p| p.node_id == node_id) {
                ordered.push(NodePlacement {
                    node_id: p.node_id,
                    estimated_size: p.estimated_size,
                    access_count: p.access_count,
                    predecessors: p.predecessors.clone(),
                    successors: p.successors.clone(),
                });
            }
        }

        if self.config.prefer_locality {
            ordered.sort_by(|a, b| b.access_count.cmp(&a.access_count));
        }

        ordered
    }

    fn assign_node(&mut self, placement: &NodePlacement) -> Result<()> {
        let aligned_size = self.align_up(placement.estimated_size, self.config.alignment);

        let best_region = self.find_best_region(placement, aligned_size);

        let region_id = if let Some(rid) = best_region {
            rid
        } else {
            self.create_region(aligned_size)
        };

        let alignment = self.config.alignment;
        let max_region_size = self.config.max_region_size;
        let region = &mut self.regions[region_id];
        let offset = Self::align_up_val(region.used, alignment);

        if offset + aligned_size > region.capacity {
            let new_cap = (offset + aligned_size).max(region.capacity * 2);
            region.capacity = new_cap.min(max_region_size);
            if offset + aligned_size > region.capacity {
                return Err(GraphError::ArenaExhausted);
            }
        }

        region.used = offset + aligned_size;
        region.node_ids.push(placement.node_id);
        region.access_frequency += placement.access_count;

        self.assignments.push(MemoryAssignment {
            node_id: placement.node_id,
            region_id,
            offset,
            size: aligned_size,
            alignment: self.config.alignment,
        });

        Ok(())
    }

    fn find_best_region(&self, placement: &NodePlacement, size: usize) -> Option<usize> {
        let mut best: Option<(usize, f64)> = None;

        for (idx, region) in self.regions.iter().enumerate() {
            let available = region.capacity.saturating_sub(region.used);
            if available < size {
                continue;
            }

            let mut score = 0.0;

            if self.config.prefer_locality {
                let shared_nodes = region
                    .node_ids
                    .iter()
                    .filter(|&&n| {
                        placement.predecessors.contains(&n) || placement.successors.contains(&n)
                    })
                    .count();
                score += shared_nodes as f64 * 10.0;
            }

            let waste = available - size;
            let waste_penalty = waste as f64 / region.capacity as f64;
            score -= waste_penalty * 5.0;

            let cache_fit = region.used + size <= self.config.cache_line_size * 4;
            if cache_fit {
                score += 3.0;
            }

            if let Some((_, best_score)) = best {
                if score > best_score {
                    best = Some((idx, score));
                }
            } else {
                best = Some((idx, score));
            }
        }

        best.map(|(idx, _)| idx)
    }

    fn create_region(&mut self, min_size: usize) -> usize {
        let capacity = min_size
            .max(self.config.cache_line_size * 16)
            .min(self.config.max_region_size);

        let base = self
            .regions
            .last()
            .map(|r| r.base_offset + r.capacity)
            .unwrap_or(0);

        let id = self.regions.len();
        self.regions.push(MemoryRegion {
            id,
            base_offset: base,
            capacity,
            used: 0,
            node_ids: Vec::new(),
            access_frequency: 0,
        });
        id
    }

    fn coalesce_small_regions(&mut self) {
        let threshold = self.config.cache_line_size * 2;
        let mut i = 0;
        while i + 1 < self.regions.len() {
            if self.regions[i].used < threshold && self.regions[i + 1].used < threshold {
                let merged_used = self.regions[i].used + self.regions[i + 1].used;
                if merged_used <= self.config.max_region_size {
                    let next_nodes = self.regions[i + 1].node_ids.clone();
                    let next_freq = self.regions[i + 1].access_frequency;
                    let offset_adj = self.regions[i].used;

                    self.regions[i].used = merged_used;
                    self.regions[i].capacity = self.regions[i].capacity.max(merged_used);
                    self.regions[i].node_ids.extend(next_nodes.iter());
                    self.regions[i].access_frequency += next_freq;

                    for assignment in &mut self.assignments {
                        if next_nodes.contains(&assignment.node_id) {
                            assignment.region_id = i;
                            assignment.offset += offset_adj;
                        }
                    }

                    self.regions.remove(i + 1);
                    for assignment in &mut self.assignments {
                        if assignment.region_id > i {
                            assignment.region_id -= 1;
                        }
                    }
                    continue;
                }
            }
            i += 1;
        }
    }

    fn estimate_node_memory(&self, node_type: u8, param_length: u16) -> usize {
        let base = match node_type {
            format::NODE_SOURCE => 64,
            format::NODE_TRANSFORM => 128,
            format::NODE_COMBINE => 256,
            format::NODE_SINK => 64,
            format::NODE_MATH => 96,
            format::NODE_BUFFER => 512,
            format::NODE_STRING => 256,
            format::NODE_STATE => 384,
            _ => 64,
        };
        base + param_length as usize
    }

    fn estimate_access_frequency(&self, graph: &Graph, node_id: u16) -> u32 {
        let in_edges = graph.edges.iter().filter(|e| e.target_node == node_id).count();
        let out_edges = graph.edges.iter().filter(|e| e.source_node == node_id).count();
        (in_edges + out_edges + 1) as u32
    }

    fn compute_score(&self) -> LayoutScore {
        let mut locality = 0.0;
        let mut total_pairs = 0;

        for assignment in &self.assignments {
            for other in &self.assignments {
                if assignment.node_id >= other.node_id {
                    continue;
                }
                if assignment.region_id == other.region_id {
                    let dist = if assignment.offset > other.offset {
                        assignment.offset - other.offset
                    } else {
                        other.offset - assignment.offset
                    };
                    if dist <= self.config.cache_line_size {
                        locality += 1.0;
                    }
                }
                total_pairs += 1;
            }
        }

        let locality_score = if total_pairs > 0 {
            locality / total_pairs as f64
        } else {
            1.0
        };

        let capacity: usize = self.regions.iter().map(|r| r.capacity).sum();
        let used: usize = self.regions.iter().map(|r| r.used).sum();
        let utilization = if capacity > 0 {
            used as f64 / capacity as f64
        } else {
            0.0
        };
        let fragmentation = 1.0 - utilization;

        let total = locality_score * 0.4 + utilization * 0.4 + (1.0 - fragmentation) * 0.2;

        LayoutScore {
            locality: locality_score,
            fragmentation,
            utilization,
            total,
        }
    }

    fn align_up(&self, value: usize, alignment: usize) -> usize {
        Self::align_up_val(value, alignment)
    }

    fn align_up_val(value: usize, alignment: usize) -> usize {
        if alignment == 0 {
            return value;
        }
        (value + alignment - 1) & !(alignment - 1)
    }
}

impl LayoutConfig {
    pub fn embedded() -> Self {
        Self {
            alignment: 4,
            cache_line_size: 32,
            max_region_size: 4096,
            enable_coalescing: true,
            prefer_locality: false,
        }
    }

    pub fn server() -> Self {
        Self {
            alignment: 64,
            cache_line_size: 64,
            max_region_size: 1 << 20,
            enable_coalescing: true,
            prefer_locality: true,
        }
    }
}
