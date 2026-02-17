use crate::error::{GraphError, Result};
use crate::format;
use crate::opcode::Instruction;
use crate::reader::BinaryReader;

pub struct Schedule {
    pub instructions: Vec<Instruction>,
    pub step_count: u16,
}

pub struct ScheduleEntry {
    pub step_index: u16,
    pub node_id: u16,
    pub arena_offset: u32,
}

impl Schedule {
    pub fn parse(reader: &mut BinaryReader) -> Result<Self> {
        let step_count = reader.read_u16()?;
        if step_count > format::MAX_SCHEDULE_STEPS {
            return Err(GraphError::ScheduleOverflow);
        }

        let mut instructions = Vec::with_capacity(step_count as usize);
        for _ in 0..step_count {
            let instr = Instruction::decode(reader)?;
            instructions.push(instr);
        }

        Ok(Self {
            instructions,
            step_count,
        })
    }

    pub fn len(&self) -> usize {
        self.instructions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.instructions.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&Instruction> {
        self.instructions.get(index)
    }

    pub fn compute_arena_layout(&self, node_count: u16) -> Vec<ScheduleEntry> {
        let mut entries = Vec::new();
        let stride = format::ENTRY_STRIDE;
        let mut offset: u32 = 0;

        for (i, instr) in self.instructions.iter().enumerate() {
            match instr {
                Instruction::Eval { node_id } | Instruction::Reeval { node_id } => {
                    entries.push(ScheduleEntry {
                        step_index: i as u16,
                        node_id: *node_id,
                        arena_offset: offset,
                    });
                    offset += stride as u32;
                }
                Instruction::Alloc { node_id, count, stride } => {
                    entries.push(ScheduleEntry {
                        step_index: i as u16,
                        node_id: *node_id,
                        arena_offset: offset,
                    });
                    offset += format::entry_block_size(*count, *stride) as u32;
                }
                _ => {}
            }
        }

        let _ = node_count;
        entries
    }

    pub fn total_arena_size(&self, node_count: u16) -> usize {
        let entries = self.compute_arena_layout(node_count);
        entries
            .last()
            .map(|e| e.arena_offset as usize + format::ENTRY_STRIDE as usize)
            .unwrap_or(0)
    }
}

pub fn validate_schedule_bounds(step_count: usize) -> bool {
    step_count <= crate::format::MAX_SCHEDULE_STEPS as usize
}
