use crate::error::{GraphError, Result};
use crate::format;
use crate::graph::Graph;
use crate::opcode::Instruction;
use crate::topology;

pub struct Compiler {
    instructions: Vec<Instruction>,
    labels: Vec<Label>,
    config: CompilerConfig,
    diagnostics: Vec<CompileDiag>,
}

pub struct CompilerConfig {
    pub enable_loop_unrolling: bool,
    pub max_unroll_count: u16,
    pub insert_barriers: bool,
    pub barrier_interval: usize,
    pub enable_prefetch: bool,
    pub optimize_transfers: bool,
}

struct Label {
    name: String,
    offset: usize,
    referenced_by: Vec<usize>,
}

#[derive(Debug, Clone)]
pub struct CompileDiag {
    pub severity: DiagSeverity,
    pub node_id: Option<u16>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DiagSeverity {
    Info,
    Warning,
    Error,
}

struct ScheduleBuilder {
    phases: Vec<Phase>,
    current_phase: usize,
}

struct Phase {
    nodes: Vec<u16>,
    barrier_after: bool,
    loop_count: Option<u16>,
}

impl Compiler {
    pub fn new(config: CompilerConfig) -> Self {
        Self {
            instructions: Vec::new(),
            labels: Vec::new(),
            config,
            diagnostics: Vec::new(),
        }
    }

    pub fn with_defaults() -> Self {
        Self::new(CompilerConfig {
            enable_loop_unrolling: false,
            max_unroll_count: 4,
            insert_barriers: true,
            barrier_interval: 8,
            enable_prefetch: false,
            optimize_transfers: true,
        })
    }

    pub fn compile(&mut self, graph: &Graph) -> Result<Vec<Instruction>> {
        self.instructions.clear();
        self.labels.clear();
        self.diagnostics.clear();

        let schedule = self.build_schedule(graph)?;
        self.emit_from_schedule(graph, &schedule)?;
        self.resolve_labels()?;

        if self.config.optimize_transfers {
            self.optimize_transfer_ordering(graph);
        }

        self.instructions.push(Instruction::Halt);

        Ok(self.instructions.clone())
    }

    pub fn diagnostics(&self) -> &[CompileDiag] {
        &self.diagnostics
    }

    fn build_schedule(&mut self, graph: &Graph) -> Result<ScheduleBuilder> {
        let order = topology::topological_sort(graph)?;
        let mut builder = ScheduleBuilder {
            phases: Vec::new(),
            current_phase: 0,
        };

        let mut current_phase_nodes = Vec::new();
        let mut phase_depth = 0;

        for &node_id in &order {
            let node = graph.node(node_id)?;
            let depth = self.compute_node_depth(graph, node_id);

            if depth > phase_depth && !current_phase_nodes.is_empty() {
                builder.phases.push(Phase {
                    nodes: current_phase_nodes.clone(),
                    barrier_after: self.config.insert_barriers,
                    loop_count: None,
                });
                current_phase_nodes.clear();
                phase_depth = depth;
            }

            current_phase_nodes.push(node_id);

            if node.node_type == format::NODE_STATE {
                let loop_bound = self.detect_convergence_loop(graph, node_id);
                if let Some(count) = loop_bound {
                    builder.phases.push(Phase {
                        nodes: current_phase_nodes.clone(),
                        barrier_after: true,
                        loop_count: Some(count),
                    });
                    current_phase_nodes.clear();
                }
            }
        }

        if !current_phase_nodes.is_empty() {
            builder.phases.push(Phase {
                nodes: current_phase_nodes,
                barrier_after: false,
                loop_count: None,
            });
        }

        Ok(builder)
    }

    fn emit_from_schedule(&mut self, graph: &Graph, schedule: &ScheduleBuilder) -> Result<()> {
        for phase in &schedule.phases {
            if let Some(loop_count) = phase.loop_count {
                let body_start = self.instructions.len();
                self.emit_phase_body(graph, &phase.nodes)?;
                let body_len = self.instructions.len() - body_start;

                let loop_instr = Instruction::Loop {
                    count: loop_count,
                    body_len: body_len as u16,
                };
                self.instructions.insert(body_start, loop_instr);
            } else {
                self.emit_phase_body(graph, &phase.nodes)?;
            }

            if phase.barrier_after {
                self.instructions.push(Instruction::Barrier);
            }
        }

        Ok(())
    }

