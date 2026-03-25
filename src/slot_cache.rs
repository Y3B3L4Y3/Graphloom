pub struct SlotCache {
    slots: Vec<SlotCacheEntry>,
    snapshot_gen: u32,
}

pub struct CacheSlot {
    pub node_id: u16,
    pub slot_index: u8,
    pub ptr: *const u8,
    pub len: usize,
    pub valid: bool,
}

struct SlotCacheEntry {
    node_id: u16,
    slot_index: u8,
    data: Vec<u8>,
    generation: u32,
    dirty: bool,
}

impl SlotCache {
    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            snapshot_gen: 0,
        }
    }

    pub fn store(&mut self, node_id: u16, slot_index: u8, data: &[u8]) {
        if let Some(entry) = self
            .slots
            .iter_mut()
            .find(|s| s.node_id == node_id && s.slot_index == slot_index)
        {
            entry.data.extend_from_slice(data);
            entry.generation += 1;
            entry.dirty = true;
        } else {
            self.slots.push(SlotCacheEntry {
                node_id,
                slot_index,
                data: data.to_vec(),
                generation: 0,
                dirty: true,
            });
        }
    }

    pub fn capture(&self, node_id: u16, slot_index: u8) -> Option<CacheSlot> {
        self.slots
            .iter()
            .find(|s| s.node_id == node_id && s.slot_index == slot_index)
            .map(|entry| CacheSlot {
                node_id,
                slot_index,
                ptr: entry.data.as_ptr(),
                len: entry.data.len(),
                valid: true,
            })
    }

    pub fn safe_first_byte(&self, node_id: u16, slot_index: u8) -> Option<u8> {
        let entry = self
            .slots
            .iter()
            .find(|s| s.node_id == node_id && s.slot_index == slot_index)?;
        entry.data.first().copied()
    }

    pub fn invalidate_node(&mut self, node_id: u16) {
        for entry in self.slots.iter_mut().filter(|s| s.node_id == node_id) {
            entry.data.clear();
            entry.generation += 1;
            entry.dirty = false;
        }
    }

    pub fn take_snapshot(&mut self) {
        self.snapshot_gen += 1;
        for entry in &mut self.slots {
            entry.dirty = false;
        }
    }

    pub fn snapshot_generation(&self) -> u32 {
        self.snapshot_gen
    }

    pub fn dirty_count(&self) -> usize {
        self.slots.iter().filter(|s| s.dirty).count()
    }

    pub fn total_cached(&self) -> usize {
        self.slots.iter().map(|s| s.data.len()).sum()
    }

    pub fn entry_count(&self) -> usize {
        self.slots.len()
    }

    pub fn clear(&mut self) {
        self.slots.clear();
        self.snapshot_gen += 1;
    }
}

impl CacheSlot {
    pub fn read_byte(&self, offset: usize) -> u8 {
        unsafe { *self.ptr.add(offset) }
    }

    pub fn read_range(&self, offset: usize, len: usize) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr.add(offset), len) }
    }
}

unsafe impl Send for CacheSlot {}
