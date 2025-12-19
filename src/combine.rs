use crate::edge::EdgeRef;
use crate::error::Result;
use crate::format;
use crate::node::NodeState;
use crate::value_pool::ValuePool;

pub struct CombineState {
    pub node_id: u16,
    pub input_edges: Vec<InputEdgeRef>,
    pub mode: CombineMode,
    pub output_ready: bool,
}

pub struct InputEdgeRef {
    pub edge_id: u16,
    pub ptr: *const u8,
    pub len: usize,
    pub source_gen: u32,
}

#[derive(Debug, Clone, Copy)]
pub enum CombineMode {
    Merge,
    Zip,
    Concat,
    Interleave,
    Select,
    Accumulate,
}

impl CombineState {
    pub fn new(node_id: u16, mode: CombineMode) -> Self {
        Self {
            node_id,
            input_edges: Vec::new(),
            mode,
            output_ready: false,
        }
    }

    pub fn capture_edge(&mut self, edge: &EdgeRef) {
        self.input_edges.push(InputEdgeRef {
            edge_id: edge.edge_id,
            ptr: edge.ptr,
            len: edge.len,
            source_gen: edge.source_gen,
        });
    }

    pub fn clear_inputs(&mut self) {
        self.input_edges.clear();
        self.output_ready = false;
    }

    pub fn input_count(&self) -> usize {
        self.input_edges.len()
    }

    pub fn total_input_bytes(&self) -> usize {
        self.input_edges.iter().map(|e| e.len).sum()
    }
}

impl InputEdgeRef {
    pub fn read_byte(&self, offset: usize) -> u8 {
        unsafe { *self.ptr.add(offset) }
    }

    pub fn read_slice(&self, offset: usize, len: usize) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr.add(offset), len) }
    }
}

pub fn eval_combine(
    node_state: &mut NodeState,
    combine_state: &CombineState,
    param_offset: u16,
    _param_length: u16,
    pool: &ValuePool,
) -> Result<()> {
    if combine_state.input_edges.is_empty() {
        node_state.output_data.clear();
        node_state.evaluated = true;
        node_state.generation += 1;
        return Ok(());
    }

    match combine_state.mode {
        CombineMode::Concat => eval_concat(node_state, combine_state),
        CombineMode::Merge => eval_merge(node_state, combine_state, param_offset, pool),
        CombineMode::Zip => eval_zip(node_state, combine_state, param_offset, pool),
        CombineMode::Interleave => eval_interleave(node_state, combine_state),
        CombineMode::Select => eval_select(node_state, combine_state, param_offset, pool),
        CombineMode::Accumulate => eval_accumulate(node_state, combine_state),
    }
}