    fn emit_phase_body(&mut self, graph: &Graph, nodes: &[u16]) -> Result<()> {
        for &node_id in nodes {
            let node = graph.node(node_id)?;

            let incoming = graph.incoming_edges(node_id);
            for &edge_id in incoming {
                self.instructions.push(Instruction::Transfer { edge_id });
            }

            if node.node_type == format::NODE_COMBINE {
                let edge_count = incoming.len().min(u16::MAX as usize) as u16;
                self.instructions.push(Instruction::Merge {
                    target: node_id,
                    count: edge_count,
                });
            } else {
                self.instructions.push(Instruction::Eval { node_id });
            }

            if self.config.enable_prefetch && node.node_type == format::NODE_BUFFER {
                if let Some(alloc_count) = self.estimate_alloc_need(graph, node_id) {
                    self.instructions.push(Instruction::Alloc {
                        node_id,
                        count: alloc_count,
                        stride: format::ENTRY_STRIDE,
                    });
                }
            }

            if self.should_store_output(graph, node_id) {
                for slot in node.output_slots() {
                    self.instructions.push(Instruction::Store {
                        node_id,
                        slot: slot.slot_id,
                    });
                }
            }
        }

        Ok(())
    }

    fn resolve_labels(&mut self) -> Result<()> {
        for label in &self.labels {
            if label.offset >= self.instructions.len() {
                self.diagnostics.push(CompileDiag {
                    severity: DiagSeverity::Error,
                    node_id: None,
                    message: format!("Unresolved label: {}", label.name),
                });
            }
        }
        Ok(())
    }

    fn optimize_transfer_ordering(&mut self, graph: &Graph) {
        let mut i = 0;
        while i + 1 < self.instructions.len() {
            if let (Instruction::Transfer { edge_id: a }, Instruction::Transfer { edge_id: b }) =
                (&self.instructions[i], &self.instructions[i + 1])
            {
                let a_src = graph.edges.iter().find(|e| e.edge_id == *a).map(|e| e.source_node);
                let b_src = graph.edges.iter().find(|e| e.edge_id == *b).map(|e| e.source_node);

                if let (Some(sa), Some(sb)) = (a_src, b_src) {
                    if sa > sb {
                        self.instructions.swap(i, i + 1);
                    }
                }
            }
            i += 1;
        }
    }

    fn compute_node_depth(&self, graph: &Graph, node_id: u16) -> usize {
        let incoming = graph.incoming_edges(node_id);
        if incoming.is_empty() {
            return 0;
        }

        let mut max_depth = 0;
        for &edge_id in incoming {
            if let Some(edge) = graph.edges.iter().find(|e| e.edge_id == edge_id) {
                let parent_depth = self.compute_node_depth(graph, edge.source_node);
                max_depth = max_depth.max(parent_depth + 1);
            }
        }
        max_depth
    }

    fn detect_convergence_loop(&self, graph: &Graph, node_id: u16) -> Option<u16> {
        let has_feedback = graph
            .edges
            .iter()
            .any(|e| e.source_node == node_id && e.target_node == node_id);

        if has_feedback {
            Some(16)
        } else {
            None
        }
    }

    fn estimate_alloc_need(&self, graph: &Graph, node_id: u16) -> Option<u16> {
        let incoming = graph.incoming_edges(node_id);
        let total_inputs = incoming.len();
        if total_inputs > 0 {
            Some((total_inputs as u16).saturating_mul(4))
        } else {
            None
        }
    }

    fn should_store_output(&self, graph: &Graph, node_id: u16) -> bool {
        let consumers: Vec<_> = graph
            .edges
            .iter()
            .filter(|e| e.source_node == node_id)
            .collect();
        consumers.len() > 1
    }
}

impl CompilerConfig {
    pub fn fast() -> Self {
        Self {
            enable_loop_unrolling: true,
            max_unroll_count: 8,
            insert_barriers: false,
            barrier_interval: 16,
            enable_prefetch: true,
            optimize_transfers: true,
        }
    }

    pub fn debug() -> Self {
        Self {
            enable_loop_unrolling: false,
            max_unroll_count: 1,
            insert_barriers: true,
            barrier_interval: 1,
            enable_prefetch: false,
            optimize_transfers: false,
        }
    }
}
