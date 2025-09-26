use crate::format;

pub struct GraphBuilder {
    nodes_section: Vec<u8>,
    edges_section: Vec<u8>,
    value_pool: Vec<u8>,
    schedule_section: Vec<u8>,
    resource_section: Vec<u8>,
    node_count: u16,
    edge_count: u16,
    schedule_count: u16,
    resource_count: u16,
    flags: u16,
}

impl GraphBuilder {
    pub fn new() -> Self {
        Self {
            nodes_section: Vec::new(),
            edges_section: Vec::new(),
            value_pool: Vec::new(),
            schedule_section: Vec::new(),
            resource_section: Vec::new(),
            node_count: 0,
            edge_count: 0,
            schedule_count: 0,
            resource_count: 0,
            flags: 0,
        }
    }

    pub fn set_flags(&mut self, flags: u16) {
        self.flags = flags;
    }

    pub fn add_value_pool_data(&mut self, data: &[u8]) -> u16 {
        let offset = self.value_pool.len() as u16;
        self.value_pool.extend_from_slice(data);
        offset
    }

    pub fn add_node(
        &mut self,
        id: u16,
        node_type: u8,
        param_offset: u16,
        param_length: u16,
        slots: &[(u8, u8, u16)],
    ) {
        self.nodes_section.extend_from_slice(&id.to_le_bytes());
        self.nodes_section.push(node_type);
        self.nodes_section.push(slots.len() as u8);
        self.nodes_section.extend_from_slice(&param_offset.to_le_bytes());
        self.nodes_section.extend_from_slice(&param_length.to_le_bytes());

        for &(slot_type, data_type, slot_id) in slots {
            self.nodes_section.push(slot_type);
            self.nodes_section.push(data_type);
            self.nodes_section.extend_from_slice(&slot_id.to_le_bytes());
        }

        self.node_count += 1;
    }

    pub fn add_edge(&mut self, src_node: u16, src_slot: u16, tgt_node: u16, tgt_slot: u16) {
        self.edges_section.extend_from_slice(&src_node.to_le_bytes());
        self.edges_section.extend_from_slice(&src_slot.to_le_bytes());
        self.edges_section.extend_from_slice(&tgt_node.to_le_bytes());
        self.edges_section.extend_from_slice(&tgt_slot.to_le_bytes());
        self.edge_count += 1;
    }

    pub fn add_instruction(&mut self, opcode: u8, operands: &[u16]) {
        self.schedule_section.push(opcode);
        self.schedule_section.push(operands.len() as u8);
        for &op in operands {
            self.schedule_section.extend_from_slice(&op.to_le_bytes());
        }
        self.schedule_count += 1;
    }

    pub fn add_resource(&mut self, id: u16, kind: u8, data: &[u8]) {
        self.resource_section.extend_from_slice(&id.to_le_bytes());
        self.resource_section.push(kind);
        self.resource_section
            .extend_from_slice(&(data.len() as u16).to_le_bytes());
        self.resource_section.extend_from_slice(data);
        self.resource_count += 1;
    }

    pub fn build(&self) -> Vec<u8> {
        let mut out = Vec::new();

        let node_sec_off = format::HEADER_SIZE as u32;
        let node_sec_len = 2 + self.nodes_section.len();

        let edge_sec_off = node_sec_off + node_sec_len as u32;
        let edge_sec_len = 2 + self.edges_section.len();

        let vp_off = edge_sec_off + edge_sec_len as u32;
        let vp_len = 4 + self.value_pool.len();

        let sched_off = if self.schedule_count > 0 {
            vp_off + vp_len as u32
        } else {
            0
        };
        let sched_len = if self.schedule_count > 0 {
            2 + self.schedule_section.len()
        } else {
            0
        };

        let res_off = if self.resource_count > 0 {
            if sched_off > 0 {
                sched_off + sched_len as u32
            } else {
                vp_off + vp_len as u32
            }
        } else {
            0
        };
        let res_len = if self.resource_count > 0 {
            2 + self.resource_section.len()
        } else {
            0
        };

        let total_size = format::HEADER_SIZE
            + node_sec_len
            + edge_sec_len
            + vp_len
            + sched_len
            + res_len;

        out.extend_from_slice(format::MAGIC);
        out.extend_from_slice(&format::VERSION.to_le_bytes());
        out.extend_from_slice(&self.flags.to_le_bytes());
        out.extend_from_slice(&node_sec_off.to_le_bytes());
        out.extend_from_slice(&edge_sec_off.to_le_bytes());
        out.extend_from_slice(&vp_off.to_le_bytes());
        out.extend_from_slice(&sched_off.to_le_bytes());
        out.extend_from_slice(&res_off.to_le_bytes());
        out.extend_from_slice(&(total_size as u32).to_le_bytes());

        out.extend_from_slice(&self.node_count.to_le_bytes());
        out.extend_from_slice(&self.nodes_section);

        out.extend_from_slice(&self.edge_count.to_le_bytes());
        out.extend_from_slice(&self.edges_section);

        out.extend_from_slice(&(self.value_pool.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.value_pool);

        if self.schedule_count > 0 {
            out.extend_from_slice(&self.schedule_count.to_le_bytes());
            out.extend_from_slice(&self.schedule_section);
        }

        if self.resource_count > 0 {
            out.extend_from_slice(&self.resource_count.to_le_bytes());
            out.extend_from_slice(&self.resource_section);
        }

        out
    }
}
