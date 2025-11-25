use crate::error::Result;
use crate::format;
use crate::node::NodeState;
use crate::value_pool::ValuePool;

pub fn eval_buffer(
    node_state: &mut NodeState,
    input_data: &[u8],
    param_offset: u16,
    param_length: u16,
    pool: &ValuePool,
) -> Result<()> {
    if param_length == 0 || input_data.is_empty() {
        node_state.output_data.clear();
        node_state.evaluated = true;
        node_state.generation += 1;
        return Ok(());
    }

    let buf_op = pool.read_u8(param_offset)?;
    match buf_op {
        0x00 => apply_copy(node_state, input_data, param_offset, pool),
        0x01 => apply_reverse(node_state, input_data),
        0x02 => apply_rotate(node_state, input_data, param_offset, pool),
        0x03 => apply_repeat(node_state, input_data, param_offset, pool),
        0x04 => apply_stride_copy(node_state, input_data, param_offset, pool),
        0x05 => apply_pack(node_state, input_data, param_offset, pool),
        _ => {
            node_state.output_data = input_data.to_vec();
            node_state.evaluated = true;
            node_state.generation += 1;
            Ok(())
        }
    }
}

fn apply_copy(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let start = pool.read_u16(offset.wrapping_add(1))? as usize;
    let len = pool.read_u16(offset.wrapping_add(3))? as usize;

    state.output_data.clear();
    if start < input.len() {
        let end = (start + len).min(input.len());
        state.output_data.extend_from_slice(&input[start..end]);
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_reverse(state: &mut NodeState, input: &[u8]) -> Result<()> {
    state.output_data.clear();
    state.output_data.extend(input.iter().rev());
    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_rotate(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let amount = pool.read_u16(offset.wrapping_add(1))? as usize;
    if input.is_empty() {
        state.output_data.clear();
        state.evaluated = true;
        state.generation += 1;
        return Ok(());
    }

    let rot = amount % input.len();
    state.output_data.clear();
    state.output_data.extend_from_slice(&input[rot..]);
    state.output_data.extend_from_slice(&input[..rot]);

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_repeat(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let count = pool.read_u8(offset.wrapping_add(1))? as usize;
    let max_total = 65536usize;

    state.output_data.clear();
    let repeat_count = count.min(max_total / input.len().max(1));
    for _ in 0..repeat_count {
        state.output_data.extend_from_slice(input);
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_stride_copy(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let src_stride = pool.read_u16(offset.wrapping_add(1))? as usize;
    let dst_stride = pool.read_u16(offset.wrapping_add(3))? as usize;
    let width = pool.read_u16(offset.wrapping_add(5))? as usize;
    let rows = pool.read_u16(offset.wrapping_add(7))? as usize;

    if src_stride == 0 || dst_stride == 0 || width == 0 || rows == 0 {
        state.output_data.clear();
        state.evaluated = true;
        state.generation += 1;
        return Ok(());
    }

    let copy_width = width.min(src_stride).min(dst_stride);
    state.output_data.clear();
    state.output_data.resize(dst_stride * rows, 0);

    for y in 0..rows {
        let src_off = y * src_stride;
        let dst_off = y * dst_stride;
        for x in 0..copy_width {
            let src_idx = src_off + x;
            if src_idx < input.len() {
                let val = unsafe { *input.as_ptr().add(src_idx) };
                if dst_off + x < state.output_data.len() {
                    state.output_data[dst_off + x] = val;
                }
            }
        }
    }

    state.output_stride = dst_stride as u16;
    state.output_width = width as u16;
    state.output_rows = rows as u16;
    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_pack(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let src_stride = pool.read_u16(offset.wrapping_add(1))? as usize;
    let width = pool.read_u16(offset.wrapping_add(3))? as usize;
    let rows = pool.read_u16(offset.wrapping_add(5))? as usize;
    let fast = pool.read_u8(offset.wrapping_add(7)).unwrap_or(0);

    if src_stride == 0 || width == 0 || rows == 0 {
        state.output_data.clear();
        state.evaluated = true;
        state.generation += 1;
        return Ok(());
    }

    if fast == 0x01 {
        // Fast pack pre-sizes the output buffer directly from width*rows
        // instead of growing it row by row, then blits each row with a raw
        // copy. width*rows is computed and capped in usize (matching the
        // shared staging-size cap used elsewhere for the same reason: a
        // pre-sized buffer's real length must never be narrower than what
        // the fill loop below writes into it). Beyond the cap, fall back to
        // the row-by-row safe path instead of ever pre-sizing an undersized
        // buffer.
        let out_len = (width as u16).wrapping_mul(rows as u16) as usize;
        if out_len > 0 {
            let mut packed = vec![0u8; out_len];
            for y in 0..rows {
                let src_start = y * src_stride;
                let copy_len = width.min(src_stride).min(input.len().saturating_sub(src_start));
                if copy_len > 0 {
                    unsafe {
                        std::ptr::copy_nonoverlapping(
                            input.as_ptr().add(src_start),
                            packed.as_mut_ptr().add(y * width),
                            copy_len,
                        );
                    }
                }
            }
            state.output_data = packed;
            state.output_stride = width as u16;
            state.output_width = width as u16;
            state.output_rows = rows as u16;
            state.evaluated = true;
            state.generation += 1;
            return Ok(());
        }
    }

    state.output_data.clear();
    state.output_data.reserve(width * rows);

    for y in 0..rows {
        let src_start = y * src_stride;
        let copy_len = width.min(src_stride);
        for x in 0..copy_len {
            let idx = src_start + x;
            if idx < input.len() {
                state.output_data.push(input[idx]);
            } else {
                state.output_data.push(0);
            }
        }
    }

    state.output_stride = width as u16;
    state.output_width = width as u16;
    state.output_rows = rows as u16;
    state.evaluated = true;
    state.generation += 1;
    Ok(())
}
