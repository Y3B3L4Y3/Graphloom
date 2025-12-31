use crate::error::{GraphError, Result};
use crate::reader::BinaryReader;

pub const OP_EVAL: u8 = 0x01;
pub const OP_REEVAL: u8 = 0x02;
pub const OP_TRANSFER: u8 = 0x03;
pub const OP_REROUTE: u8 = 0x04;
pub const OP_ALLOC: u8 = 0x05;
pub const OP_LOOP: u8 = 0x06;
pub const OP_BRANCH: u8 = 0x07;
pub const OP_BARRIER: u8 = 0x08;
pub const OP_FLUSH: u8 = 0x09;
pub const OP_HALT: u8 = 0x0A;
pub const OP_STORE: u8 = 0x0B;
pub const OP_LOAD: u8 = 0x0C;
pub const OP_ACCUM: u8 = 0x0D;
pub const OP_RESET: u8 = 0x0E;
pub const OP_MERGE: u8 = 0x0F;
pub const OP_BIND: u8 = 0x10;
pub const OP_INVOKE: u8 = 0x11;
pub const OP_SNAPSHOT: u8 = 0x12;
pub const OP_CONFIGURE: u8 = 0x13;

#[derive(Debug, Clone)]
pub enum Instruction {
    Eval { node_id: u16 },
    Reeval { node_id: u16 },
    Transfer { edge_id: u16 },
    Reroute { edge_id: u16, new_source: u16 },
    Alloc { node_id: u16, count: u16, stride: u16 },
    Loop { count: u16, body_len: u16 },
    Branch { cond_node: u16, true_off: u16, false_off: u16 },
    Barrier,
    Flush { node_id: u16 },
    Halt,
    Store { node_id: u16, slot: u16 },
    Load { node_id: u16, slot: u16 },
    Accum { node_id: u16, source: u16 },
    Reset { node_id: u16 },
    Merge { target: u16, count: u16 },
    Bind { slot: u16, node_id: u16 },
    Invoke { slot: u16 },
    Snapshot { reg: u16, node_id: u16 },
    Configure { reg: u16, node_id: u16 },
}

