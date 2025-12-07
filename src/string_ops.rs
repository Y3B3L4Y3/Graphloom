use crate::error::Result;
use crate::node::NodeState;
use crate::value_pool::ValuePool;

pub fn eval_string(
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

    let str_op = pool.read_u8(param_offset)?;
    match str_op {
        0x00 => apply_upper(node_state, input_data),
        0x01 => apply_lower(node_state, input_data),
        0x02 => apply_trim(node_state, input_data),
        0x03 => apply_pad(node_state, input_data, param_offset, pool),
        0x04 => apply_split(node_state, input_data, param_offset, pool),
        0x05 => apply_encode(node_state, input_data, param_offset, pool),
        _ => {
            node_state.output_data = input_data.to_vec();
            node_state.evaluated = true;
            node_state.generation += 1;
            Ok(())
        }
    }
}

fn apply_upper(state: &mut NodeState, input: &[u8]) -> Result<()> {
    state.output_data.clear();
    state.output_data.reserve(input.len());
    for &b in input {
        if b >= b'a' && b <= b'z' {
            state.output_data.push(b - 32);
        } else {
            state.output_data.push(b);
        }
    }
    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_lower(state: &mut NodeState, input: &[u8]) -> Result<()> {
    state.output_data.clear();
    state.output_data.reserve(input.len());
    for &b in input {
        if b >= b'A' && b <= b'Z' {
            state.output_data.push(b + 32);
        } else {
            state.output_data.push(b);
        }
    }
    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_trim(state: &mut NodeState, input: &[u8]) -> Result<()> {
    let start = input.iter().position(|&b| b != b' ' && b != b'\t' && b != b'\n' && b != b'\r');
    let end = input.iter().rposition(|&b| b != b' ' && b != b'\t' && b != b'\n' && b != b'\r');

    state.output_data.clear();
    if let (Some(s), Some(e)) = (start, end) {
        state.output_data.extend_from_slice(&input[s..=e]);
    }
    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_pad(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let target_len = pool.read_u16(offset.wrapping_add(1))? as usize;
    let pad_byte = pool.read_u8(offset.wrapping_add(3))?;
    let pad_left = pool.read_u8(offset.wrapping_add(4))? != 0;

    state.output_data.clear();
    if input.len() >= target_len {
        state.output_data.extend_from_slice(input);
    } else {
        let pad_count = target_len - input.len();
        if pad_left {
            state.output_data.extend(std::iter::repeat(pad_byte).take(pad_count));
            state.output_data.extend_from_slice(input);
        } else {
            state.output_data.extend_from_slice(input);
            state.output_data.extend(std::iter::repeat(pad_byte).take(pad_count));
        }
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_split(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let delimiter = pool.read_u8(offset.wrapping_add(1))?;
    let field_idx = pool.read_u8(offset.wrapping_add(2))? as usize;

    state.output_data.clear();
    let fields: Vec<&[u8]> = input.split(|&b| b == delimiter).collect();
    if let Some(field) = fields.get(field_idx) {
        state.output_data.extend_from_slice(field);
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn apply_encode(
    state: &mut NodeState,
    input: &[u8],
    offset: u16,
    pool: &ValuePool,
) -> Result<()> {
    let encoding = pool.read_u8(offset.wrapping_add(1))?;

    state.output_data.clear();
    match encoding {
        0x00 => {
            for &b in input {
                let hi = b >> 4;
                let lo = b & 0x0f;
                state.output_data.push(hex_char(hi));
                state.output_data.push(hex_char(lo));
            }
        }
        0x01 => {
            let mut buf = [0u8; 4];
            let mut idx = 0;
            for &b in input {
                buf[idx] = b;
                idx += 1;
                if idx == 3 {
                    state.output_data.push(b64_char(buf[0] >> 2));
                    state.output_data.push(b64_char(((buf[0] & 3) << 4) | (buf[1] >> 4)));
                    state.output_data.push(b64_char(((buf[1] & 0xf) << 2) | (buf[2] >> 6)));
                    state.output_data.push(b64_char(buf[2] & 0x3f));
                    idx = 0;
                }
            }
            if idx > 0 {
                for i in idx..3 { buf[i] = 0; }
                state.output_data.push(b64_char(buf[0] >> 2));
                state.output_data.push(b64_char(((buf[0] & 3) << 4) | (buf[1] >> 4)));
                if idx > 1 {
                    state.output_data.push(b64_char(((buf[1] & 0xf) << 2) | (buf[2] >> 6)));
                }
            }
        }
        _ => {
            state.output_data.extend_from_slice(input);
        }
    }

    state.evaluated = true;
    state.generation += 1;
    Ok(())
}

fn hex_char(nibble: u8) -> u8 {
    match nibble {
        0..=9 => b'0' + nibble,
        10..=15 => b'a' + nibble - 10,
        _ => b'?',
    }
}

fn b64_char(val: u8) -> u8 {
    match val {
        0..=25 => b'A' + val,
        26..=51 => b'a' + val - 26,
        52..=61 => b'0' + val - 52,
        62 => b'+',
        63 => b'/',
        _ => b'=',
    }
}
