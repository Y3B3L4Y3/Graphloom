use crate::error::{GraphError, Result};
use crate::reader::BinaryReader;

pub struct ValuePool {
    data: Vec<u8>,
}

impl ValuePool {
    pub fn parse(reader: &mut BinaryReader) -> Result<Self> {
        let pool_size = reader.read_u32()?;
        if pool_size > crate::format::MAX_VALUE_POOL {
            return Err(GraphError::TruncatedSection("value pool too large"));
        }
        let bytes = reader.read_bytes(pool_size as usize)?;
        Ok(Self {
            data: bytes.to_vec(),
        })
    }

    pub fn empty() -> Self {
        Self { data: Vec::new() }
    }

    pub fn read_u8(&self, offset: u16) -> Result<u8> {
        let off = offset as usize;
        if off >= self.data.len() {
            return Err(GraphError::InvalidParameter);
        }
        Ok(self.data[off])
    }

    pub fn read_u16(&self, offset: u16) -> Result<u16> {
        let off = offset as usize;
        if off + 2 > self.data.len() {
            return Err(GraphError::InvalidParameter);
        }
        Ok(u16::from_le_bytes([self.data[off], self.data[off + 1]]))
    }

    pub fn read_u32(&self, offset: u16) -> Result<u32> {
        let off = offset as usize;
        if off + 4 > self.data.len() {
            return Err(GraphError::InvalidParameter);
        }
        Ok(u32::from_le_bytes([
            self.data[off],
            self.data[off + 1],
            self.data[off + 2],
            self.data[off + 3],
        ]))
    }

    pub fn read_f32(&self, offset: u16) -> Result<f32> {
        let bits = self.read_u32(offset)?;
        Ok(f32::from_bits(bits))
    }

    pub fn read_i32(&self, offset: u16) -> Result<i32> {
        let off = offset as usize;
        if off + 4 > self.data.len() {
            return Err(GraphError::InvalidParameter);
        }
        Ok(i32::from_le_bytes([
            self.data[off],
            self.data[off + 1],
            self.data[off + 2],
            self.data[off + 3],
        ]))
    }

    pub fn read_bytes(&self, offset: u16, len: u16) -> Result<&[u8]> {
        let off = offset as usize;
        let l = len as usize;
        if off + l > self.data.len() {
            return Err(GraphError::InvalidParameter);
        }
        Ok(&self.data[off..off + l])
    }

    pub fn size(&self) -> usize {
        self.data.len()
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }

    pub fn raw_data(&self) -> &[u8] {
        &self.data
    }
}
