use crate::error::Result;
use crate::node::NodeState;
use crate::value_pool::ValuePool;

pub fn eval_source(
    node_state: &mut NodeState,
    param_offset: u16,
    param_length: u16,
    pool: &ValuePool,
) -> Result<()> {
    if param_length == 0 {
        node_state.output_data.clear();
        node_state.evaluated = true;
        node_state.generation += 1;
        return Ok(());
    }

    let source_type = pool.read_u8(param_offset)?;
    match source_type {
        0x00 => eval_constant_source(node_state, param_offset, param_length, pool),
        0x01 => eval_buffer_source(node_state, param_offset, param_length, pool),
        0x02 => eval_generator_source(node_state, param_offset, param_length, pool),
        0x03 => eval_range_source(node_state, param_offset, param_length, pool),
        _ => {
            node_state.output_data.clear();
            node_state.evaluated = true;
            node_state.generation += 1;
            Ok(())
        }
    }
}

fn eval_constant_source(
    state: &mut NodeState,
    offset: u16,
    length: u16,
    pool: &ValuePool,
) -> Result<()> {
    let data_off = offset.wrapping_add(1);
    let data_len = length.saturating_sub(1);
    if data_len > 0 {
        let bytes = pool.read_bytes(data_off, data_len)?;
        state.output_data.clear();
        state.output_data.extend_from_slice(bytes);
    }
    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn eval_buffer_source(
    state: &mut NodeState,
    offset: u16,
    _length: u16,
    pool: &ValuePool,
) -> Result<()> {
    let buf_size = pool.read_u16(offset.wrapping_add(1))?;
    let stride = pool.read_u16(offset.wrapping_add(3))?;
    let width = pool.read_u16(offset.wrapping_add(5))?;
    let rows = pool.read_u16(offset.wrapping_add(7))?;

    let dim_total = stride.wrapping_mul(rows);
    let total = if dim_total > 0 { dim_total as usize } else { buf_size as usize };
    state.output_data.clear();
    state.output_data.resize(total, 0);

    let fill_val = pool.read_u8(offset.wrapping_add(9))?;
    for b in &mut state.output_data {
        *b = fill_val;
    }

    state.output_stride = stride;
    state.output_width = width;
    state.output_rows = rows;
    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn eval_generator_source(
    state: &mut NodeState,
    offset: u16,
    _length: u16,
    pool: &ValuePool,
) -> Result<()> {
    let count = pool.read_u16(offset.wrapping_add(1))? as usize;
    let seed = pool.read_u32(offset.wrapping_add(3))?;

    state.output_data.clear();
    let mut val = seed;
    for _ in 0..count {
        val = val.wrapping_mul(1103515245).wrapping_add(12345);
        state.output_data.extend_from_slice(&val.to_le_bytes());
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn eval_range_source(
    state: &mut NodeState,
    offset: u16,
    _length: u16,
    pool: &ValuePool,
) -> Result<()> {
    let start = pool.read_i32(offset.wrapping_add(1))?;
    let end = pool.read_i32(offset.wrapping_add(5))?;
    let step = pool.read_i32(offset.wrapping_add(9))?.max(1);

    state.output_data.clear();
    let mut val = start;
    while val < end {
        state.output_data.extend_from_slice(&val.to_le_bytes());
        val += step;
        if state.output_data.len() > 65536 {
            break;
        }
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}
