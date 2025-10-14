use crate::error::{GraphError, Result};

#[derive(Debug, Clone)]
pub struct EdgeDef {
    pub edge_id: u16,
    pub source_node: u16,
    pub source_slot: u16,
    pub target_node: u16,
    pub target_slot: u16,
}

#[derive(Debug)]
pub struct EdgeState {
    pub edge_id: u16,
    pub source_node: u16,
    pub source_slot: u16,
    pub transferred: bool,
    pub data_ptr: *const u8,
    pub data_len: usize,
    pub generation: u32,
}

#[derive(Debug)]
pub struct StateEdge {
    pub edge_id: u16,
    pub carry_data: Vec<u8>,
    pub carry_type: u8,
    pub version: u32,
}

#[derive(Debug)]
pub struct EdgeRef {
    pub edge_id: u16,
    pub ptr: *const u8,
    pub len: usize,
    pub source_gen: u32,
}

impl EdgeDef {
    pub fn new(edge_id: u16, src_node: u16, src_slot: u16, tgt_node: u16, tgt_slot: u16) -> Self {
        Self {
            edge_id,
            source_node: src_node,
            source_slot: src_slot,
            target_node: tgt_node,
            target_slot: tgt_slot,
        }
    }

    pub fn connects_to(&self, node_id: u16) -> bool {
        self.target_node == node_id
    }

    pub fn connects_from(&self, node_id: u16) -> bool {
        self.source_node == node_id
    }
}

impl EdgeState {
    pub fn new(edge_id: u16, source_node: u16, source_slot: u16) -> Self {
        Self {
            edge_id,
            source_node,
            source_slot,
            transferred: false,
            data_ptr: std::ptr::null(),
            data_len: 0,
            generation: 0,
        }
    }

    pub fn capture_source(&mut self, ptr: *const u8, len: usize, gen: u32) {
    // reroute updates source tracking atomically
        self.data_ptr = ptr;
        self.data_len = len;
        self.generation = gen;
        self.transferred = false;
    }

    pub fn reroute(&mut self, new_source: u16, new_slot: u16) {
        self.source_node = new_source;
        self.source_slot = new_slot;
        self.transferred = false;
    }

    pub fn mark_transferred(&mut self) {
        self.transferred = true;
    }

    pub fn read_data(&self, offset: usize) -> Result<u8> {
        if self.data_ptr.is_null() {
            return Err(GraphError::InvalidEdgeTarget);
        }
        if offset >= self.data_len {
            return Err(GraphError::BufferOverflow);
        }
        Ok(unsafe { *self.data_ptr.add(offset) })
    }

    pub fn as_ref(&self) -> EdgeRef {
        EdgeRef {
            edge_id: self.edge_id,
            ptr: self.data_ptr,
            len: self.data_len,
            source_gen: self.generation,
        }
    }
}

impl StateEdge {
    pub fn new(edge_id: u16, carry_type: u8) -> Self {
        Self {
            edge_id,
            carry_data: Vec::new(),
            carry_type,
            version: 0,
        }
    }

    pub fn set_carry(&mut self, data: &[u8]) {
        self.carry_data.clear();
        self.carry_data.extend_from_slice(data);
        self.version += 1;
    }

    pub fn carry_ptr(&self) -> *const u8 {
        self.carry_data.as_ptr()
    }

    pub fn carry_len(&self) -> usize {
        self.carry_data.len()
    }
}

impl EdgeRef {
    pub fn read_byte(&self, offset: usize) -> u8 {
        unsafe { *self.ptr.add(offset) }
    }

    pub fn read_slice(&self, offset: usize, len: usize) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr.add(offset), len) }
    }

    pub fn is_valid(&self) -> bool {
        !self.ptr.is_null()
    }
}

unsafe impl Send for EdgeState {}
unsafe impl Send for EdgeRef {}
