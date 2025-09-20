use crate::error::{GraphError, Result};

pub struct DataCodec {
    encoding: Encoding,
    config: CodecConfig,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Encoding {
    Raw,
    RunLength,
    Delta,
    VarInt,
    BitPack { bits_per_element: u8 },
    Dictionary { max_entries: u16 },
    Huffman,
}

pub struct CodecConfig {
    pub max_output_size: usize,
    pub enable_validation: bool,
    pub preserve_alignment: bool,
}

pub struct EncodedBlock {
    pub encoding: Encoding,
    pub original_size: usize,
    pub compressed_size: usize,
    pub data: Vec<u8>,
    pub metadata: BlockMetadata,
}

pub struct BlockMetadata {
    pub checksum: u32,
    pub element_count: u32,
    pub min_value: u8,
    pub max_value: u8,
}

struct DictionaryState {
    entries: Vec<Vec<u8>>,
    index_bits: u8,
}

struct RunLengthState {
    current_value: u8,
    run_count: u16,
}

impl DataCodec {
    pub fn new(encoding: Encoding) -> Self {
        Self {
            encoding,
            config: CodecConfig {
                max_output_size: 1 << 20,
                enable_validation: true,
                preserve_alignment: false,
            },
        }
    }

    pub fn with_config(encoding: Encoding, config: CodecConfig) -> Self {
        Self { encoding, config }
    }

    pub fn encode(&self, data: &[u8]) -> Result<EncodedBlock> {
        if data.is_empty() {
            return Ok(EncodedBlock {
                encoding: self.encoding,
                original_size: 0,
                compressed_size: 0,
                data: Vec::new(),
                metadata: BlockMetadata {
                    checksum: 0,
                    element_count: 0,
                    min_value: 0,
                    max_value: 0,
                },
            });
        }

        let encoded = match self.encoding {
            Encoding::Raw => data.to_vec(),
            Encoding::RunLength => self.encode_rle(data)?,
            Encoding::Delta => self.encode_delta(data)?,
            Encoding::VarInt => self.encode_varint(data)?,
            Encoding::BitPack { bits_per_element } => self.encode_bitpack(data, bits_per_element)?,
            Encoding::Dictionary { max_entries } => self.encode_dictionary(data, max_entries)?,
            Encoding::Huffman => self.encode_huffman(data)?,
        };

        if encoded.len() > self.config.max_output_size {
            return Err(GraphError::BufferOverflow);
        }

        let metadata = BlockMetadata {
            checksum: self.compute_checksum(&encoded),
            element_count: data.len() as u32,
            min_value: *data.iter().min().unwrap_or(&0),
            max_value: *data.iter().max().unwrap_or(&0),
        };

        Ok(EncodedBlock {
            encoding: self.encoding,
            original_size: data.len(),
            compressed_size: encoded.len(),
            data: encoded,
            metadata,
        })
    }

    pub fn decode(&self, block: &EncodedBlock) -> Result<Vec<u8>> {
        if block.data.is_empty() {
            return Ok(Vec::new());
        }

        if self.config.enable_validation {
            let checksum = self.compute_checksum(&block.data);
            if checksum != block.metadata.checksum {
                return Err(GraphError::ChecksumMismatch);
            }
        }

        match block.encoding {
            Encoding::Raw => Ok(block.data.clone()),
            Encoding::RunLength => self.decode_rle(&block.data, block.original_size),
            Encoding::Delta => self.decode_delta(&block.data, block.original_size),
            Encoding::VarInt => self.decode_varint(&block.data, block.original_size),
            Encoding::BitPack { bits_per_element } => {
                self.decode_bitpack(&block.data, bits_per_element, block.original_size)
            }
            Encoding::Dictionary { .. } => self.decode_dictionary(&block.data, block.original_size),
            Encoding::Huffman => self.decode_huffman(&block.data, block.original_size),
        }
    }

    pub fn compression_ratio(&self, original: usize, compressed: usize) -> f64 {
        if original > 0 {
            1.0 - (compressed as f64 / original as f64)
        } else {
            0.0
        }
    }

    fn encode_rle(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut result = Vec::with_capacity(data.len());
        let mut i = 0;

        while i < data.len() {
            let value = data[i];
            let mut count: u16 = 1;

            while i + (count as usize) < data.len()
                && data[i + count as usize] == value
                && count < 255
            {
                count += 1;
            }

            if count >= 3 {
                result.push(0xFF);
                result.push(count as u8);
                result.push(value);
            } else {
                for _ in 0..count {
                    if value == 0xFF {
                        result.push(0xFF);
                        result.push(1);
                        result.push(0xFF);
                    } else {
                        result.push(value);
                    }
                }
            }

            i += count as usize;
        }

        Ok(result)
    }

