use crate::error::{GraphError, Result};
use crate::format;
use crate::graph::Graph;
use crate::topology;

pub fn validate_graph(graph: &Graph) -> Result<Vec<ValidationWarning>> {
    let mut warnings = Vec::new();

    topology::validate_dag(graph)?;

    for node in &graph.nodes {
        if node.is_source() && !graph.incoming_edges(node.id).is_empty() {
            warnings.push(ValidationWarning {
                node_id: Some(node.id),
                message: "source node has incoming edges".to_string(),
            });
        }

        if node.is_sink() && !graph.outgoing_edges(node.id).is_empty() {
            warnings.push(ValidationWarning {
                node_id: Some(node.id),
                message: "sink node has outgoing edges".to_string(),
            });
        }

        if !node.is_source() && graph.incoming_edges(node.id).is_empty() {
            warnings.push(ValidationWarning {
                node_id: Some(node.id),
                message: "non-source node has no inputs".to_string(),
            });
        }
    }

    for edge in &graph.edges {
        let src_exists = graph.nodes.iter().any(|n| n.id == edge.source_node);
        let tgt_exists = graph.nodes.iter().any(|n| n.id == edge.target_node);

        if !src_exists {
            return Err(GraphError::NodeNotFound(edge.source_node));
        }
        if !tgt_exists {
            return Err(GraphError::NodeNotFound(edge.target_node));
        }

        if let Ok(src_node) = graph.node(edge.source_node) {
            let has_output_slot = src_node
                .output_slots()
                .any(|s| s.slot_id == edge.source_slot);
            if !has_output_slot && !src_node.slots.is_empty() {
                warnings.push(ValidationWarning {
                    node_id: Some(edge.source_node),
                    message: format!("edge {} references missing output slot", edge.edge_id),
                });
            }
        }
    }

    if graph.sources().is_empty() {
        warnings.push(ValidationWarning {
            node_id: None,
            message: "graph has no source nodes".to_string(),
        });
    }

    Ok(warnings)
}

pub fn validate_types(graph: &Graph) -> Result<()> {
    for edge in &graph.edges {
        let src = graph.node(edge.source_node)?;
        let tgt = graph.node(edge.target_node)?;

        let src_slot = src.output_slots().find(|s| s.slot_id == edge.source_slot);
        let tgt_slot = tgt.input_slots().find(|s| s.slot_id == edge.target_slot);

        if let (Some(ss), Some(ts)) = (src_slot, tgt_slot) {
            if ss.data_type != ts.data_type
                && ss.data_type != format::DTYPE_BYTES
                && ts.data_type != format::DTYPE_BYTES
            {
                return Err(GraphError::TypeMismatch {
                    expected: ts.data_type,
                    found: ss.data_type,
                });
            }
        }
    }
    Ok(())
}

#[derive(Debug)]
pub struct ValidationWarning {
    pub node_id: Option<u16>,
    pub message: String,
}
