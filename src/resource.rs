use crate::error::{GraphError, Result};
use crate::reader::BinaryReader;

pub struct ResourceTable {
    entries: Vec<ResourceEntry>,
}

struct ResourceEntry {
    id: u16,
    kind: u8,
    data: Vec<u8>,
}

pub const RES_BUFFER: u8 = 0x00;
pub const RES_STRING: u8 = 0x01;
pub const RES_TABLE: u8 = 0x02;

impl ResourceTable {
    pub fn parse(reader: &mut BinaryReader) -> Result<Self> {
        let count = reader.read_u16()?;
        let mut entries = Vec::with_capacity(count as usize);

        for _ in 0..count {
            let id = reader.read_u16()?;
            let kind = reader.read_u8()?;
            let len = reader.read_u16()?;
            let data = reader.read_bytes(len as usize)?.to_vec();
            entries.push(ResourceEntry { id, kind, data });
        }

        Ok(Self { entries })
    }

    pub fn empty() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn get(&self, id: u16) -> Result<&[u8]> {
        self.entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.data.as_slice())
            .ok_or(GraphError::ResourceNotFound(id))
    }

    pub fn get_kind(&self, id: u16) -> Option<u8> {
        self.entries.iter().find(|e| e.id == id).map(|e| e.kind)
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    pub fn ids(&self) -> Vec<u16> {
        self.entries.iter().map(|e| e.id).collect()
    }

    pub fn total_bytes(&self) -> usize {
        self.entries.iter().map(|e| e.data.len()).sum()
    }


    pub fn has_resource(&self, id: u16) -> bool {
        self.entries.iter().any(|r| r.id == id)
    }
}
