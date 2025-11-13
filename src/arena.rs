use crate::error::{GraphError, Result};
use crate::format;

pub struct Arena {
    blocks: Vec<ArenaBlock>,
    active: usize,
    total_allocated: usize,
}

struct ArenaBlock {
    data: Vec<u8>,
    used: usize,
}

pub struct ArenaSlice {
    pub ptr: *mut u8,
    pub len: usize,
    pub block_id: usize,
}

impl Arena {
    pub fn new() -> Self {
        Self {
            blocks: Vec::new(),
            active: 0,
            total_allocated: 0,
        }
    }

    pub fn schedule_alloc(&mut self, node_count: u16, stride: u16) -> Result<ArenaSlice> {
        let total = format::entry_block_size(node_count, stride) as usize;
        self.alloc_raw(total)
    }

    pub fn alloc_raw(&mut self, size: usize) -> Result<ArenaSlice> {
        if size == 0 {
            return Err(GraphError::ArenaExhausted);
        }

        if let Some(block) = self.blocks.get_mut(self.active) {
            if block.used + size <= block.data.len() {
                let ptr = unsafe { block.data.as_mut_ptr().add(block.used) };
                let slice = ArenaSlice {
                    ptr,
                    len: size,
                    block_id: self.active,
                };
                block.used += size;
                return Ok(slice);
            }
        }

        let cap = size.max(4096);
        let mut data = vec![0u8; cap];
        let ptr = data.as_mut_ptr();
        let block_id = self.blocks.len();
        self.blocks.push(ArenaBlock {
            data,
            used: size,
        });
        self.active = block_id;
        self.total_allocated += cap;

        Ok(ArenaSlice {
            ptr,
            len: size,
            block_id,
        })
    }

    pub fn write_at(&mut self, slice: &ArenaSlice, offset: usize, data: &[u8]) {
        unsafe {
            let dst = slice.ptr.add(offset);
            std::ptr::copy_nonoverlapping(data.as_ptr(), dst, data.len());
        }
    }

    pub fn read_at(&self, slice: &ArenaSlice, offset: usize, len: usize) -> &[u8] {
        unsafe { std::slice::from_raw_parts(slice.ptr.add(offset), len) }
    }

    pub fn total_allocated(&self) -> usize {
        self.total_allocated
    }

    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }

    pub fn active_block_remaining(&self) -> usize {
        self.blocks
            .get(self.active)
            .map(|b| b.data.len() - b.used)
            .unwrap_or(0)
    }

    pub fn reset(&mut self) {
        for block in &mut self.blocks {
            block.used = 0;
        }
        self.active = 0;
    }
}

impl ArenaSlice {
    pub fn write_u8(&self, offset: usize, val: u8) {
        unsafe {
            *self.ptr.add(offset) = val;
        }
    }

    pub fn write_u16(&self, offset: usize, val: u16) {
        let bytes = val.to_le_bytes();
        unsafe {
            *self.ptr.add(offset) = bytes[0];
            *self.ptr.add(offset + 1) = bytes[1];
        }
    }

    pub fn write_u32(&self, offset: usize, val: u32) {
        let bytes = val.to_le_bytes();
        unsafe {
            *self.ptr.add(offset) = bytes[0];
            *self.ptr.add(offset + 1) = bytes[1];
            *self.ptr.add(offset + 2) = bytes[2];
            *self.ptr.add(offset + 3) = bytes[3];
        }
    }

    pub fn read_u8(&self, offset: usize) -> u8 {
        unsafe { *self.ptr.add(offset) }
    }

    pub fn read_u16(&self, offset: usize) -> u16 {
        unsafe {
            let lo = *self.ptr.add(offset);
            let hi = *self.ptr.add(offset + 1);
            u16::from_le_bytes([lo, hi])
        }
    }
}

unsafe impl Send for ArenaSlice {}
