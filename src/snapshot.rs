use crate::cache::ResultCache;
use crate::error::{GraphError, Result};
use crate::node::NodeState;
use crate::slot_cache::SlotCache;

pub struct VmSnapshot {
    header: SnapshotHeader,
    node_states: Vec<NodeStateSnapshot>,
    cache_entries: Vec<CacheSnapshot>,
    slot_entries: Vec<SlotSnapshot>,
    metadata: SnapshotMetadata,
}

struct SnapshotHeader {
    version: u16,
    node_count: u16,
    cache_count: u16,
    slot_count: u16,
    pc: u32,
    generation: u32,
    flags: u32,
}

struct NodeStateSnapshot {
    node_id: u16,
    generation: u32,
    evaluated: bool,
    output_data: Vec<u8>,
    output_stride: u16,
    output_width: u16,
    output_rows: u16,
}

struct CacheSnapshot {
    node_id: u16,
    generation: u32,
    valid: bool,
    data: Vec<u8>,
}

struct SlotSnapshot {
    node_id: u16,
    slot_index: u8,
    generation: u32,
    data: Vec<u8>,
}

pub struct SnapshotMetadata {
    pub created_at: u64,
    pub graph_hash: u64,
    pub instruction_count: u32,
    pub total_bytes: usize,
}

pub struct SnapshotBuilder {
    buffer: Vec<u8>,
    position: usize,
}

pub struct SnapshotReader {
    data: Vec<u8>,
    position: usize,
}

impl VmSnapshot {
    pub fn capture(
        node_states: &[NodeState],
        cache: &ResultCache,
        slot_cache: &SlotCache,
        pc: usize,
        generation: u32,
    ) -> Self {
        let node_snapshots: Vec<NodeStateSnapshot> = node_states
            .iter()
            .map(|ns| NodeStateSnapshot {
                node_id: ns.node_id,
                generation: ns.generation,
                evaluated: ns.evaluated,
                output_data: ns.output_data.clone(),
                output_stride: ns.output_stride,
                output_width: ns.output_width,
                output_rows: ns.output_rows,
            })
            .collect();

        let cache_count = cache.entry_count() as u16;
        let slot_count = slot_cache.entry_count() as u16;

        let total_bytes = node_snapshots.iter().map(|n| n.output_data.len()).sum::<usize>()
            + cache.total_bytes()
            + slot_cache.total_cached();

        Self {
            header: SnapshotHeader {
                version: 1,
                node_count: node_states.len() as u16,
                cache_count,
                slot_count,
                pc: pc as u32,
                generation,
                flags: 0,
            },
            node_states: node_snapshots,
            cache_entries: Vec::new(),
            slot_entries: Vec::new(),
            metadata: SnapshotMetadata {
                created_at: 0,
                graph_hash: 0,
                instruction_count: 0,
                total_bytes,
            },
        }
    }

    pub fn serialize(&self) -> Vec<u8> {
        let mut builder = SnapshotBuilder::new();

        builder.write_u16(self.header.version);
        builder.write_u16(self.header.node_count);
        builder.write_u16(self.header.cache_count);
        builder.write_u16(self.header.slot_count);
        builder.write_u32(self.header.pc);
        builder.write_u32(self.header.generation);
        builder.write_u32(self.header.flags);

        for ns in &self.node_states {
            builder.write_u16(ns.node_id);
            builder.write_u32(ns.generation);
            builder.write_u8(if ns.evaluated { 1 } else { 0 });
            builder.write_u16(ns.output_stride);
            builder.write_u16(ns.output_width);
            builder.write_u16(ns.output_rows);
            builder.write_u32(ns.output_data.len() as u32);
            builder.write_bytes(&ns.output_data);
        }

        for ce in &self.cache_entries {
            builder.write_u16(ce.node_id);
            builder.write_u32(ce.generation);
            builder.write_u8(if ce.valid { 1 } else { 0 });
            builder.write_u32(ce.data.len() as u32);
            builder.write_bytes(&ce.data);
        }

        for se in &self.slot_entries {
            builder.write_u16(se.node_id);
            builder.write_u8(se.slot_index);
            builder.write_u32(se.generation);
            builder.write_u32(se.data.len() as u32);
            builder.write_bytes(&se.data);
        }

        builder.finish()
    }

