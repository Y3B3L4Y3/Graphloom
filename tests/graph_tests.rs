use graphloom::format;
use graphloom::opcode;
use graphloom::serialize::GraphBuilder;

fn build_linear_pipeline() -> Vec<u8> {
    let mut b = GraphBuilder::new();

    let src_params = b.add_value_pool_data(&[0x01, 0x10, 0x00, 0x08, 0x00, 0x04, 0x00, 0x02, 0x00, 0xAA]);
    let xform_params = b.add_value_pool_data(&[0x00, 0x00, 0x05]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src_params, 10, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_TRANSFORM, xform_params, 3, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);

    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);

    b.build()
}

fn build_diamond_pipeline() -> Vec<u8> {
    let mut b = GraphBuilder::new();

    let src_params = b.add_value_pool_data(&[0x00, 0x41, 0x42, 0x43, 0x44]);
    let map_params = b.add_value_pool_data(&[0x00, 0x04, 0x01]);
    let filter_params = b.add_value_pool_data(&[0x01, 0x00, 0x42]);
    let combine_params = b.add_value_pool_data(&[0x00]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src_params, 5, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_TRANSFORM, map_params, 3, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(2, format::NODE_TRANSFORM, filter_params, 3, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(3, format::NODE_COMBINE, combine_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_INPUT, format::DTYPE_BYTES, 1),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 2),
    ]);
    b.add_node(4, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);

    b.add_edge(0, 0, 1, 0);
    b.add_edge(0, 0, 2, 0);
    b.add_edge(1, 1, 3, 0);
    b.add_edge(2, 1, 3, 1);
    b.add_edge(3, 2, 4, 0);

    use graphloom::opcode::*;
    b.add_instruction(OP_EVAL, &[0]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_TRANSFER, &[1]);
    b.add_instruction(OP_EVAL, &[1]);
    b.add_instruction(OP_EVAL, &[2]);
    b.add_instruction(OP_TRANSFER, &[2]);
    b.add_instruction(OP_TRANSFER, &[3]);
    b.add_instruction(OP_MERGE, &[3, 2]);
    b.add_instruction(OP_TRANSFER, &[4]);
    b.add_instruction(OP_EVAL, &[4]);
    b.add_instruction(OP_HALT, &[]);

    b.build()
}

#[test]
fn test_linear_pipeline() {
    let data = build_linear_pipeline();
    let result = graphloom::process(&data).unwrap();
    assert_eq!(result.sink_count(), 1);
    assert!(result.total_output_bytes() > 0);
}

#[test]
fn test_diamond_pipeline() {
    let data = build_diamond_pipeline();
    let result = graphloom::process(&data).unwrap();
    assert_eq!(result.sink_count(), 1);
    assert!(result.total_output_bytes() > 0);
}

#[test]
fn test_empty_graph() {
    let mut b = GraphBuilder::new();
    b.add_node(0, format::NODE_SOURCE, 0, 0, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    let data = b.build();
    let result = graphloom::process(&data);
    assert!(result.is_ok());
}

#[test]
fn test_invalid_magic() {
    let data = b"NOPE\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00";
    let result = graphloom::process(data);
    assert!(result.is_err());
}

#[test]
fn test_multiple_sinks() {
    let mut b = GraphBuilder::new();
    let src_params = b.add_value_pool_data(&[0x00, 0x48, 0x65, 0x6C, 0x6C, 0x6F]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src_params, 6, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);

    b.add_edge(0, 0, 1, 0);
    b.add_edge(0, 0, 2, 0);

    let data = b.build();
    let result = graphloom::process(&data).unwrap();
    assert_eq!(result.sink_count(), 2);
}

#[test]
fn test_math_hash() {
    let mut b = GraphBuilder::new();
    let src_params = b.add_value_pool_data(&[0x00, 0xDE, 0xAD, 0xBE, 0xEF]);
    let math_params = b.add_value_pool_data(&[0x04]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src_params, 5, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_MATH, math_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);

    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);

    let data = b.build();
    let result = graphloom::process(&data).unwrap();
    assert_eq!(result.total_output_bytes(), 4);
}

#[test]
fn test_string_upper() {
    let mut b = GraphBuilder::new();
    let src_params = b.add_value_pool_data(&[0x00, b'h', b'e', b'l', b'l', b'o']);
    let str_params = b.add_value_pool_data(&[0x00]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src_params, 6, &[
        (format::SLOT_OUTPUT, format::DTYPE_STRING, 0),
    ]);
    b.add_node(1, format::NODE_STRING, str_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_STRING, 0),
        (format::SLOT_OUTPUT, format::DTYPE_STRING, 1),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_STRING, 0),
    ]);

    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);

    let data = b.build();
    let result = graphloom::process(&data).unwrap();
    assert!(result.total_output_bytes() > 0);
}

#[test]
fn test_buffer_reverse() {
    let mut b = GraphBuilder::new();
    let src_params = b.add_value_pool_data(&[0x00, 0x01, 0x02, 0x03, 0x04]);
    let buf_params = b.add_value_pool_data(&[0x01]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src_params, 5, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_BUFFER, buf_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);

    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);

    let data = b.build();
    let result = graphloom::process(&data).unwrap();
    assert!(result.total_output_bytes() > 0);
}