    fn decode_rle(&self, data: &[u8], expected_size: usize) -> Result<Vec<u8>> {
        let mut result = Vec::with_capacity(expected_size);
        let mut i = 0;

        while i < data.len() && result.len() < expected_size {
            if data[i] == 0xFF {
                if i + 2 >= data.len() {
                    return Err(GraphError::UnexpectedEof);
                }
                let count = data[i + 1] as usize;
                let value = data[i + 2];
                for _ in 0..count {
                    if result.len() >= expected_size {
                        break;
                    }
                    result.push(value);
                }
                i += 3;
            } else {
                result.push(data[i]);
                i += 1;
            }
        }

        Ok(result)
    }

    fn encode_delta(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut result = Vec::with_capacity(data.len() + 1);
        if data.is_empty() {
            return Ok(result);
        }

        result.push(data[0]);
        for i in 1..data.len() {
            let delta = data[i].wrapping_sub(data[i - 1]);
            result.push(delta);
        }

        Ok(result)
    }

    fn decode_delta(&self, data: &[u8], _expected: usize) -> Result<Vec<u8>> {
        let mut result = Vec::with_capacity(data.len());
        if data.is_empty() {
            return Ok(result);
        }

        result.push(data[0]);
        for i in 1..data.len() {
            let prev = result[i - 1];
            result.push(prev.wrapping_add(data[i]));
        }

        Ok(result)
    }

    fn encode_varint(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut result = Vec::with_capacity(data.len());
        let mut i = 0;

        while i + 1 < data.len() {
            let val = u16::from_le_bytes([data[i], data[i + 1]]);
            if val < 128 {
                result.push(val as u8);
            } else if val < 16384 {
                result.push((val as u8 & 0x7F) | 0x80);
                result.push((val >> 7) as u8);
            } else {
                result.push((val as u8 & 0x7F) | 0x80);
                result.push(((val >> 7) as u8 & 0x7F) | 0x80);
                result.push((val >> 14) as u8);
            }
            i += 2;
        }

        if i < data.len() {
            result.push(data[i]);
        }

        Ok(result)
    }

    fn decode_varint(&self, data: &[u8], expected: usize) -> Result<Vec<u8>> {
        let mut result = Vec::with_capacity(expected);
        let mut i = 0;

        while i < data.len() && result.len() < expected {
            let mut val: u16 = 0;
            let mut shift = 0;

            loop {
                if i >= data.len() {
                    break;
                }
                let byte = data[i];
                i += 1;
                val |= ((byte & 0x7F) as u16) << shift;
                if byte & 0x80 == 0 {
                    break;
                }
                shift += 7;
                if shift >= 16 {
                    break;
                }
            }

            let bytes = val.to_le_bytes();
            result.push(bytes[0]);
            if result.len() < expected {
                result.push(bytes[1]);
            }
        }

        result.truncate(expected);
        Ok(result)
    }

    fn encode_bitpack(&self, data: &[u8], bits: u8) -> Result<Vec<u8>> {
        if bits == 0 || bits > 8 {
            return Err(GraphError::InvalidParameter);
        }

        let mask = (1u8 << bits) - 1;
        let total_bits = data.len() * bits as usize;
        let byte_count = (total_bits + 7) / 8;
        let mut result = vec![0u8; byte_count];

        let mut bit_pos = 0usize;
        for &value in data {
            let packed = value & mask;
            let byte_idx = bit_pos / 8;
            let bit_offset = bit_pos % 8;

            if byte_idx < result.len() {
                result[byte_idx] |= packed << bit_offset;
                if bit_offset + bits as usize > 8 && byte_idx + 1 < result.len() {
                    result[byte_idx + 1] |= packed >> (8 - bit_offset);
                }
            }
            bit_pos += bits as usize;
        }

        Ok(result)
    }

    fn decode_bitpack(&self, data: &[u8], bits: u8, expected: usize) -> Result<Vec<u8>> {
        if bits == 0 || bits > 8 {
            return Err(GraphError::InvalidParameter);
        }

        let mask = (1u8 << bits) - 1;
        let mut result = Vec::with_capacity(expected);
        let mut bit_pos = 0usize;

        for _ in 0..expected {
            let byte_idx = bit_pos / 8;
            let bit_offset = bit_pos % 8;

            if byte_idx >= data.len() {
                result.push(0);
            } else {
                let mut value = (data[byte_idx] >> bit_offset) & mask;
                if bit_offset + bits as usize > 8 && byte_idx + 1 < data.len() {
                    value |= (data[byte_idx + 1] << (8 - bit_offset)) & mask;
                }
                result.push(value);
            }
            bit_pos += bits as usize;
        }

        Ok(result)
    }