    pub fn deserialize(data: &[u8]) -> Result<Self> {
        let mut reader = SnapshotReader::new(data);

        let version = reader.read_u16()?;
        if version != 1 {
            return Err(GraphError::InvalidFormat);
        }

        let node_count = reader.read_u16()?;
        let cache_count = reader.read_u16()?;
        let slot_count = reader.read_u16()?;
        let pc = reader.read_u32()?;
        let generation = reader.read_u32()?;
        let flags = reader.read_u32()?;

        let mut node_states = Vec::with_capacity(node_count as usize);
        for _ in 0..node_count {
            let node_id = reader.read_u16()?;
            let gen = reader.read_u32()?;
            let evaluated = reader.read_u8()? != 0;
            let stride = reader.read_u16()?;
            let width = reader.read_u16()?;
            let rows = reader.read_u16()?;
            let data_len = reader.read_u32()? as usize;
            let output_data = reader.read_bytes(data_len)?;

            node_states.push(NodeStateSnapshot {
                node_id,
                generation: gen,
                evaluated,
                output_data,
                output_stride: stride,
                output_width: width,
                output_rows: rows,
            });
        }

        let mut cache_entries = Vec::with_capacity(cache_count as usize);
        for _ in 0..cache_count {
            let node_id = reader.read_u16()?;
            let gen = reader.read_u32()?;
            let valid = reader.read_u8()? != 0;
            let data_len = reader.read_u32()? as usize;
            let data = reader.read_bytes(data_len)?;
            cache_entries.push(CacheSnapshot {
                node_id,
                generation: gen,
                valid,
                data,
            });
        }

        let mut slot_entries = Vec::with_capacity(slot_count as usize);
        for _ in 0..slot_count {
            let node_id = reader.read_u16()?;
            let slot_index = reader.read_u8()?;
            let gen = reader.read_u32()?;
            let data_len = reader.read_u32()? as usize;
            let data = reader.read_bytes(data_len)?;
            slot_entries.push(SlotSnapshot {
                node_id,
                slot_index,
                generation: gen,
                data,
            });
        }

        let total_bytes = node_states.iter().map(|n| n.output_data.len()).sum::<usize>()
            + cache_entries.iter().map(|c| c.data.len()).sum::<usize>()
            + slot_entries.iter().map(|s| s.data.len()).sum::<usize>();

        Ok(Self {
            header: SnapshotHeader {
                version,
                node_count,
                cache_count,
                slot_count,
                pc,
                generation,
                flags,
            },
            node_states,
            cache_entries,
            slot_entries,
            metadata: SnapshotMetadata {
                created_at: 0,
                graph_hash: 0,
                instruction_count: 0,
                total_bytes,
            },
        })
    }

    pub fn node_count(&self) -> usize {
        self.node_states.len()
    }

    pub fn total_bytes(&self) -> usize {
        self.metadata.total_bytes
    }

    pub fn pc(&self) -> usize {
        self.header.pc as usize
    }

    pub fn generation(&self) -> u32 {
        self.header.generation
    }
}

impl SnapshotBuilder {
    fn new() -> Self {
        Self {
            buffer: Vec::with_capacity(4096),
            position: 0,
        }
    }

    fn write_u8(&mut self, val: u8) {
        self.buffer.push(val);
        self.position += 1;
    }

    fn write_u16(&mut self, val: u16) {
        self.buffer.extend_from_slice(&val.to_le_bytes());
        self.position += 2;
    }

    fn write_u32(&mut self, val: u32) {
        self.buffer.extend_from_slice(&val.to_le_bytes());
        self.position += 4;
    }

    fn write_bytes(&mut self, data: &[u8]) {
        self.buffer.extend_from_slice(data);
        self.position += data.len();
    }

    fn finish(self) -> Vec<u8> {
        self.buffer
    }
}

impl SnapshotReader {
    fn new(data: &[u8]) -> Self {
        Self {
            data: data.to_vec(),
            position: 0,
        }
    }

    fn read_u8(&mut self) -> Result<u8> {
        if self.position >= self.data.len() {
            return Err(GraphError::UnexpectedEof);
        }
        let val = self.data[self.position];
        self.position += 1;
        Ok(val)
    }

    fn read_u16(&mut self) -> Result<u16> {
        if self.position + 2 > self.data.len() {
            return Err(GraphError::UnexpectedEof);
        }
        let val = u16::from_le_bytes([self.data[self.position], self.data[self.position + 1]]);
        self.position += 2;
        Ok(val)
    }

    fn read_u32(&mut self) -> Result<u32> {
        if self.position + 4 > self.data.len() {
            return Err(GraphError::UnexpectedEof);
        }
        let val = u32::from_le_bytes([
            self.data[self.position],
            self.data[self.position + 1],
            self.data[self.position + 2],
            self.data[self.position + 3],
        ]);
        self.position += 4;
        Ok(val)
    }

    fn read_bytes(&mut self, len: usize) -> Result<Vec<u8>> {
        if self.position + len > self.data.len() {
            return Err(GraphError::UnexpectedEof);
        }
        let data = self.data[self.position..self.position + len].to_vec();
        self.position += len;
        Ok(data)
    }
}
