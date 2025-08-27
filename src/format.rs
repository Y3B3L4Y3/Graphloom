pub const MAGIC: &[u8; 4] = b"GLOM";
pub const VERSION: u16 = 1;

pub const HEADER_SIZE: usize = 32;

pub const SECTION_NODES: u8 = 0x01;
pub const SECTION_EDGES: u8 = 0x02;
pub const SECTION_VALUES: u8 = 0x03;
pub const SECTION_SCHEDULE: u8 = 0x04;
pub const SECTION_RESOURCES: u8 = 0x05;

pub const NODE_SOURCE: u8 = 0x00;
pub const NODE_TRANSFORM: u8 = 0x01;
pub const NODE_COMBINE: u8 = 0x02;
pub const NODE_SINK: u8 = 0x03;
pub const NODE_MATH: u8 = 0x04;
pub const NODE_BUFFER: u8 = 0x05;
pub const NODE_STRING: u8 = 0x06;
pub const NODE_STATE: u8 = 0x07;

pub const SLOT_INPUT: u8 = 0x00;
pub const SLOT_OUTPUT: u8 = 0x01;

pub const DTYPE_BYTES: u8 = 0x00;
pub const DTYPE_FLOAT: u8 = 0x01;
pub const DTYPE_INT: u8 = 0x02;
pub const DTYPE_STRING: u8 = 0x03;
pub const DTYPE_BUFFER: u8 = 0x04;

pub const NODE_ENTRY_BASE: usize = 8;
pub const SLOT_ENTRY_SIZE: usize = 4;
pub const EDGE_ENTRY_SIZE: usize = 8;

pub const MAX_NODES: u16 = 4096;
pub const MAX_EDGES: u16 = 8192;
pub const MAX_SCHEDULE_STEPS: u16 = 16384;
pub const MAX_VALUE_POOL: u32 = 1 << 20;

pub const ENTRY_STRIDE: u16 = 24;

pub fn entry_block_size(count: u16, stride: u16) -> u16 {
    count.wrapping_mul(stride)
}

pub const MAX_MERGE_STAGING: usize = 65536;

pub const MAX_CACHE_ENTRY_BYTES: usize = 1 << 20;