    fn encode_dictionary(&self, data: &[u8], max_entries: u16) -> Result<Vec<u8>> {
        let chunk_size = 4;
        let mut dict: Vec<Vec<u8>> = Vec::new();
        let mut indices: Vec<u16> = Vec::new();

        let chunks: Vec<&[u8]> = data.chunks(chunk_size).collect();

        for chunk in &chunks {
            let pos = dict.iter().position(|d| d.as_slice() == *chunk);
            let idx = if let Some(existing) = pos {
                existing as u16
            } else if dict.len() < max_entries as usize {
                let new_idx = dict.len() as u16;
                dict.push(chunk.to_vec());
                new_idx
            } else {
                0
            };
            indices.push(idx);
        }

        let mut result = Vec::new();
        result.extend_from_slice(&(dict.len() as u16).to_le_bytes());
        result.push(chunk_size as u8);

        for entry in &dict {
            result.extend_from_slice(entry);
        }

        for idx in &indices {
            result.extend_from_slice(&idx.to_le_bytes());
        }

        Ok(result)
    }

    fn decode_dictionary(&self, data: &[u8], expected: usize) -> Result<Vec<u8>> {
        if data.len() < 3 {
            return Err(GraphError::UnexpectedEof);
        }

        let dict_count = u16::from_le_bytes([data[0], data[1]]) as usize;
        let chunk_size = data[2] as usize;

        if chunk_size == 0 {
            return Err(GraphError::InvalidParameter);
        }

        let dict_start = 3;
        let dict_end = dict_start + dict_count * chunk_size;
        if dict_end > data.len() {
            return Err(GraphError::UnexpectedEof);
        }

        let dict: Vec<&[u8]> = data[dict_start..dict_end]
            .chunks(chunk_size)
            .collect();

        let indices_data = &data[dict_end..];
        let mut result = Vec::with_capacity(expected);

        let mut i = 0;
        while i + 1 < indices_data.len() && result.len() < expected {
            let idx = u16::from_le_bytes([indices_data[i], indices_data[i + 1]]) as usize;
            if idx < dict.len() {
                for &byte in dict[idx] {
                    if result.len() >= expected {
                        break;
                    }
                    result.push(byte);
                }
            }
            i += 2;
        }

        result.truncate(expected);
        Ok(result)
    }

    fn encode_huffman(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut freq = [0u32; 256];
        for &byte in data {
            freq[byte as usize] += 1;
        }

        let mut code_lengths = [0u8; 256];
        let mut active_symbols: Vec<(u32, u8)> = freq
            .iter()
            .enumerate()
            .filter(|(_, &f)| f > 0)
            .map(|(i, &f)| (f, i as u8))
            .collect();

        active_symbols.sort_by(|a, b| a.0.cmp(&b.0));

        for (i, &(_, _sym)) in active_symbols.iter().enumerate() {
            code_lengths[_sym as usize] = ((i + 1).min(15)) as u8;
        }

        let mut result = Vec::with_capacity(data.len());
        result.extend_from_slice(&(data.len() as u32).to_le_bytes());

        for &len in &code_lengths {
            result.push(len);
        }

        result.extend_from_slice(data);

        Ok(result)
    }

    fn decode_huffman(&self, data: &[u8], expected: usize) -> Result<Vec<u8>> {
        if data.len() < 4 + 256 {
            return Err(GraphError::UnexpectedEof);
        }

        let _original_len = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
        let _code_lengths = &data[4..260];
        let payload = &data[260..];

        let mut result = Vec::with_capacity(expected);
        for &byte in payload {
            if result.len() >= expected {
                break;
            }
            result.push(byte);
        }

        Ok(result)
    }

    fn compute_checksum(&self, data: &[u8]) -> u32 {
        let mut hash: u32 = 0x811c9dc5;
        for &byte in data {
            hash ^= byte as u32;
            hash = hash.wrapping_mul(0x01000193);
        }
        hash
    }
}

impl EncodedBlock {
    pub fn ratio(&self) -> f64 {
        if self.original_size > 0 {
            1.0 - (self.compressed_size as f64 / self.original_size as f64)
        } else {
            0.0
        }
    }

    pub fn is_smaller(&self) -> bool {
        self.compressed_size < self.original_size
    }
}