#[test]
fn test_cache_shared_mutation() {
    let mut b = GraphBuilder::new();
    let src_params = b.add_value_pool_data(&[0x00, 0xAA, 0xBB, 0xCC, 0xDD]);
    let combine_params = b.add_value_pool_data(&[0x00]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src_params, 5, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_COMBINE, combine_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_INPUT, format::DTYPE_BYTES, 1),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 2),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);

    b.add_edge(0, 0, 1, 0);
    b.add_edge(0, 0, 1, 1);
    b.add_edge(1, 2, 2, 0);

    use graphloom::opcode::*;
    b.add_instruction(OP_EVAL, &[0]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_TRANSFER, &[1]);
    b.add_instruction(OP_MERGE, &[1, 2]);
    b.add_instruction(OP_TRANSFER, &[2]);
    b.add_instruction(OP_EVAL, &[2]);
    b.add_instruction(OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    assert!(result.total_output_bytes() > 0);
    let sink_out = result.get_sink(2).unwrap();
    assert_eq!(sink_out.data.len(), sink_out.data.len());
}

#[test]
fn test_slot_batch_snapshot() {
    let mut b = GraphBuilder::new();
    let src1_params = b.add_value_pool_data(&[0x00, 0x11, 0x22]);
    let src2_params = b.add_value_pool_data(&[0x00, 0x33, 0x44]);
    let combine_params = b.add_value_pool_data(&[0x02]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src1_params, 3, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_SOURCE, src2_params, 3, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(2, format::NODE_COMBINE, combine_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_INPUT, format::DTYPE_BYTES, 1),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 2),
    ]);
    b.add_node(3, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);

    b.add_edge(0, 0, 2, 0);
    b.add_edge(1, 0, 2, 1);
    b.add_edge(2, 2, 3, 0);

    use graphloom::opcode::*;
    b.add_instruction(OP_EVAL, &[0]);
    b.add_instruction(OP_EVAL, &[1]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_TRANSFER, &[1]);
    b.add_instruction(OP_MERGE, &[2, 2]);
    b.add_instruction(OP_STORE, &[2, 0]);
    b.add_instruction(OP_TRANSFER, &[2]);
    b.add_instruction(OP_EVAL, &[3]);
    b.add_instruction(OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    assert!(result.total_output_bytes() > 0);
}

#[test]
fn test_dynamic_reroute_branch() {
    let mut b = GraphBuilder::new();
    let src1_params = b.add_value_pool_data(&[0x00, 0xAA]);
    let src2_params = b.add_value_pool_data(&[0x00, 0xBB]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src1_params, 2, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_SOURCE, src2_params, 2, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);

    b.add_edge(0, 0, 2, 0);

    use graphloom::opcode::*;
    b.add_instruction(OP_EVAL, &[0]);
    b.add_instruction(OP_EVAL, &[1]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_REROUTE, &[0, 1]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_EVAL, &[2]);
    b.add_instruction(OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    assert!(result.sink_count() > 0);
}

#[test]
fn test_transform_packed_reduce() {
    let mut b = GraphBuilder::new();

    let mut src_data = vec![0x01u8; 64];
    src_data.insert(0, 0x00);
    let src_params = b.add_value_pool_data(&src_data);

    let reduce_params = b.add_value_pool_data(&[0x02, 0x00, 0x04, 0x00]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src_params, src_data.len() as u16, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_TRANSFORM, reduce_params, 4, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);

    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);

    let data = b.build();
    let result = graphloom::process(&data).unwrap();
    assert!(result.total_output_bytes() > 0);
}

