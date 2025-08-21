use std::fmt;

#[derive(Debug)]
pub enum GraphError {
    InvalidMagic,
    UnsupportedVersion(u16),
    TruncatedHeader,
    TruncatedSection(&'static str),
    InvalidNodeType(u8),
    InvalidSlotType(u8),
    InvalidDataType(u8),
    InvalidOpcode(u8),
    NodeNotFound(u16),
    SlotNotFound(u16),
    EdgeNotFound(u16),
    CyclicGraph,
    TypeMismatch { expected: u8, found: u8 },
    ArenaExhausted,
    ScheduleOverflow,
    EvalFailed(String),
    InvalidEdgeTarget,
    ResourceNotFound(u16),
    BufferOverflow,
    InvalidParameter,
    CyclicDependency,
    InvalidFormat,
    UnexpectedEof,
    ChecksumMismatch,
}

impl fmt::Display for GraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMagic => write!(f, "invalid magic bytes"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported version: {}", v),
            Self::TruncatedHeader => write!(f, "truncated header"),
            Self::TruncatedSection(s) => write!(f, "truncated section: {}", s),
            Self::InvalidNodeType(t) => write!(f, "invalid node type: {:#x}", t),
            Self::InvalidSlotType(t) => write!(f, "invalid slot type: {:#x}", t),
            Self::InvalidDataType(t) => write!(f, "invalid data type: {:#x}", t),
            Self::InvalidOpcode(op) => write!(f, "invalid opcode: {:#x}", op),
            Self::NodeNotFound(id) => write!(f, "node not found: {}", id),
            Self::SlotNotFound(id) => write!(f, "slot not found: {}", id),
            Self::EdgeNotFound(id) => write!(f, "edge not found: {}", id),
            Self::CyclicGraph => write!(f, "cyclic graph detected"),
            Self::TypeMismatch { expected, found } => {
                write!(f, "type mismatch: expected {}, found {}", expected, found)
            }
            Self::ArenaExhausted => write!(f, "arena memory exhausted"),
            Self::ScheduleOverflow => write!(f, "schedule overflow"),
            Self::EvalFailed(msg) => write!(f, "evaluation failed: {}", msg),
            Self::InvalidEdgeTarget => write!(f, "invalid edge target"),
            Self::ResourceNotFound(id) => write!(f, "resource not found: {}", id),
            Self::BufferOverflow => write!(f, "buffer overflow"),
            Self::InvalidParameter => write!(f, "invalid parameter"),
            Self::CyclicDependency => write!(f, "cyclic dependency detected"),
            Self::InvalidFormat => write!(f, "invalid format"),
            Self::UnexpectedEof => write!(f, "unexpected end of data"),
            Self::ChecksumMismatch => write!(f, "checksum mismatch"),
        }
    }
}

impl std::error::Error for GraphError {}

pub type Result<T> = std::result::Result<T, GraphError>;
