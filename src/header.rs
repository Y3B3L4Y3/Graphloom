use crate::error::{GraphError, Result};
use crate::format;
use crate::reader::BinaryReader;

#[derive(Debug)]
pub struct Header {
    pub version: u16,
    pub flags: u16,
    pub node_section_offset: u32,
    pub edge_section_offset: u32,
    pub value_pool_offset: u32,
    pub schedule_offset: u32,
    pub resource_offset: u32,
    pub total_size: u32,
}

impl Header {
    pub fn parse(reader: &mut BinaryReader) -> Result<Self> {
        if reader.remaining() < format::HEADER_SIZE {
            return Err(GraphError::TruncatedHeader);
        }

        let magic = reader.read_bytes(4)?;
        if magic != format::MAGIC {
            return Err(GraphError::InvalidMagic);
        }

        let version = reader.read_u16()?;
        if version != format::VERSION {
            return Err(GraphError::UnsupportedVersion(version));
        }

        let flags = reader.read_u16()?;
        let node_section_offset = reader.read_u32()?;
        let edge_section_offset = reader.read_u32()?;
        let value_pool_offset = reader.read_u32()?;
        let schedule_offset = reader.read_u32()?;
        let resource_offset = reader.read_u32()?;
        let total_size = reader.read_u32()?;

        if total_size as usize > reader.total_len() {
            return Err(GraphError::TruncatedHeader);
        }

        Ok(Self {
            version,
            flags,
            node_section_offset,
            edge_section_offset,
            value_pool_offset,
            schedule_offset,
            resource_offset,
            total_size,
        })
    }

    pub fn has_resources(&self) -> bool {
        self.resource_offset > 0
    }

    pub fn has_schedule(&self) -> bool {
        self.schedule_offset > 0
    }

    pub fn flag_streaming(&self) -> bool {
        self.flags & 0x01 != 0
    }

    pub fn flag_cached(&self) -> bool {
        self.flags & 0x02 != 0
    }

    pub fn flag_stateful(&self) -> bool {
        self.flags & 0x04 != 0
    }
}
