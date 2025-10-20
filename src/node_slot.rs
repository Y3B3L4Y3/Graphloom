use crate::format;

#[derive(Debug, Clone)]
pub struct SlotInput {
    pub slot_id: u16,
    pub data_type: u8,
    pub bound_edge: Option<u16>,
    pub default_offset: u16,
}

#[derive(Debug, Clone)]
pub struct InputSlot {
    pub node_id: u16,
    pub slot_index: u8,
    pub data_type: u8,
    pub cached_ptr: Option<*const u8>,
    pub cached_len: usize,
}

#[derive(Debug, Clone)]
pub struct SlotOutput {
    pub slot_id: u16,
    pub data_type: u8,
    pub buffer: Vec<u8>,
    pub stride: u16,
    pub width: u16,
}

#[derive(Debug, Clone)]
pub struct OutputSlot {
    pub node_id: u16,
    pub slot_index: u8,
    pub data_type: u8,
    pub written: bool,
}

impl SlotInput {
    pub fn new(slot_id: u16, data_type: u8) -> Self {
        Self {
            slot_id,
            data_type,
            bound_edge: None,
            default_offset: 0,
        }
    }

    pub fn bind_edge(&mut self, edge_id: u16) {
        self.bound_edge = Some(edge_id);
    }

    pub fn is_bound(&self) -> bool {
        self.bound_edge.is_some()
    }

    pub fn accepts_type(&self, dtype: u8) -> bool {
        self.data_type == dtype || self.data_type == format::DTYPE_BYTES
    }
}

impl InputSlot {
    pub fn new(node_id: u16, slot_index: u8, data_type: u8) -> Self {
        Self {
            node_id,
            slot_index,
            data_type,
            cached_ptr: None,
            cached_len: 0,
        }
    }

    pub fn cache_data(&mut self, ptr: *const u8, len: usize) {
        self.cached_ptr = Some(ptr);
        self.cached_len = len;
    }

    pub fn invalidate(&mut self) {
        self.cached_ptr = None;
        self.cached_len = 0;
    }

    pub fn read_cached(&self, offset: usize) -> Option<u8> {
        self.cached_ptr.map(|ptr| {
            unsafe { *ptr.add(offset) }
        })
    }
}

impl SlotOutput {
    pub fn new(slot_id: u16, data_type: u8) -> Self {
        Self {
            slot_id,
            data_type,
            buffer: Vec::new(),
            stride: 0,
            width: 0,
        }
    }

    pub fn write_data(&mut self, data: &[u8], stride: u16, width: u16) {
        self.buffer.clear();
        self.buffer.extend_from_slice(data);
        self.stride = stride;
        self.width = width;
    }

    pub fn data_ptr(&self) -> *const u8 {
        self.buffer.as_ptr()
    }

    pub fn data_len(&self) -> usize {
        self.buffer.len()
    }
}

impl OutputSlot {
    pub fn new(node_id: u16, slot_index: u8, data_type: u8) -> Self {
        Self {
            node_id,
            slot_index,
            data_type,
            written: false,
        }
    }

    pub fn mark_written(&mut self) {
        self.written = true;
    }

    pub fn is_ready(&self) -> bool {
        self.written
    }
}
