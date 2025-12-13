use crate::error::Result;
use crate::node::NodeState;
use crate::value_pool::ValuePool;

pub fn eval_transform(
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

    let transform_type = pool.read_u8(param_offset)?;
    match transform_type {
        0x00 => apply_map(node_state, input_data, param_offset, pool),
        0x01 => apply_filter(node_state, input_data, param_offset, pool),
        0x02 => apply_reduce(node_state, input_data, param_offset, pool),
        0x03 => apply_stride_transform(node_state, input_data, param_offset, pool),
        0x04 => apply_window(node_state, input_data, param_offset, pool),
        0x05 => apply_forwarded_stride(node_state, input_data, param_offset, pool),
        _ => {
            node_state.output_data = input_data.to_vec();
            node_state.evaluated = true;
            node_state.generation += 1;
            Ok(())
        }
    }
}

fn apply_map(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let op = pool.read_u8(offset.wrapping_add(1))?;
    let operand = pool.read_u8(offset.wrapping_add(2))?;

    state.output_data.clear();
    state.output_data.reserve(input.len());

    for &byte in input {
        let result = match op {
            0x00 => byte.wrapping_add(operand),
            0x01 => byte.wrapping_sub(operand),
            0x02 => byte.wrapping_mul(operand),
            0x03 => if operand != 0 { byte / operand } else { 0 },
            0x04 => byte ^ operand,
            0x05 => byte & operand,
            0x06 => byte | operand,
            0x07 => byte.rotate_left(operand as u32),
            _ => byte,
        };
        state.output_data.push(result);
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_filter(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let predicate = pool.read_u8(offset.wrapping_add(1))?;
    let threshold = pool.read_u8(offset.wrapping_add(2))?;

    state.output_data.clear();
    for &byte in input {
        let keep = match predicate {
            0x00 => byte > threshold,
            0x01 => byte < threshold,
            0x02 => byte == threshold,
            0x03 => byte != threshold,
            0x04 => byte >= threshold,
            0x05 => byte <= threshold,
            _ => true,
        };
        if keep {
            state.output_data.push(byte);
        }
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_reduce(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let reduce_op = pool.read_u8(offset.wrapping_add(1))?;
    let stride = pool.read_u16(offset.wrapping_add(2))? as usize;

    if stride == 0 || input.is_empty() {
        state.output_data.clear();
        state.evaluated = true;
        state.generation += 1;
        return Ok(());
    }

    state.output_data.clear();
    let chunks = input.len() / stride;
    for chunk_idx in 0..chunks {
        let chunk_start = chunk_idx * stride;
        let chunk = &input[chunk_start..chunk_start + stride];
        let reduced = match reduce_op {
            0x00 => chunk.iter().copied().fold(0u8, |a, b| a.wrapping_add(b)),
            0x01 => chunk.iter().copied().max().unwrap_or(0),
            0x02 => chunk.iter().copied().min().unwrap_or(0),
            0x03 => chunk.iter().copied().fold(0u8, |a, b| a ^ b),
            _ => chunk[0],
        };
        state.output_data.push(reduced);
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_stride_transform(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let stride = pool.read_u16(offset.wrapping_add(1))? as usize;
    let width = pool.read_u16(offset.wrapping_add(3))? as usize;
    let rows = pool.read_u16(offset.wrapping_add(5))? as usize;
    let op = pool.read_u8(offset.wrapping_add(7))?;

    if stride == 0 || width == 0 || rows == 0 {
        state.output_data.clear();
        state.evaluated = true;
        state.generation += 1;
        return Ok(());
    }

    state.output_data.clear();

    let required = if rows > 0 { (rows - 1) * stride + width } else { 0 };
    if (op == 0x00 || op == 0x01) && width <= stride && required <= input.len() {
        let out_len = width * rows;
        state.output_data.resize(out_len, 0);
        let src = input.as_ptr();
        let dst = state.output_data.as_mut_ptr();
        for y in 0..rows {
            let src_off = y * stride;
            let dst_off = y * width;
            unsafe {
                std::ptr::copy_nonoverlapping(
                    src.add(src_off),
                    dst.add(dst_off),
                    width,
                );
            }
            if op == 0x01 {
                for x in 0..width {
                    unsafe {
                        let p = dst.add(dst_off + x);
                        *p = !*p;
                    }
                }
            }
        }
        let tag = state.output_data.iter().fold(0u8, |a, &b| a.wrapping_add(b));
        state.output_data.push(tag);
        state.output_stride = stride as u16;
        state.output_width = width as u16;
        state.output_rows = rows as u16;
        state.evaluated = true;
        state.generation += 1;
        return Ok(());
    }

    state.output_data.reserve(width * rows);

    for y in 0..rows {
        for x in 0..width {
            let idx = y * stride + x;
            let val = if idx < input.len() { input[idx] } else { 0 };
            let out = match op {
                0x00 => val,
                0x01 => !val,
                0x02 => val.wrapping_add(1),
                0x03 => val.wrapping_sub(1),
                _ => val,
            };
            state.output_data.push(out);
        }
    }

    state.output_stride = width as u16;
    state.output_width = width as u16;
    state.output_rows = rows as u16;
    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_forwarded_stride(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let stride = state.output_stride as usize;
    let width = state.output_width as usize;
    let rows = state.output_rows as usize;
    let declared = state.input_available as usize;
    let available = if declared > 0 { declared } else { input.len() };
    let op = pool.read_u8(offset.wrapping_add(1))?;

    if stride == 0 || width == 0 || rows == 0 {
        state.output_data.clear();
        state.evaluated = true;
        state.generation += 1;
        return Ok(());
    }

    state.output_data.clear();

    if (op == 0x00 || op == 0x01) && width <= stride && available > 0 {
        let mut actual_rows = 0usize;
        state.output_data.resize(width * rows, 0);
        let src = input.as_ptr();
        let dst = state.output_data.as_mut_ptr();
        let mask = (available & 0xFF) as u8;
        for y in 0..rows {
            let src_off = y * stride;
            if src_off + width > available {
                break;
            }
            unsafe {
                std::ptr::copy_nonoverlapping(
                    src.add(src_off),
                    dst.add(y * width),
                    width,
                );
            }
            actual_rows += 1;
        }
        state.output_data.truncate(actual_rows * width);
        for b in &mut state.output_data {
            *b ^= mask;
        }
        let digest = state.output_data.iter().fold(0u8, |a, &b| a ^ b);
        state.output_data.push(digest);
        state.evaluated = true;
        state.generation += 1;
        return Ok(());
    }

    state.output_data.reserve(width * rows);
    for y in 0..rows {
        for x in 0..width {
            let idx = y * stride + x;
            let val = if idx < input.len() { input[idx] } else { 0 };
            state.output_data.push(val);
        }
    }
    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_window(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let window_size = pool.read_u8(offset.wrapping_add(1))? as usize;
    let step = pool.read_u8(offset.wrapping_add(2))? as usize;

    if window_size == 0 || step == 0 || input.len() < window_size {
        state.output_data.clear();
        state.evaluated = true;
        state.generation += 1;
        return Ok(());
    }

    state.output_data.clear();
    let mut pos = 0;
    while pos + window_size <= input.len() {
        let window = &input[pos..pos + window_size];
        let avg: u16 = window.iter().map(|&b| b as u16).sum::<u16>() / window_size as u16;
        state.output_data.push(avg as u8);
        pos += step;
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}
