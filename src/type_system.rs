use crate::error::{GraphError, Result};
use crate::format;
use crate::graph::Graph;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DataType {
    Bytes,
    Float32,
    Float64,
    Int32,
    Int64,
    String,
    Buffer,
    Packed { element_bits: u8, count: u16 },
    Struct { field_count: u8 },
    Array { element_type: u8, length: u16 },
}

#[derive(Debug, Clone)]
pub struct TypeConstraint {
    pub node_id: u16,
    pub slot_index: u8,
    pub direction: SlotDirection,
    pub expected_type: DataType,
    pub actual_type: Option<DataType>,
    pub compatible: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SlotDirection {
    Input,
    Output,
}

pub struct TypeChecker {
    constraints: Vec<TypeConstraint>,
    errors: Vec<TypeError>,
    inferred_types: Vec<(u16, u8, DataType)>,
}

#[derive(Debug, Clone)]
pub struct TypeError {
    pub source_node: u16,
    pub target_node: u16,
    pub edge_id: u16,
    pub source_type: DataType,
    pub target_type: DataType,
    pub message: String,
}

impl TypeChecker {
    pub fn new() -> Self {
        Self {
            constraints: Vec::new(),
            errors: Vec::new(),
            inferred_types: Vec::new(),
        }
    }

    pub fn check_graph(&mut self, graph: &Graph) -> Result<()> {
        self.constraints.clear();
        self.errors.clear();
        self.inferred_types.clear();

        self.collect_constraints(graph);
        self.propagate_types(graph);
        self.verify_edges(graph);

        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(GraphError::TypeMismatch { expected: 0, found: self.errors.len() as u8 })
        }
    }

    pub fn errors(&self) -> &[TypeError] {
        &self.errors
    }

    pub fn inferred_type(&self, node_id: u16, slot: u8) -> Option<DataType> {
        self.inferred_types
            .iter()
            .find(|(n, s, _)| *n == node_id && *s == slot)
            .map(|(_, _, t)| *t)
    }

    fn collect_constraints(&mut self, graph: &Graph) {
        for node in &graph.nodes {
            let (input_type, output_type) = self.default_types_for_node(node.node_type);

            for slot in node.input_slots() {
                self.constraints.push(TypeConstraint {
                    node_id: node.id,
                    slot_index: slot.slot_id as u8,
                    direction: SlotDirection::Input,
                    expected_type: input_type,
                    actual_type: None,
                    compatible: true,
                });
            }

            for slot in node.output_slots() {
                self.constraints.push(TypeConstraint {
                    node_id: node.id,
                    slot_index: slot.slot_id as u8,
                    direction: SlotDirection::Output,
                    expected_type: output_type,
                    actual_type: None,
                    compatible: true,
                });
                self.inferred_types.push((node.id, slot.slot_id as u8, output_type));
            }
        }
    }

    fn propagate_types(&mut self, graph: &Graph) {
        let mut changed = true;
        let mut iterations = 0;

        while changed && iterations < 32 {
            changed = false;
            iterations += 1;

            for edge in &graph.edges {
                let source_type = self.inferred_type(edge.source_node, edge.source_slot as u8);
                if let Some(src_type) = source_type {
                    let existing = self.inferred_type(edge.target_node, edge.target_slot as u8);
                    if existing.is_none() {
                        self.inferred_types.push((
                            edge.target_node,
                            edge.target_slot as u8,
                            src_type,
                        ));
                        changed = true;
                    }
                }
            }
        }
    }

    fn verify_edges(&mut self, graph: &Graph) {
        for edge in &graph.edges {
            let source_type = self.inferred_type(edge.source_node, edge.source_slot as u8);
            let target_type = self.inferred_type(edge.target_node, edge.target_slot as u8);

            if let (Some(src), Some(tgt)) = (source_type, target_type) {
                if !self.types_compatible(src, tgt) {
                    self.errors.push(TypeError {
                        source_node: edge.source_node,
                        target_node: edge.target_node,
                        edge_id: edge.edge_id,
                        source_type: src,
                        target_type: tgt,
                        message: format!(
                            "Type mismatch on edge {}: {:?} -> {:?}",
                            edge.edge_id, src, tgt
                        ),
                    });
                }
            }
        }
    }

    fn default_types_for_node(&self, node_type: u8) -> (DataType, DataType) {
        match node_type {
            format::NODE_SOURCE => (DataType::Bytes, DataType::Bytes),
            format::NODE_TRANSFORM => (DataType::Bytes, DataType::Bytes),
            format::NODE_COMBINE => (DataType::Bytes, DataType::Bytes),
            format::NODE_SINK => (DataType::Bytes, DataType::Bytes),
            format::NODE_MATH => (DataType::Float32, DataType::Float32),
            format::NODE_BUFFER => (DataType::Buffer, DataType::Buffer),
            format::NODE_STRING => (DataType::String, DataType::String),
            format::NODE_STATE => (DataType::Bytes, DataType::Bytes),
            _ => (DataType::Bytes, DataType::Bytes),
        }
    }

    fn types_compatible(&self, source: DataType, target: DataType) -> bool {
        if source == target {
            return true;
        }
        match (source, target) {
            (DataType::Bytes, _) => true,
            (_, DataType::Bytes) => true,
            (DataType::Float32, DataType::Float64) => true,
            (DataType::Int32, DataType::Int64) => true,
            (DataType::Int32, DataType::Float32) => true,
            (DataType::Int32, DataType::Float64) => true,
            (DataType::Buffer, DataType::Bytes) => true,
            (DataType::String, DataType::Bytes) => true,
            _ => false,
        }
    }
}

impl DataType {
    pub fn size_bytes(&self) -> Option<usize> {
        match self {
            DataType::Bytes => None,
            DataType::Float32 => Some(4),
            DataType::Float64 => Some(8),
            DataType::Int32 => Some(4),
            DataType::Int64 => Some(8),
            DataType::String => None,
            DataType::Buffer => None,
            DataType::Packed { element_bits, count } => {
                Some((*element_bits as usize * *count as usize + 7) / 8)
            }
            DataType::Struct { field_count } => Some(*field_count as usize * 8),
            DataType::Array { length, .. } => Some(*length as usize * 8),
        }
    }

    pub fn from_format_dtype(dtype: u8) -> Self {
        match dtype {
            format::DTYPE_BYTES => DataType::Bytes,
            format::DTYPE_FLOAT => DataType::Float32,
            format::DTYPE_INT => DataType::Int32,
            format::DTYPE_STRING => DataType::String,
            format::DTYPE_BUFFER => DataType::Buffer,
            _ => DataType::Bytes,
        }
    }

    pub fn is_numeric(&self) -> bool {
        matches!(
            self,
            DataType::Float32 | DataType::Float64 | DataType::Int32 | DataType::Int64
        )
    }

    pub fn is_variable_size(&self) -> bool {
        matches!(self, DataType::Bytes | DataType::String | DataType::Buffer)
    }
}
