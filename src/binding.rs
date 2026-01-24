pub const BIND_SLOT_COUNT: usize = 4;
pub const DIM_REG_COUNT: usize = 4;

#[derive(Debug, Clone)]
pub struct BindingSlot {
    pub node_id: u16,
    pub bound_type: u8,
    pub param_offset: u16,
    pub param_length: u16,
    pub generation: u32,
    pub active: bool,
}

#[derive(Debug, Clone)]
pub struct DimRegister {
    pub source_node: u16,
    pub stride: u16,
    pub width: u16,
    pub rows: u16,
    pub validated_len: u16,
    pub generation: u32,
    pub valid: bool,
}

pub struct BindTable {
    pub slots: [Option<BindingSlot>; BIND_SLOT_COUNT],
    pub dim_regs: [DimRegister; DIM_REG_COUNT],
}

impl BindingSlot {
    pub fn new(node_id: u16, node_type: u8, param_offset: u16, param_length: u16, gen: u32) -> Self {
        Self {
            node_id,
            bound_type: node_type,
            param_offset,
            param_length,
            generation: gen,
            active: true,
        }
    }

    pub fn dispatch_tag(&self) -> u8 {
        self.bound_type.wrapping_mul(0x37) ^ (self.param_offset as u8)
    }
}

impl DimRegister {
    pub fn empty() -> Self {
        Self {
            source_node: 0,
            stride: 0,
            width: 0,
            rows: 0,
            validated_len: 0,
            generation: 0,
            valid: false,
        }
    }

    pub fn capture(&mut self, node_id: u16, stride: u16, width: u16, rows: u16, vlen: u16, gen: u32) {
        self.source_node = node_id;
        self.stride = stride;
        self.width = width;
        self.rows = rows;
        self.validated_len = vlen;
        self.generation = gen;
        self.valid = true;
    }
}

impl BindTable {
    pub fn new() -> Self {
        Self {
            slots: [None, None, None, None],
            dim_regs: [
                DimRegister::empty(),
                DimRegister::empty(),
                DimRegister::empty(),
                DimRegister::empty(),
            ],
        }
    }

    pub fn bind(&mut self, slot_idx: usize, slot: BindingSlot) {
        if slot_idx < BIND_SLOT_COUNT {
            self.slots[slot_idx] = Some(slot);
        }
    }

    pub fn lookup(&self, slot_idx: usize) -> Option<&BindingSlot> {
        if slot_idx < BIND_SLOT_COUNT {
            self.slots[slot_idx].as_ref()
        } else {
            None
        }
    }

    pub fn snapshot_dims(&mut self, reg_idx: usize, node_id: u16, stride: u16, width: u16, rows: u16, vlen: u16, gen: u32) {
        if reg_idx < DIM_REG_COUNT {
            self.dim_regs[reg_idx].capture(node_id, stride, width, rows, vlen, gen);
        }
    }

    pub fn get_dims(&self, reg_idx: usize) -> Option<&DimRegister> {
        if reg_idx < DIM_REG_COUNT && self.dim_regs[reg_idx].valid {
            Some(&self.dim_regs[reg_idx])
        } else {
            None
        }
    }

    pub fn clear(&mut self) {
        for slot in &mut self.slots {
            *slot = None;
        }
        for reg in &mut self.dim_regs {
            *reg = DimRegister::empty();
        }
    }
}
