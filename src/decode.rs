use crate::edge::EdgeDef;
use crate::error::{GraphError, Result};
use crate::format;
use crate::graph::Graph;
use crate::header::Header;
use crate::node::{NodeDef, SlotDef};
use crate::reader::BinaryReader;
use crate::resource::ResourceTable;
use crate::schedule::Schedule;
use crate::value_pool::ValuePool;

pub struct DecodedGraph {
    pub graph: Graph,
    pub value_pool: ValuePool,
    pub schedule: Schedule,
    pub resources: ResourceTable,
    pub header: Header,
}

pub fn decode(data: &[u8]) -> Result<DecodedGraph> {
    let mut reader = BinaryReader::new(data);
    let header = Header::parse(&mut reader)?;

    reader.seek(header.node_section_offset as usize)?;
    let nodes = decode_nodes(&mut reader)?;

    reader.seek(header.edge_section_offset as usize)?;
    let edges = decode_edges(&mut reader)?;

    let value_pool = if header.value_pool_offset > 0 {
        reader.seek(header.value_pool_offset as usize)?;
        ValuePool::parse(&mut reader)?
    } else {
        ValuePool::empty()
    };

    let schedule = if header.has_schedule() {
        reader.seek(header.schedule_offset as usize)?;
        Schedule::parse(&mut reader)?
    } else {
        Schedule {
            instructions: Vec::new(),
            step_count: 0,
        }
    };

    let resources = if header.has_resources() {
        reader.seek(header.resource_offset as usize)?;
        ResourceTable::parse(&mut reader)?
    } else {
        ResourceTable::empty()
    };

    let graph = Graph::new(nodes, edges)?;

    Ok(DecodedGraph {
        graph,
        value_pool,
        schedule,
        resources,
        header,
    })
}

fn decode_nodes(reader: &mut BinaryReader) -> Result<Vec<NodeDef>> {
    let node_count = reader.read_u16()?;
    if node_count > format::MAX_NODES {
        return Err(GraphError::TruncatedSection("too many nodes"));
    }

    let mut nodes = Vec::with_capacity(node_count as usize);
    for _ in 0..node_count {
        let id = reader.read_u16()?;
        let node_type = reader.read_u8()?;

        if node_type > format::NODE_STATE {
            return Err(GraphError::InvalidNodeType(node_type));
        }

        let slot_count = reader.read_u8()?;
        let param_offset = reader.read_u16()?;
        let param_length = reader.read_u16()?;

        let mut slots = Vec::with_capacity(slot_count as usize);
        for _ in 0..slot_count {
            let slot_type = reader.read_u8()?;
            if slot_type > format::SLOT_OUTPUT {
                return Err(GraphError::InvalidSlotType(slot_type));
            }
            let data_type = reader.read_u8()?;
            if data_type > format::DTYPE_BUFFER {
                return Err(GraphError::InvalidDataType(data_type));
            }
            let slot_id = reader.read_u16()?;

            slots.push(SlotDef {
                slot_id,
                slot_type,
                data_type,
            });
        }

        nodes.push(NodeDef {
            id,
            node_type,
            slots,
            param_offset,
            param_length,
        });
    }

    Ok(nodes)
}

fn decode_edges(reader: &mut BinaryReader) -> Result<Vec<EdgeDef>> {
    let edge_count = reader.read_u16()?;
    if edge_count > format::MAX_EDGES {
        return Err(GraphError::TruncatedSection("too many edges"));
    }

    let mut edges = Vec::with_capacity(edge_count as usize);
    for i in 0..edge_count {
        let source_node = reader.read_u16()?;
        let source_slot = reader.read_u16()?;
        let target_node = reader.read_u16()?;
        let target_slot = reader.read_u16()?;

        edges.push(EdgeDef::new(i, source_node, source_slot, target_node, target_slot));
    }

    Ok(edges)
}