impl Instruction {
    pub fn decode(reader: &mut BinaryReader) -> Result<Self> {
        let op = reader.read_u8()?;
        let operand_count = reader.read_u8()?;

        match op {
            OP_EVAL => {
                if operand_count < 1 { return Err(GraphError::InvalidOpcode(op)); }
                let node_id = reader.read_u16()?;
                for _ in 1..operand_count { reader.read_u16()?; }
                Ok(Instruction::Eval { node_id })
            }
            OP_REEVAL => {
                if operand_count < 1 { return Err(GraphError::InvalidOpcode(op)); }
                let node_id = reader.read_u16()?;
                for _ in 1..operand_count { reader.read_u16()?; }
                Ok(Instruction::Reeval { node_id })
            }
            OP_TRANSFER => {
                if operand_count < 1 { return Err(GraphError::InvalidOpcode(op)); }
                let edge_id = reader.read_u16()?;
                for _ in 1..operand_count { reader.read_u16()?; }
                Ok(Instruction::Transfer { edge_id })
            }
            OP_REROUTE => {
                if operand_count < 2 { return Err(GraphError::InvalidOpcode(op)); }
                let edge_id = reader.read_u16()?;
                let new_source = reader.read_u16()?;
                for _ in 2..operand_count { reader.read_u16()?; }
                Ok(Instruction::Reroute { edge_id, new_source })
            }
            OP_ALLOC => {
                if operand_count < 3 { return Err(GraphError::InvalidOpcode(op)); }
                let node_id = reader.read_u16()?;
                let count = reader.read_u16()?;
                let stride = reader.read_u16()?;
                for _ in 3..operand_count { reader.read_u16()?; }
                Ok(Instruction::Alloc { node_id, count, stride })
            }
            OP_LOOP => {
                if operand_count < 2 { return Err(GraphError::InvalidOpcode(op)); }
                let count = reader.read_u16()?;
                let body_len = reader.read_u16()?;
                for _ in 2..operand_count { reader.read_u16()?; }
                Ok(Instruction::Loop { count, body_len })
            }
            OP_BRANCH => {
                if operand_count < 3 { return Err(GraphError::InvalidOpcode(op)); }
                let cond_node = reader.read_u16()?;
                let true_off = reader.read_u16()?;
                let false_off = reader.read_u16()?;
                for _ in 3..operand_count { reader.read_u16()?; }
                Ok(Instruction::Branch { cond_node, true_off, false_off })
            }
            OP_BARRIER => {
                for _ in 0..operand_count { reader.read_u16()?; }
                Ok(Instruction::Barrier)
            }
            OP_FLUSH => {
                if operand_count < 1 { return Err(GraphError::InvalidOpcode(op)); }
                let node_id = reader.read_u16()?;
                for _ in 1..operand_count { reader.read_u16()?; }
                Ok(Instruction::Flush { node_id })
            }
            OP_HALT => {
                for _ in 0..operand_count { reader.read_u16()?; }
                Ok(Instruction::Halt)
            }
            OP_STORE => {
                if operand_count < 2 { return Err(GraphError::InvalidOpcode(op)); }
                let node_id = reader.read_u16()?;
                let slot = reader.read_u16()?;
                for _ in 2..operand_count { reader.read_u16()?; }
                Ok(Instruction::Store { node_id, slot })
            }
            OP_LOAD => {
                if operand_count < 2 { return Err(GraphError::InvalidOpcode(op)); }
                let node_id = reader.read_u16()?;
                let slot = reader.read_u16()?;
                for _ in 2..operand_count { reader.read_u16()?; }
                Ok(Instruction::Load { node_id, slot })
            }
            OP_ACCUM => {
                if operand_count < 2 { return Err(GraphError::InvalidOpcode(op)); }
                let node_id = reader.read_u16()?;
                let source = reader.read_u16()?;
                for _ in 2..operand_count { reader.read_u16()?; }
                Ok(Instruction::Accum { node_id, source })
            }
            OP_RESET => {
                if operand_count < 1 { return Err(GraphError::InvalidOpcode(op)); }
                let node_id = reader.read_u16()?;
                for _ in 1..operand_count { reader.read_u16()?; }
                Ok(Instruction::Reset { node_id })
            }
            OP_MERGE => {
                if operand_count < 2 { return Err(GraphError::InvalidOpcode(op)); }
                let target = reader.read_u16()?;
                let count = reader.read_u16()?;
                for _ in 2..operand_count { reader.read_u16()?; }
                Ok(Instruction::Merge { target, count })
            }
            OP_BIND => {
                if operand_count < 2 { return Err(GraphError::InvalidOpcode(op)); }
                let slot = reader.read_u16()?;
                let node_id = reader.read_u16()?;
                for _ in 2..operand_count { reader.read_u16()?; }
                Ok(Instruction::Bind { slot, node_id })
            }
            OP_INVOKE => {
                if operand_count < 1 { return Err(GraphError::InvalidOpcode(op)); }
                let slot = reader.read_u16()?;
                for _ in 1..operand_count { reader.read_u16()?; }
                Ok(Instruction::Invoke { slot })
            }
            OP_SNAPSHOT => {
                if operand_count < 2 { return Err(GraphError::InvalidOpcode(op)); }
                let reg = reader.read_u16()?;
                let node_id = reader.read_u16()?;
                for _ in 2..operand_count { reader.read_u16()?; }
                Ok(Instruction::Snapshot { reg, node_id })
            }
            OP_CONFIGURE => {
                if operand_count < 2 { return Err(GraphError::InvalidOpcode(op)); }
                let reg = reader.read_u16()?;
                let node_id = reader.read_u16()?;
                for _ in 2..operand_count { reader.read_u16()?; }
                Ok(Instruction::Configure { reg, node_id })
            }
            _ => Err(GraphError::InvalidOpcode(op)),
        }
    }
}
