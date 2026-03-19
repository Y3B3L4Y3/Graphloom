use crate::error::{GraphError, Result};

pub struct ResultCache {
    entries: Vec<CacheEntry>,
    capacity: usize,
    pub capture_count: u32,
}

pub struct CacheEntry {
    pub node_id: u16,
    pub data: Vec<u8>,
    pub generation: u32,
    pub valid: bool,
}

pub struct CachedRef {
    pub node_id: u16,
    pub ptr: *const u8,
    pub len: usize,
    pub gen: u32,
}

pub struct EntryCache {
    pending: Vec<PendingFlush>,
    flush_generation: u32,
}

struct PendingFlush {
    node_id: u16,
    data: Vec<u8>,
    priority: u8,
}

impl ResultCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: Vec::with_capacity(capacity),
            capacity,
            capture_count: 0,
        }
    }

    pub fn get_or_create(&mut self, node_id: u16) -> usize {
        if let Some(idx) = self.entries.iter().position(|e| e.node_id == node_id) {
            return idx;
        }
        self.entries.push(CacheEntry {
            node_id,
            data: Vec::new(),
            generation: 0,
            valid: false,
        });
        self.entries.len() - 1
    }

    pub fn push_result(&mut self, node_id: u16, data: &[u8]) -> usize {
        let idx = self.get_or_create(node_id);
        self.entries[idx].data.extend_from_slice(data);
        self.entries[idx].generation += 1;
        self.entries[idx].valid = true;
        idx
    }

    pub fn capture_ref(&mut self, node_id: u16) -> Result<CachedRef> {
        let entry = self
            .entries
            .iter()
            .find(|e| e.node_id == node_id && e.valid)
            .ok_or(GraphError::NodeNotFound(node_id))?;
        let r = CachedRef {
            node_id,
            ptr: entry.data.as_ptr(),
            len: entry.data.len(),
            gen: entry.generation,
        };
        self.capture_count += 1;
        Ok(r)
    }

    pub fn safe_snapshot(&self, node_id: u16) -> Option<(u8, u8, u32)> {
        let entry = self.entries.iter().find(|e| e.node_id == node_id && e.valid)?;
        if entry.data.is_empty() {
            return None;
        }
        let first = entry.data[0];
        let last = entry.data[entry.data.len() - 1];
        Some((first, last, entry.generation))
    }

    pub fn invalidate(&mut self, node_id: u16) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.node_id == node_id) {
            entry.valid = false;
            entry.data.clear();
            entry.generation += 1;
        }
    }

    pub fn clear_all(&mut self) {
        for entry in &mut self.entries {
            entry.valid = false;
            entry.data.clear();
            entry.generation += 1;
        }
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn valid_count(&self) -> usize {
        self.entries.iter().filter(|e| e.valid).count()
    }

    pub fn total_bytes(&self) -> usize {
        self.entries.iter().map(|e| e.data.len()).sum()
    }

    pub fn compact(&mut self) {
        self.entries.retain(|e| e.valid);
    }

    pub fn entry_generation(&self, node_id: u16) -> Option<u32> {
        self.entries
            .iter()
            .find(|e| e.node_id == node_id)
            .map(|e| e.generation)
    }
}

impl CachedRef {
    pub fn read_byte(&self, offset: usize) -> u8 {
        unsafe { *self.ptr.add(offset) }
    }

    pub fn read_slice(&self, offset: usize, len: usize) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr.add(offset), len) }
    }

    pub fn is_valid_for(&self, gen: u32) -> bool {
        self.gen == gen
    }
}

impl EntryCache {
    pub fn new() -> Self {
        Self {
            pending: Vec::new(),
            flush_generation: 0,
        }
    }

    pub fn enqueue(&mut self, node_id: u16, data: &[u8], priority: u8) {
        self.pending.push(PendingFlush {
            node_id,
            data: data.to_vec(),
            priority,
        });
    }

    pub fn flush_to(&mut self, cache: &mut ResultCache) -> usize {
        self.pending.sort_by(|a, b| b.priority.cmp(&a.priority));
        let count = self.pending.len();
        for entry in self.pending.drain(..) {
            cache.push_result(entry.node_id, &entry.data);
        }
        self.flush_generation += 1;
        count
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    pub fn generation(&self) -> u32 {
        self.flush_generation
    }
}

unsafe impl Send for CachedRef {}

