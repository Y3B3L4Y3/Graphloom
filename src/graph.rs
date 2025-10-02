use crate::edge::EdgeDef;
use crate::error::{GraphError, Result};
use crate::node::NodeDef;

pub struct Graph {
    pub nodes: Vec<NodeDef>,
    pub edges: Vec<EdgeDef>,
    adjacency_out: Vec<Vec<u16>>,
    adjacency_in: Vec<Vec<u16>>,
}

impl Graph {
    pub fn new(nodes: Vec<NodeDef>, edges: Vec<EdgeDef>) -> Result<Self> {
        let max_id = nodes.iter().map(|n| n.id).max().unwrap_or(0) as usize;
        let cap = max_id + 1;

        let mut adjacency_out = vec![Vec::new(); cap];
        let mut adjacency_in = vec![Vec::new(); cap];

        for edge in &edges {
            if edge.source_node as usize >= cap || edge.target_node as usize >= cap {
                return Err(GraphError::InvalidEdgeTarget);
            }
            adjacency_out[edge.source_node as usize].push(edge.edge_id);
            adjacency_in[edge.target_node as usize].push(edge.edge_id);
        }

        Ok(Self {
            nodes,
            edges,
            adjacency_out,
            adjacency_in,
        })
    }

    pub fn node(&self, id: u16) -> Result<&NodeDef> {
        self.nodes
            .iter()
            .find(|n| n.id == id)
            .ok_or(GraphError::NodeNotFound(id))
    }

    pub fn edge(&self, id: u16) -> Result<&EdgeDef> {
        self.edges
            .iter()
            .find(|e| e.edge_id == id)
            .ok_or(GraphError::EdgeNotFound(id))
    }

    pub fn outgoing_edges(&self, node_id: u16) -> &[u16] {
        let idx = node_id as usize;
        if idx < self.adjacency_out.len() {
            &self.adjacency_out[idx]
        } else {
            &[]
        }
    }

    pub fn incoming_edges(&self, node_id: u16) -> &[u16] {
        let idx = node_id as usize;
        if idx < self.adjacency_in.len() {
            &self.adjacency_in[idx]
        } else {
            &[]
        }
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn sources(&self) -> Vec<u16> {
        self.nodes
            .iter()
            .filter(|n| n.is_source())
            .map(|n| n.id)
            .collect()
    }

    pub fn sinks(&self) -> Vec<u16> {
        self.nodes
            .iter()
            .filter(|n| n.is_sink())
            .map(|n| n.id)
            .collect()
    }

    pub fn predecessors(&self, node_id: u16) -> Vec<u16> {
        self.incoming_edges(node_id)
            .iter()
            .filter_map(|&eid| {
                self.edges
                    .iter()
                    .find(|e| e.edge_id == eid)
                    .map(|e| e.source_node)
            })
            .collect()
    }

    pub fn successors(&self, node_id: u16) -> Vec<u16> {
        self.outgoing_edges(node_id)
            .iter()
            .filter_map(|&eid| {
                self.edges
                    .iter()
                    .find(|e| e.edge_id == eid)
                    .map(|e| e.target_node)
            })
            .collect()
    }

    pub fn edges_between(&self, from: u16, to: u16) -> Vec<u16> {
        self.edges
            .iter()
            .filter(|e| e.source_node == from && e.target_node == to)
            .map(|e| e.edge_id)
            .collect()
    }
}