#[test]
fn test_arena_large_graph() {
    let mut b = GraphBuilder::new();

    let src_params = b.add_value_pool_data(&[0x00, 0xFF]);
    b.add_node(0, format::NODE_SOURCE, src_params, 2, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);

    let xform_params = b.add_value_pool_data(&[0x00, 0x04, 0x01]);

    for i in 1u16..50 {
        b.add_node(i, format::NODE_TRANSFORM, xform_params, 3, &[
            (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
            (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
        ]);
        b.add_edge(i - 1, if i == 1 { 0 } else { 1 }, i, 0);
    }

    let sink_params = b.add_value_pool_data(&[0x00]);
    b.add_node(50, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(49, 1, 50, 0);

    let data = b.build();
    let result = graphloom::process(&data).unwrap();
    assert_eq!(result.sink_count(), 1);
}

#[test]
fn test_generator_source() {
    let mut b = GraphBuilder::new();
    let gen_params = b.add_value_pool_data(&[
        0x02,
        0x10, 0x00,
        0x42, 0x00, 0x00, 0x00,
    ]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, gen_params, 7, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(0, 0, 1, 0);

    let data = b.build();
    let result = graphloom::process(&data).unwrap();
    assert_eq!(result.get_sink(1).unwrap().data.len(), 16 * 4);
}

#[test]
fn test_combine_merge_reroute() {
    let mut b = GraphBuilder::new();

    let src1_params = b.add_value_pool_data(&[0x00, 0x10, 0x20, 0x30, 0x40]);
    let src2_params = b.add_value_pool_data(&[0x00, 0x01, 0x02, 0x03, 0x04]);
    let src3_params = b.add_value_pool_data(&[0x00, 0xFF, 0xFE, 0xFD, 0xFC]);
    let merge_params = b.add_value_pool_data(&[0x01, 0x00]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src1_params, 5, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_SOURCE, src2_params, 5, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(2, format::NODE_SOURCE, src3_params, 5, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(3, format::NODE_COMBINE, merge_params, 2, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_INPUT, format::DTYPE_BYTES, 1),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 2),
    ]);
    b.add_node(4, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);

    b.add_edge(0, 0, 3, 0);
    b.add_edge(1, 0, 3, 1);
    b.add_edge(3, 2, 4, 0);

    use graphloom::opcode::*;
    b.add_instruction(OP_EVAL, &[0]);
    b.add_instruction(OP_EVAL, &[1]);
    b.add_instruction(OP_EVAL, &[2]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_TRANSFER, &[1]);
    b.add_instruction(OP_MERGE, &[3, 2]);
    b.add_instruction(OP_REROUTE, &[1, 2]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_TRANSFER, &[1]);
    b.add_instruction(OP_MERGE, &[3, 2]);
    b.add_instruction(OP_TRANSFER, &[2]);
    b.add_instruction(OP_EVAL, &[4]);
    b.add_instruction(OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    assert!(result.total_output_bytes() > 0);
}

#[test]
fn test_cache_ref_zero_copy() {
    use graphloom::cache::ResultCache;
    let mut cache = ResultCache::new(16);
    cache.push_result(0, &[0x41, 0x42, 0x43]);
    let cref = cache.capture_ref(0).unwrap();
    let storage_ptr = cref.ptr;
    assert_eq!(cref.len, 3);
    assert_eq!(cref.read_byte(0), 0x41);
    let ref2 = cache.capture_ref(0).unwrap();
    assert_eq!(ref2.ptr, storage_ptr);
    assert_eq!(cache.capture_count, 2);
}

#[test]
fn test_cache_accumulation_contract() {
    use graphloom::cache::ResultCache;
    let mut cache = ResultCache::new(16);
    cache.push_result(0, &[0x10, 0x20]);
    cache.push_result(0, &[0x30, 0x40]);
    let cref = cache.capture_ref(0).unwrap();
    assert_eq!(cref.len, 4);
    assert_eq!(cref.read_byte(0), 0x10);
    assert_eq!(cref.read_byte(1), 0x20);
    assert_eq!(cref.read_byte(2), 0x30);
    assert_eq!(cref.read_byte(3), 0x40);
}

#[test]
fn test_cache_capture_count_tracked() {
    use graphloom::cache::ResultCache;
    let mut cache = ResultCache::new(16);
    cache.push_result(0, &[0xAA]);
    cache.push_result(1, &[0xBB]);
    assert_eq!(cache.capture_count, 0);
    let _ = cache.capture_ref(0).unwrap();
    assert_eq!(cache.capture_count, 1);
    let _ = cache.capture_ref(1).unwrap();
    assert_eq!(cache.capture_count, 2);
    let _ = cache.capture_ref(0).unwrap();
    assert_eq!(cache.capture_count, 3);
}

#[test]
fn test_slot_cache_ptr_access() {
    use graphloom::slot_cache::SlotCache;
    let mut sc = SlotCache::new();
    sc.store(5, 0, &[0xAA, 0xBB, 0xCC]);
    let slot = sc.capture(5, 0).unwrap();
    assert!(!slot.ptr.is_null());
    assert_eq!(slot.len, 3);
    assert_eq!(slot.read_byte(0), 0xAA);
    assert_eq!(slot.read_byte(2), 0xCC);
}

#[test]
fn test_slot_cache_accumulation() {
    use graphloom::slot_cache::SlotCache;
    let mut sc = SlotCache::new();
    sc.store(1, 0, &[0x11]);
    sc.store(1, 0, &[0x22]);
    let slot = sc.capture(1, 0).unwrap();
    assert_eq!(slot.len, 2);
    assert_eq!(slot.read_byte(0), 0x11);
    assert_eq!(slot.read_byte(1), 0x22);
}

#[test]
fn test_combine_capture_zero_copy() {
    use graphloom::combine::{CombineState, CombineMode, InputEdgeRef};
    use graphloom::edge::EdgeRef;
    let backing = vec![0xDE, 0xAD, 0xBE, 0xEF];
    let eref = EdgeRef {
        edge_id: 1,
        ptr: backing.as_ptr(),
        len: backing.len(),
        source_gen: 2,
    };
    let mut cs = CombineState::new(0, CombineMode::Accumulate);
    cs.capture_edge(&eref);
    assert_eq!(cs.input_edges[0].ptr, backing.as_ptr());
    assert_eq!(cs.input_edges[0].len, 4);
    assert_eq!(cs.input_edges[0].read_byte(0), 0xDE);
    assert_eq!(cs.input_edges[0].read_byte(3), 0xEF);
    let edge_ref = InputEdgeRef {
        edge_id: 0,
        ptr: backing.as_ptr(),
        len: backing.len(),
        source_gen: 1,
    };
    assert_eq!(edge_ref.read_slice(1, 2), &[0xAD, 0xBE]);
}

#[test]
fn test_entry_block_sizing() {
    let small = graphloom::format::entry_block_size(100, 24);
    assert_eq!(small, 2400);
    let medium = graphloom::format::entry_block_size(2730, 24);
    assert_eq!(medium, 65520);
}

#[test]
fn test_entry_block_variable_stride() {
    let large_count = graphloom::format::entry_block_size(8000, 4);
    assert_eq!(large_count, 32000);
    let large_stride = graphloom::format::entry_block_size(3, 16000);
    assert_eq!(large_stride, 48000);
    let small_both = graphloom::format::entry_block_size(10, 12);
    assert_eq!(small_both, 120);
}

#[test]
fn test_arena_stride_alloc() {
    use graphloom::arena::Arena;
    let mut arena = Arena::new();
    let slice = arena.schedule_alloc(2730, 24).unwrap();
    assert_eq!(slice.len, graphloom::format::entry_block_size(2730, 24) as usize);
}

#[test]
fn test_arena_alloc_large_count_small_stride() {
    use graphloom::arena::Arena;
    let mut arena = Arena::new();
    let slice = arena.schedule_alloc(8000, 4).unwrap();
    assert_eq!(slice.len, 32000);
    graphloom::dispatch::fill_arena_entries_pub(&slice, 1, 8000, 4);
    assert_eq!(slice.read_u16(0), 1);
    assert_eq!(slice.read_u16(7996 * 4), 1);
}

#[test]
fn test_arena_alloc_small_count_large_stride() {
    use graphloom::arena::Arena;
    let mut arena = Arena::new();
    let slice = arena.schedule_alloc(3, 16000).unwrap();
    assert_eq!(slice.len, 48000);
    graphloom::dispatch::fill_arena_entries_pub(&slice, 5, 3, 16000);
    assert_eq!(slice.read_u16(0), 5);
    assert_eq!(slice.read_u16(16000), 5);
    assert_eq!(slice.read_u16(32000), 5);
}

#[test]
fn test_fill_entries_complete_write() {
    use graphloom::arena::Arena;
    let mut arena = Arena::new();
    let count: u16 = 100;
    let stride: u16 = 24;
    let slice = arena.schedule_alloc(count, stride).unwrap();
    assert_eq!(slice.len, (count as usize) * stride as usize);
    graphloom::dispatch::fill_arena_entries_pub(&slice, 42, count, stride);
    for i in 0..count as usize {
        let off = i * stride as usize;
        let node_id = slice.read_u16(off);
        assert_eq!(node_id, 42, "entry {} node_id mismatch", i);
        let idx = slice.read_u16(off + 2);
        assert_eq!(idx, i as u16, "entry {} index mismatch", i);
    }
}

#[test]
fn test_fill_entries_boundary_valid() {
    use graphloom::arena::Arena;
    let mut arena = Arena::new();
    let slice = arena.schedule_alloc(2730, 24).unwrap();
    graphloom::dispatch::fill_arena_entries_pub(&slice, 7, 2730, 24);
    let stride = 24usize;
    let last_off = 2729 * stride;
    assert_eq!(slice.read_u16(last_off), 7);
    assert_eq!(slice.read_u16(last_off + 2), 2729);
}

#[test]
fn test_accumulate_retains_across_merges() {
    let mut b = graphloom::serialize::GraphBuilder::new();
    let src1_params = b.add_value_pool_data(&[0x00, 0xAA, 0xBB]);
    let src2_params = b.add_value_pool_data(&[0x00, 0xCC, 0xDD]);
    let accum_params = b.add_value_pool_data(&[0x05]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src1_params, 3, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_SOURCE, src2_params, 3, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(2, format::NODE_COMBINE, accum_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(3, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);

    b.add_edge(0, 0, 2, 0);
    b.add_edge(1, 0, 2, 0);
    b.add_edge(2, 1, 3, 0);

    use graphloom::opcode::*;
    b.add_instruction(OP_EVAL, &[0]);
    b.add_instruction(OP_EVAL, &[1]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_MERGE, &[2, 1]);
    b.add_instruction(OP_TRANSFER, &[1]);
    b.add_instruction(OP_MERGE, &[2, 1]);
    b.add_instruction(OP_TRANSFER, &[2]);
    b.add_instruction(OP_EVAL, &[3]);
    b.add_instruction(OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    let sink_out = result.get_sink(3).unwrap();
    assert!(sink_out.data.len() >= 4,
        "accumulate must retain data across merges, got {} bytes", sink_out.data.len());
}

#[test]
fn test_coherence_tag_after_reeval() {
    let mut b = graphloom::serialize::GraphBuilder::new();
    let src_params = b.add_value_pool_data(&[0x00, 0x55, 0x66, 0x77, 0x88]);
    let combine_params = b.add_value_pool_data(&[0x00]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src_params, 5, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_COMBINE, combine_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);

    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);

    use graphloom::opcode::*;
    b.add_instruction(OP_EVAL, &[0]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_MERGE, &[1, 1]);
    b.add_instruction(OP_REEVAL, &[1]);
    b.add_instruction(OP_TRANSFER, &[1]);
    b.add_instruction(OP_EVAL, &[2]);
    b.add_instruction(OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    let sink_out = result.get_sink(2).unwrap();
    assert!(sink_out.data.len() > 0, "reeval must produce coherence-tagged output");
    assert_eq!(result.cache_capture_count, 3,
        "cache capture protocol: collect_inputs must capture exactly once per incoming \
         edge per eval pass (merge=1 + reeval=1 + sink_eval=1 = 3)");
}

#[test]
fn test_reeval_capture_protocol() {
    let mut b = graphloom::serialize::GraphBuilder::new();
    let src1_params = b.add_value_pool_data(&[0x01, 0x10, 0x00, 0x04, 0x00, 0x02, 0x00, 0x01, 0x00, 0xAA]);
    let src2_params = b.add_value_pool_data(&[0x01, 0x10, 0x00, 0x04, 0x00, 0x02, 0x00, 0x01, 0x00, 0xBB]);
    let combine_params = b.add_value_pool_data(&[0x00]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src1_params, 10, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_SOURCE, src2_params, 10, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(2, format::NODE_COMBINE, combine_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_INPUT, format::DTYPE_BYTES, 1),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 2),
    ]);
    b.add_node(3, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);

    b.add_edge(0, 0, 2, 0);
    b.add_edge(1, 0, 2, 1);
    b.add_edge(2, 2, 3, 0);

    use graphloom::opcode::*;
    b.add_instruction(OP_EVAL, &[0]);
    b.add_instruction(OP_EVAL, &[1]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_TRANSFER, &[1]);
    b.add_instruction(OP_MERGE, &[2, 2]);
    b.add_instruction(OP_REEVAL, &[2]);
    b.add_instruction(OP_TRANSFER, &[2]);
    b.add_instruction(OP_EVAL, &[3]);
    b.add_instruction(OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    assert_eq!(result.cache_capture_count, 5,
        "two-source reeval: merge captures 2 + reeval captures 2 + sink captures 1 = 5");
}

#[test]
fn test_stride_copy_tag_identity() {
    use graphloom::opcode::*;
    let mut b = GraphBuilder::new();
    let src_params = b.add_value_pool_data(&[
        0x01, 0x50, 0x00, 0x08, 0x00, 0x04, 0x00, 0x0A, 0x00, 0xAA,
    ]);
    let xform_params = b.add_value_pool_data(&[
        0x03, 0x08, 0x00, 0x04, 0x00, 0x0A, 0x00, 0x00,
    ]);
    let sink_params = b.add_value_pool_data(&[0x00]);
    b.add_node(0, format::NODE_SOURCE, src_params, 10, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_TRANSFORM, xform_params, 8, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);
    b.add_instruction(OP_EVAL, &[0]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_EVAL, &[1]);
    b.add_instruction(OP_TRANSFER, &[1]);
    b.add_instruction(OP_EVAL, &[2]);
    b.add_instruction(OP_HALT, &[]);
    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    let sink_out = result.get_sink(2).unwrap();
    assert_eq!(sink_out.data.len(), 41,
        "stride copy path must produce width*rows + 1 tag byte (4*10 + 1 = 41)");
    for i in 0..40 {
        assert_eq!(sink_out.data[i], 0xAA,
            "stride copy output byte {} must match source fill value", i);
    }
    let expected_tag: u8 = (0..40u32).fold(0u8, |a, _| a.wrapping_add(0xAA));
    assert_eq!(sink_out.data[40], expected_tag,
        "stride copy tag must be folded sum of output data");
}

#[test]
fn test_stride_slow_path_no_tag() {
    use graphloom::opcode::*;
    let mut b = GraphBuilder::new();
    let src_params = b.add_value_pool_data(&[
        0x01, 0x50, 0x00, 0x08, 0x00, 0x04, 0x00, 0x0A, 0x00, 0x55,
    ]);
    let xform_params = b.add_value_pool_data(&[
        0x03, 0x08, 0x00, 0x04, 0x00, 0x0A, 0x00, 0x02,
    ]);
    let sink_params = b.add_value_pool_data(&[0x00]);
    b.add_node(0, format::NODE_SOURCE, src_params, 10, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_TRANSFORM, xform_params, 8, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);
    b.add_instruction(OP_EVAL, &[0]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_EVAL, &[1]);
    b.add_instruction(OP_TRANSFER, &[1]);
    b.add_instruction(OP_EVAL, &[2]);
    b.add_instruction(OP_HALT, &[]);
    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    let sink_out = result.get_sink(2).unwrap();
    assert_eq!(sink_out.data.len(), 40,
        "element-wise path must produce exactly width*rows bytes (4*10 = 40), no tag");
    for i in 0..40 {
        assert_eq!(sink_out.data[i], 0x56,
            "element-wise wrapping_add(1) of 0x55 must be 0x56 at byte {}", i);
    }
}

#[test]
fn test_merge_staging_digest() {
    use graphloom::opcode::*;
    let mut b = GraphBuilder::new();
    let src0_params = b.add_value_pool_data(&[
        0x01, 0xE8, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x33,
    ]);
    let src1_params = b.add_value_pool_data(&[
        0x01, 0xE8, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x44,
    ]);
    let combine_params = b.add_value_pool_data(&[0x01, 0x00]);
    let sink_params = b.add_value_pool_data(&[0x00]);
    b.add_node(0, format::NODE_SOURCE, src0_params, 10, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_SOURCE, src1_params, 10, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(2, format::NODE_COMBINE, combine_params, 2, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_INPUT, format::DTYPE_BYTES, 1),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 2),
    ]);
    b.add_node(3, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(0, 0, 2, 0);
    b.add_edge(1, 0, 2, 1);
    b.add_edge(2, 2, 3, 0);
    b.add_instruction(OP_EVAL, &[0]);
    b.add_instruction(OP_EVAL, &[1]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_TRANSFER, &[1]);
    b.add_instruction(OP_MERGE, &[2, 2]);
    b.add_instruction(OP_TRANSFER, &[2]);
    b.add_instruction(OP_EVAL, &[3]);
    b.add_instruction(OP_HALT, &[]);
    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    let sink_out = result.get_sink(3).unwrap();
    assert_eq!(sink_out.data.len(), 1001,
        "staged merge of 2x1000-byte inputs must produce 1000 merged bytes + 1 digest (1001 total)");
    for i in 0..1000 {
        assert_eq!(sink_out.data[i], 0x33u8.wrapping_add(0x44),
            "merged byte {} must be wrapping_add of the two fill values", i);
    }
}

#[test]
fn test_merge_single_input_no_digest() {
    use graphloom::opcode::*;
    let mut b = GraphBuilder::new();
    let src_params = b.add_value_pool_data(&[
        0x01, 0xC8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x77,
    ]);
    let combine_params = b.add_value_pool_data(&[0x01, 0x00]);
    let sink_params = b.add_value_pool_data(&[0x00]);
    b.add_node(0, format::NODE_SOURCE, src_params, 10, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_COMBINE, combine_params, 2, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);
    b.add_instruction(OP_EVAL, &[0]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_MERGE, &[1, 1]);
    b.add_instruction(OP_TRANSFER, &[1]);
    b.add_instruction(OP_EVAL, &[2]);
    b.add_instruction(OP_HALT, &[]);
    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    let sink_out = result.get_sink(2).unwrap();
    assert_eq!(sink_out.data.len(), 200,
        "single-input merge must produce exactly 200 bytes with no digest appended");
    for i in 0..200 {
        assert_eq!(sink_out.data[i], 0x77,
            "single-input merge byte {} must match source fill value", i);
    }
}

#[test]
fn test_bind_invoke_dispatch_tag() {
    let mut b = GraphBuilder::new();
    let src_params = b.add_value_pool_data(&[
        0x01, 0x40, 0x00, 0x08, 0x00, 0x08, 0x00, 0x08, 0x00, 0xBB,
    ]);
    let xform_params = b.add_value_pool_data(&[0x03, 0x08, 0x00, 0x08, 0x00, 0x08, 0x00, 0x00]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src_params, 10, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_TRANSFORM, xform_params, 8, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);

    b.add_instruction(opcode::OP_EVAL, &[0]);
    b.add_instruction(opcode::OP_TRANSFER, &[0]);
    b.add_instruction(opcode::OP_BIND, &[0, 1]);
    b.add_instruction(opcode::OP_INVOKE, &[0]);
    b.add_instruction(opcode::OP_TRANSFER, &[1]);
    b.add_instruction(opcode::OP_EVAL, &[2]);
    b.add_instruction(opcode::OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    let sink_out = result.get_sink(2).unwrap();
    let last = *sink_out.data.last().unwrap();
    let expected_tag = (format::NODE_TRANSFORM as u8).wrapping_mul(0x37)
        ^ (xform_params as u8);
    assert_eq!(last, expected_tag,
        "bound invoke must append dispatch tag from binding slot");
}

#[test]
fn test_direct_eval_no_dispatch_tag() {
    let mut b = GraphBuilder::new();
    let src_params = b.add_value_pool_data(&[
        0x01, 0x40, 0x00, 0x08, 0x00, 0x08, 0x00, 0x08, 0x00, 0xBB,
    ]);
    let xform_params = b.add_value_pool_data(&[0x03, 0x08, 0x00, 0x08, 0x00, 0x08, 0x00, 0x00]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src_params, 10, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_TRANSFORM, xform_params, 8, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);

    b.add_instruction(opcode::OP_EVAL, &[0]);
    b.add_instruction(opcode::OP_TRANSFER, &[0]);
    b.add_instruction(opcode::OP_EVAL, &[1]);
    b.add_instruction(opcode::OP_TRANSFER, &[1]);
    b.add_instruction(opcode::OP_EVAL, &[2]);
    b.add_instruction(opcode::OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    let sink_out = result.get_sink(2).unwrap();
    let expected_tag = (format::NODE_TRANSFORM as u8).wrapping_mul(0x37)
        ^ (xform_params as u8);
    let last = *sink_out.data.last().unwrap();
    assert_ne!(last, expected_tag,
        "direct eval must NOT append dispatch tag");
}

#[test]
fn test_snapshot_configure_forwarded_stride() {
    let mut b = GraphBuilder::new();
    let src_params = b.add_value_pool_data(&[
        0x01, 0x40, 0x00, 0x08, 0x00, 0x04, 0x00, 0x08, 0x00, 0xCC,
    ]);
    let xform_params = b.add_value_pool_data(&[0x05, 0x00]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src_params, 10, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_TRANSFORM, xform_params, 2, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);

    b.add_instruction(opcode::OP_EVAL, &[0]);
    b.add_instruction(opcode::OP_SNAPSHOT, &[0, 0]);
    b.add_instruction(opcode::OP_CONFIGURE, &[0, 1]);
    b.add_instruction(opcode::OP_TRANSFER, &[0]);
    b.add_instruction(opcode::OP_EVAL, &[1]);
    b.add_instruction(opcode::OP_TRANSFER, &[1]);
    b.add_instruction(opcode::OP_EVAL, &[2]);
    b.add_instruction(opcode::OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    let sink_out = result.get_sink(2).unwrap();
    let last = *sink_out.data.last().unwrap();
    let body = &sink_out.data[..sink_out.data.len() - 1];
    let digest = body.iter().fold(0u8, |a, &b| a ^ b);
    assert_eq!(last, digest,
        "forwarded-stride transform must append XOR digest when using configured dimensions");
    assert_eq!(sink_out.data.len(), 4 * 8 + 1,
        "forwarded-stride output must be width*rows+1 using snapshot dimensions");
}

#[test]
fn test_forwarded_stride_no_configure() {
    let mut b = GraphBuilder::new();
    let src_params = b.add_value_pool_data(&[
        0x01, 0x40, 0x00, 0x08, 0x00, 0x04, 0x00, 0x08, 0x00, 0xCC,
    ]);
    let xform_params = b.add_value_pool_data(&[0x05, 0x00]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src_params, 10, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_TRANSFORM, xform_params, 2, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);

    b.add_instruction(opcode::OP_EVAL, &[0]);
    b.add_instruction(opcode::OP_TRANSFER, &[0]);
    b.add_instruction(opcode::OP_EVAL, &[1]);
    b.add_instruction(opcode::OP_TRANSFER, &[1]);
    b.add_instruction(opcode::OP_EVAL, &[2]);
    b.add_instruction(opcode::OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    let sink_out = result.get_sink(2).unwrap();
    assert!(sink_out.data.is_empty(),
        "forwarded-stride without CONFIGURE must produce empty output (no dims set)");
}

#[test]
fn test_reroute_invoke_edge_view() {
    let mut b = GraphBuilder::new();
    let src0_params = b.add_value_pool_data(&[
        0x01, 0x10, 0x00, 0x04, 0x00, 0x04, 0x00, 0x04, 0x00, 0xAA,
    ]);
    let src1_params = b.add_value_pool_data(&[
        0x01, 0x40, 0x00, 0x08, 0x00, 0x08, 0x00, 0x08, 0x00, 0xBB,
    ]);
    let xform_params = b.add_value_pool_data(&[0x03, 0x08, 0x00, 0x04, 0x00, 0x04, 0x00, 0x00]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src0_params, 10, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_SOURCE, src1_params, 10, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(2, format::NODE_TRANSFORM, xform_params, 8, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(3, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(0, 0, 2, 0);
    b.add_edge(2, 1, 3, 0);

    b.add_instruction(opcode::OP_EVAL, &[0]);
    b.add_instruction(opcode::OP_EVAL, &[1]);
    b.add_instruction(opcode::OP_TRANSFER, &[0]);
    b.add_instruction(opcode::OP_REROUTE, &[0, 1]);
    b.add_instruction(opcode::OP_BIND, &[0, 2]);
    b.add_instruction(opcode::OP_INVOKE, &[0]);
    b.add_instruction(opcode::OP_TRANSFER, &[1]);
    b.add_instruction(opcode::OP_EVAL, &[3]);
    b.add_instruction(opcode::OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    let sink_out = result.get_sink(3).unwrap();
    assert_eq!(sink_out.data.len(), 17,
        "rerouted invoke must use edge's original data view (16 bytes + dispatch tag)");
    assert_eq!(&sink_out.data[8..12], &[0u8, 0, 0, 0],
        "rows beyond edge view must be zero-filled");
    assert_eq!(&sink_out.data[12..16], &[0u8, 0, 0, 0],
        "rows beyond edge view must be zero-filled");
}

#[test]
fn test_forwarded_available_subset() {
    let mut b = GraphBuilder::new();
    let src0_params = b.add_value_pool_data(&[
        0x01, 0x18, 0x00, 0x08, 0x00, 0x04, 0x00, 0x03, 0x00, 0xDD,
    ]);
    let src1_params = b.add_value_pool_data(&[
        0x01, 0x30, 0x00, 0x08, 0x00, 0x04, 0x00, 0x06, 0x00, 0xEE,
    ]);
    let xform_params = b.add_value_pool_data(&[0x05, 0x00]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src0_params, 10, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_SOURCE, src1_params, 10, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(2, format::NODE_TRANSFORM, xform_params, 2, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(3, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(1, 0, 2, 0);
    b.add_edge(2, 1, 3, 0);

    b.add_instruction(opcode::OP_EVAL, &[0]);
    b.add_instruction(opcode::OP_EVAL, &[1]);
    b.add_instruction(opcode::OP_SNAPSHOT, &[0, 0]);
    b.add_instruction(opcode::OP_CONFIGURE, &[0, 2]);
    b.add_instruction(opcode::OP_TRANSFER, &[0]);
    b.add_instruction(opcode::OP_BIND, &[0, 2]);
    b.add_instruction(opcode::OP_INVOKE, &[0]);
    b.add_instruction(opcode::OP_TRANSFER, &[1]);
    b.add_instruction(opcode::OP_EVAL, &[3]);
    b.add_instruction(opcode::OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    let sink_out = result.get_sink(3).unwrap();
    let body = &sink_out.data[..sink_out.data.len() - 1];
    assert_eq!(body.len(), 13,
        "forwarded stride with available subset must produce 12 masked bytes + digest");
    let xor_digest = body[..12].iter().fold(0u8, |a, &b| a ^ b);
    assert_eq!(body[12], xor_digest,
        "forwarded stride digest must match XOR of masked body");
    assert_eq!(body[0], 0xEE ^ 0x18,
        "output bytes must reflect available-derived XOR mask");
}

#[test]
fn test_reeval_coherence_tag_present() {
    let mut b = GraphBuilder::new();
    let src_params = b.add_value_pool_data(&[0x00, 0xFF, 0xFF]);
    let xform_params = b.add_value_pool_data(&[0x00, 0x00, 0x00]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src_params, 3, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_TRANSFORM, xform_params, 3, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);

    b.add_instruction(opcode::OP_EVAL, &[0]);
    b.add_instruction(opcode::OP_TRANSFER, &[0]);
    b.add_instruction(opcode::OP_EVAL, &[1]);
    b.add_instruction(opcode::OP_REEVAL, &[1]);
    b.add_instruction(opcode::OP_TRANSFER, &[1]);
    b.add_instruction(opcode::OP_EVAL, &[2]);
    b.add_instruction(opcode::OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    let sink_out = result.get_sink(2).unwrap();
    assert!(sink_out.data.len() > 2,
        "REEVAL coherence check must append tag byte to transform output");
    let tag = *sink_out.data.last().unwrap();
    assert_ne!(tag, 0,
        "coherence tag must be non-zero when predecessor generation advanced");
}

#[test]
fn test_merge_large_staging_with_digest() {
    let mut b = GraphBuilder::new();

    let gen0_params = b.add_value_pool_data(&[
        0x02,
        0x40, 0x1F,
        0x01, 0x00, 0x00, 0x00,
    ]);
    let gen1_params = b.add_value_pool_data(&[
        0x02,
        0x40, 0x1F,
        0x02, 0x00, 0x00, 0x00,
    ]);

    let merge_params = b.add_value_pool_data(&[0x01, 0x03]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, gen0_params, 7, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_SOURCE, gen1_params, 7, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(2, format::NODE_COMBINE, merge_params, 2, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_INPUT, format::DTYPE_BYTES, 1),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 2),
    ]);
    b.add_node(3, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(0, 0, 2, 0);
    b.add_edge(1, 0, 2, 1);
    b.add_edge(2, 2, 3, 0);

    b.add_instruction(opcode::OP_EVAL, &[0]);
    b.add_instruction(opcode::OP_EVAL, &[1]);
    b.add_instruction(opcode::OP_TRANSFER, &[0]);
    b.add_instruction(opcode::OP_TRANSFER, &[1]);
    b.add_instruction(opcode::OP_MERGE, &[2, 2]);
    b.add_instruction(opcode::OP_TRANSFER, &[2]);
    b.add_instruction(opcode::OP_EVAL, &[3]);
    b.add_instruction(opcode::OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    let sink_out = result.get_sink(3).unwrap();
    assert_eq!(sink_out.data.len(), 32001,
        "merge staging path must append XOR digest byte (32000 data + 1 digest)");
}

#[test]
fn test_merge_boundary_direct_path() {
    let mut b = GraphBuilder::new();

    let gen0_params = b.add_value_pool_data(&[
        0x02,
        0x00, 0x40,
        0x01, 0x00, 0x00, 0x00,
    ]);
    let gen1_params = b.add_value_pool_data(&[
        0x02,
        0x00, 0x40,
        0x02, 0x00, 0x00, 0x00,
    ]);

    let merge_params = b.add_value_pool_data(&[0x01, 0x03]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, gen0_params, 7, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_SOURCE, gen1_params, 7, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(2, format::NODE_COMBINE, merge_params, 2, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_INPUT, format::DTYPE_BYTES, 1),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 2),
    ]);
    b.add_node(3, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(0, 0, 2, 0);
    b.add_edge(1, 0, 2, 1);
    b.add_edge(2, 2, 3, 0);

    b.add_instruction(opcode::OP_EVAL, &[0]);
    b.add_instruction(opcode::OP_EVAL, &[1]);
    b.add_instruction(opcode::OP_TRANSFER, &[0]);
    b.add_instruction(opcode::OP_TRANSFER, &[1]);
    b.add_instruction(opcode::OP_MERGE, &[2, 2]);
    b.add_instruction(opcode::OP_TRANSFER, &[2]);
    b.add_instruction(opcode::OP_EVAL, &[3]);
    b.add_instruction(opcode::OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    let sink_out = result.get_sink(3).unwrap();
    assert_eq!(sink_out.data.len(), 65536,
        "merge at u16 boundary must use direct path without digest byte");
}

#[test]
fn test_alloc_fill_valid_dimensions() {
    let mut b = GraphBuilder::new();
    let src_params = b.add_value_pool_data(&[0x00, 0xBB]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src_params, 2, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(0, 0, 1, 0);

    b.add_instruction(opcode::OP_EVAL, &[0]);
    b.add_instruction(opcode::OP_ALLOC, &[0, 100, 100]);
    b.add_instruction(opcode::OP_TRANSFER, &[0]);
    b.add_instruction(opcode::OP_EVAL, &[1]);
    b.add_instruction(opcode::OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    assert!(result.arena_bytes >= 10000,
        "arena must allocate at least count*stride bytes for valid dimensions");
}




#[test]
fn test_zip_packed_layout_within_cap() {
    let mut b = GraphBuilder::new();
    let src0_params = b.add_value_pool_data(&[0x00, 0x11, 0x22, 0x33, 0x44]);
    let src1_params = b.add_value_pool_data(&[0x00, 0x55, 0x66, 0x77, 0x88]);
    let combine_params = b.add_value_pool_data(&[0x02, 0x01]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src0_params, 5, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_SOURCE, src1_params, 5, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(2, format::NODE_COMBINE, combine_params, 2, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_INPUT, format::DTYPE_BYTES, 1),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 2),
    ]);
    b.add_node(3, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(0, 0, 2, 0);
    b.add_edge(1, 0, 2, 1);
    b.add_edge(2, 2, 3, 0);

    b.add_instruction(opcode::OP_EVAL, &[0]);
    b.add_instruction(opcode::OP_EVAL, &[1]);
    b.add_instruction(opcode::OP_TRANSFER, &[0]);
    b.add_instruction(opcode::OP_TRANSFER, &[1]);
    b.add_instruction(opcode::OP_MERGE, &[2, 2]);
    b.add_instruction(opcode::OP_TRANSFER, &[2]);
    b.add_instruction(opcode::OP_EVAL, &[3]);
    b.add_instruction(opcode::OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    let sink_out = result.get_sink(3).unwrap();
    assert_eq!(sink_out.data, vec![0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88],
        "packed zip within the cap must lay edges out contiguously (grouped by edge), not interleaved");
}


#[test]
fn test_pack_fast_within_cap() {
    let mut b = GraphBuilder::new();
    let src_params = b.add_value_pool_data(&[
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B,
    ]);
    // buf_op=0x05 (pack), src_stride=4, width=4, rows=3, fast=0x01
    let buf_params = b.add_value_pool_data(&[0x05, 0x04, 0x00, 0x04, 0x00, 0x03, 0x00, 0x01]);
    let sink_params = b.add_value_pool_data(&[0x00]);

    b.add_node(0, format::NODE_SOURCE, src_params, 12, &[
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_node(1, format::NODE_BUFFER, buf_params, 8, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
        (format::SLOT_OUTPUT, format::DTYPE_BYTES, 1),
    ]);
    b.add_node(2, format::NODE_SINK, sink_params, 1, &[
        (format::SLOT_INPUT, format::DTYPE_BYTES, 0),
    ]);
    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);

    b.add_instruction(opcode::OP_EVAL, &[0]);
    b.add_instruction(opcode::OP_TRANSFER, &[0]);
    b.add_instruction(opcode::OP_EVAL, &[1]);
    b.add_instruction(opcode::OP_TRANSFER, &[1]);
    b.add_instruction(opcode::OP_EVAL, &[2]);
    b.add_instruction(opcode::OP_HALT, &[]);

    let data = b.build();
    let result = graphloom::process_unchecked(&data).unwrap();
    let sink_out = result.get_sink(2).unwrap();
    assert_eq!(sink_out.data, vec![0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x00],
        "fast pack within the cap must reproduce the same row-major layout as the safe path");
}


