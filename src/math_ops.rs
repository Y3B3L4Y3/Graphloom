use crate::error::Result;
use crate::node::NodeState;
use crate::value_pool::ValuePool;

pub fn eval_math(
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

    let math_op = pool.read_u8(param_offset)?;
    match math_op {
        0x00 => apply_scale(node_state, input_data, param_offset, pool),
        0x01 => apply_abs_diff(node_state, input_data, param_offset, pool),
        0x02 => apply_clamp(node_state, input_data, param_offset, pool),
        0x03 => apply_lerp(node_state, input_data, param_offset, pool),
        0x04 => apply_hash(node_state, input_data),
        0x05 => apply_stride_math(node_state, input_data, param_offset, pool),
        0x06 => apply_forwarded_math(node_state, input_data, param_offset, pool),
        _ => {
            node_state.output_data = input_data.to_vec();
            node_state.evaluated = true;
            node_state.generation += 1;
            Ok(())
        }
    }
}

fn apply_scale(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let scale_num = pool.read_u8(offset.wrapping_add(1))? as u16;
    let scale_den = pool.read_u8(offset.wrapping_add(2))? as u16;
    let denom = if scale_den == 0 { 1 } else { scale_den };

    state.output_data.clear();
    state.output_data.reserve(input.len());

    for &byte in input {
        let scaled = ((byte as u16) * scale_num / denom).min(255) as u8;
        state.output_data.push(scaled);
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_abs_diff(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let reference = pool.read_u8(offset.wrapping_add(1))?;

    state.output_data.clear();
    state.output_data.reserve(input.len());

    for &byte in input {
        let diff = if byte > reference {
            byte - reference
        } else {
            reference - byte
        };
        state.output_data.push(diff);
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_clamp(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let lo = pool.read_u8(offset.wrapping_add(1))?;
    let hi = pool.read_u8(offset.wrapping_add(2))?;

    state.output_data.clear();
    state.output_data.reserve(input.len());

    for &byte in input {
        state.output_data.push(byte.max(lo).min(hi));
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_lerp(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let target = pool.read_u8(offset.wrapping_add(1))? as u16;
    let alpha = pool.read_u8(offset.wrapping_add(2))? as u16;

    state.output_data.clear();
    state.output_data.reserve(input.len());

    for &byte in input {
        let v = byte as u16;
        let result = (v * (256 - alpha) + target * alpha) / 256;
        state.output_data.push(result as u8);
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_hash(state: &mut NodeState, input: &[u8]) -> Result<()> {
    let mut h: u32 = 0x811c9dc5;
    for &byte in input {
        h ^= byte as u32;
        h = h.wrapping_mul(0x01000193);
    }

    state.output_data.clear();
    state.output_data.extend_from_slice(&h.to_le_bytes());
    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_stride_math(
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
    state.output_data.reserve(width * rows);

    for y in 0..rows {
        for x in 0..width {
            let idx = y * stride + x;
            let val = if idx < input.len() { input[idx] } else { 0 };
            let out = match op {
                0x00 => val.wrapping_add(1),
                0x01 => val.wrapping_sub(1),
                0x02 => val.wrapping_mul(2),
                0x03 => val >> 1,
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

fn apply_forwarded_math(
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

    if stride == 0 || width == 0 || rows == 0 || available == 0 {
        state.output_data.clear();
        state.evaluated = true;
        state.generation += 1;
        return Ok(());
    }

    state.output_data.clear();
    state.output_data.resize(width * rows, 0);
    let src = input.as_ptr();
    let dst = state.output_data.as_mut_ptr();
    for y in 0..rows {
        let src_off = y * stride;
        if src_off + width > available {
            break;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(src.add(src_off), dst.add(y * width), width);
        }
        if op == 0x01 {
            for x in 0..width {
                unsafe {
                    let p = dst.add(y * width + x);
                    *p = (*p).wrapping_add(1);
                }
            }
        }
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}