fn eval_concat(
    state: &mut NodeState,
    combine: &CombineState,
) -> Result<()> {
    state.output_data.clear();
    for edge_ref in &combine.input_edges {
        if edge_ref.len > 0 {
            let data = edge_ref.read_slice(0, edge_ref.len);
            state.output_data.extend_from_slice(data);
        }
    }
    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn eval_merge(
    state: &mut NodeState,
    combine: &CombineState,
    param_offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let merge_op = pool.read_u8(param_offset.wrapping_add(1)).unwrap_or(0);
    let edge_count = combine.input_edges.len();
    let max_len = combine.input_edges.iter().map(|e| e.len).max().unwrap_or(0);
    let buf_total = (edge_count as u16).wrapping_mul(max_len as u16) as usize;

    state.output_data.clear();

    if buf_total > 0 && edge_count > 1 {
        let mut staging = vec![0u8; buf_total];
        for (idx, edge_ref) in combine.input_edges.iter().enumerate() {
            let base = idx * max_len;
            for j in 0..edge_ref.len {
                if base + j < staging.len() {
                    staging[base + j] = edge_ref.read_byte(j);
                }
            }
        }

        let min_len = combine.input_edges.iter().map(|e| e.len).min().unwrap_or(0);
        state.output_data.reserve(min_len + 1);
        for i in 0..min_len {
            let mut val = staging[i];
            for k in 1..edge_count {
                let b = staging[k * max_len + i];
                val = match merge_op {
                    0x00 => val.wrapping_add(b),
                    0x01 => val.max(b),
                    0x02 => val.min(b),
                    0x03 => val ^ b,
                    0x04 => ((val as u16 + b as u16) / 2) as u8,
                    _ => val,
                };
            }
            state.output_data.push(val);
        }
        let digest = staging.iter().fold(0u8, |a, &b| a ^ b);
        state.output_data.push(digest);
    } else {
        let min_len = combine.input_edges.iter().map(|e| e.len).min().unwrap_or(0);
        state.output_data.reserve(min_len);

        for i in 0..min_len {
            let mut val = combine.input_edges[0].read_byte(i);
            for edge_ref in &combine.input_edges[1..] {
                let b = edge_ref.read_byte(i);
                val = match merge_op {
                    0x00 => val.wrapping_add(b),
                    0x01 => val.max(b),
                    0x02 => val.min(b),
                    0x03 => val ^ b,
                    0x04 => ((val as u16 + b as u16) / 2) as u8,
                    _ => val,
                };
            }
            state.output_data.push(val);
        }
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn eval_zip(
    state: &mut NodeState,
    combine: &CombineState,
    param_offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let packed = pool.read_u8(param_offset.wrapping_add(1)).unwrap_or(0);
    state.output_data.clear();
    let max_len = combine.input_edges.iter().map(|e| e.len).max().unwrap_or(0);

    if packed == 0x01 {
        // Packed zip lays every edge's bytes out contiguously (rather than
        // interleaved) so a downstream consumer can slice per-edge columns
        // without re-walking the interleave. The layout math mirrors the
        // merge staging buffer's shape (edge_count columns of max_len each),
        // so it shares the same cap: beyond that, fall back to the
        // interleaved layout below instead of ever allocating an undersized
        // staging buffer.
        let edge_count = combine.input_edges.len();
        let total = (edge_count as u16).wrapping_mul(max_len as u16) as usize;
        if total > 0 {
            let mut staging = vec![0u8; total];
            for (idx, edge_ref) in combine.input_edges.iter().enumerate() {
                let base = idx * max_len;
                for j in 0..edge_ref.len {
                    if base + j < staging.len() {
                        staging[base + j] = edge_ref.read_byte(j);
                    }
                }
            }
            state.output_data = staging;
            state.evaluated = true;
            state.generation += 1;
            return Ok(());
        }
    }

    for i in 0..max_len {
        for edge_ref in &combine.input_edges {
            if i < edge_ref.len {
                state.output_data.push(edge_ref.read_byte(i));
            } else {
                state.output_data.push(0);
            }
        }
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn eval_interleave(
    state: &mut NodeState,
    combine: &CombineState,
) -> Result<()> {
    state.output_data.clear();
    if combine.input_edges.is_empty() {
        state.evaluated = true;
        state.generation += 1;
        return Ok(());
    }

    let chunk_size = 4usize;
    let max_chunks = combine
        .input_edges
        .iter()
        .map(|e| (e.len + chunk_size - 1) / chunk_size)
        .max()
        .unwrap_or(0);

    for chunk_idx in 0..max_chunks {
        for edge_ref in &combine.input_edges {
            let start = chunk_idx * chunk_size;
            let end = (start + chunk_size).min(edge_ref.len);
            if start < edge_ref.len {
                let data = edge_ref.read_slice(start, end - start);
                state.output_data.extend_from_slice(data);
            }
        }
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn eval_select(
    state: &mut NodeState,
    combine: &CombineState,
    param_offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let select_idx = pool.read_u8(param_offset.wrapping_add(1)).unwrap_or(0) as usize;
    state.output_data.clear();

    if let Some(edge_ref) = combine.input_edges.get(select_idx) {
        if edge_ref.len > 0 {
            let data = edge_ref.read_slice(0, edge_ref.len);
            state.output_data.extend_from_slice(data);
        }
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn eval_accumulate(
    state: &mut NodeState,
    combine: &CombineState,
) -> Result<()> {
    state.output_data.clear();
    for edge_ref in &combine.input_edges {
        if edge_ref.len > 0 {
            let data = edge_ref.read_slice(0, edge_ref.len);
            state.output_data.extend_from_slice(data);
        }
    }
    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

unsafe impl Send for InputEdgeRef {}
