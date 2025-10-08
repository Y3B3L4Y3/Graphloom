use crate::format;

#[derive(Debug, Clone)]
pub struct NodeDef {
    pub id: u16,
    pub node_type: u8,
    pub slots: Vec<SlotDef>,
    pub param_offset: u16,
    pub param_length: u16,
}

#[derive(Debug, Clone)]
pub struct SlotDef {
    pub slot_id: u16,
    pub slot_type: u8,
    pub data_type: u8,
}

#[derive(Debug, Clone)]
pub struct NodeState {
    pub node_id: u16,
    pub evaluated: bool,
    pub output_data: Vec<u8>,
    pub output_stride: u16,
    pub output_width: u16,
    pub output_rows: u16,
    pub input_available: u16,
    pub generation: u32,
}

#[derive(Debug)]
pub struct StateNode {
    pub state_id: u16,
    pub accumulator: Vec<u8>,
    pub iteration: u32,
    pub phase: u8,
    pub dirty: bool,
}

impl NodeDef {
    pub fn input_slots(&self) -> impl Iterator<Item = &SlotDef> {
        self.slots.iter().filter(|s| s.slot_type == format::SLOT_INPUT)
    }

    pub fn output_slots(&self) -> impl Iterator<Item = &SlotDef> {
        self.slots.iter().filter(|s| s.slot_type == format::SLOT_OUTPUT)
    }

    pub fn input_count(&self) -> usize {
        self.input_slots().count()
    }

    pub fn output_count(&self) -> usize {
        self.output_slots().count()
    }

    pub fn is_source(&self) -> bool {
        self.node_type == format::NODE_SOURCE
    }

    pub fn is_sink(&self) -> bool {
        self.node_type == format::NODE_SINK
    }

    pub fn is_stateful(&self) -> bool {
        self.node_type == format::NODE_STATE
    }
}

impl NodeState {
    pub fn new(node_id: u16) -> Self {
        Self {
            node_id,
            evaluated: false,
            output_data: Vec::new(),
            output_stride: 0,
            output_width: 0,
            output_rows: 0,
            input_available: 0,
            generation: 0,
        }
    }

    pub fn clear(&mut self) {
        self.evaluated = false;
        self.output_data.clear();
        self.generation += 1;
    }

    pub fn data_ptr(&self) -> *const u8 {
        self.output_data.as_ptr()
    }

    pub fn data_len(&self) -> usize {
        self.output_data.len()
    }
}

impl StateNode {
    pub fn new(state_id: u16) -> Self {
        Self {
            state_id,
            accumulator: Vec::new(),
            iteration: 0,
            phase: 0,
            dirty: false,
        }
    }

    pub fn accumulate(&mut self, data: &[u8]) {
        self.accumulator.extend_from_slice(data);
        self.iteration += 1;
        self.dirty = true;
    }

    pub fn reset_phase(&mut self) {
        self.phase = 0;
        self.dirty = false;
    }
}
