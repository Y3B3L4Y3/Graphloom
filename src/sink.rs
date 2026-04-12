use crate::error::Result;
use crate::node::NodeState;
use crate::value_pool::ValuePool;

pub struct SinkState {
    pub node_id: u16,
    pub accumulated: Vec<u8>,
    pub finalized: bool,
    pub checksum: u32,
}

impl SinkState {
    pub fn new(node_id: u16) -> Self {
        Self {
            node_id,
            accumulated: Vec::new(),
            finalized: false,
            checksum: 0,
        }
    }

    pub fn append(&mut self, data: &[u8]) {
        self.accumulated.extend_from_slice(data);
        for &b in data {
            self.checksum = self.checksum.wrapping_mul(31).wrapping_add(b as u32);
        }
    }

    pub fn finalize(&mut self) {
        self.finalized = true;
    }

    pub fn output_len(&self) -> usize {
        self.accumulated.len()
    }

    pub fn output_data(&self) -> &[u8] {
        &self.accumulated
    }

    pub fn reset(&mut self) {
        self.accumulated.clear();
        self.finalized = false;
        self.checksum = 0;
    }
}

pub fn eval_sink(
    node_state: &mut NodeState,
    sink_state: &mut SinkState,
    input_data: &[u8],
    param_offset: u16,
    param_length: u16,
    pool: &ValuePool,
) -> Result<()> {
    if param_length == 0 {
        sink_state.append(input_data);
        node_state.output_data.clear();
        node_state.output_data.extend_from_slice(input_data);
        node_state.evaluated = true;
        node_state.generation += 1;
        return Ok(());
    }

    let sink_type = pool.read_u8(param_offset)?;
    match sink_type {
        0x00 => {
            sink_state.append(input_data);
            node_state.output_data.clear();
            node_state.output_data.extend_from_slice(input_data);
        }
        0x01 => {
            let max_len = pool.read_u16(param_offset.wrapping_add(1)).unwrap_or(4096) as usize;
            let truncated = if input_data.len() > max_len {
                &input_data[..max_len]
            } else {
                input_data
            };
            sink_state.append(truncated);
            node_state.output_data.clear();
            node_state.output_data.extend_from_slice(truncated);
        }
        0x02 => {
            let mut checksum = 0u32;
            for &b in input_data {
                checksum = checksum.wrapping_mul(31).wrapping_add(b as u32);
            }
            sink_state.append(input_data);
            node_state.output_data.clear();
            node_state.output_data.extend_from_slice(&checksum.to_le_bytes());
        }
        _ => {
            sink_state.append(input_data);
            node_state.output_data.clear();
            node_state.output_data.extend_from_slice(input_data);
        }
    }

    node_state.evaluated = true;
    node_state.generation += 1;
    Ok(())
}
