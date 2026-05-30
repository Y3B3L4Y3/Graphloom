use graphloom::format;
use graphloom::opcode::*;
use graphloom::serialize::GraphBuilder;
use std::fs;
use std::path::Path;

fn main() {
    let corpus_dir = Path::new("fuzz/corpus/decode_fuzzer");
    fs::create_dir_all(corpus_dir).unwrap();

    fs::write(corpus_dir.join("linear.glb"), build_linear()).unwrap();
    fs::write(corpus_dir.join("diamond.glb"), build_diamond()).unwrap();
    fs::write(corpus_dir.join("reeval.glb"), build_reeval()).unwrap();
    fs::write(corpus_dir.join("reroute.glb"), build_reroute()).unwrap();
    fs::write(corpus_dir.join("multi_stage.glb"), build_multi_stage()).unwrap();
    fs::write(corpus_dir.join("loop.glb"), build_loop()).unwrap();
    fs::write(corpus_dir.join("stride.glb"), build_stride_transform()).unwrap();
    fs::write(corpus_dir.join("large_chain.glb"), build_large_chain()).unwrap();

    let pipeline_dir = Path::new("fuzz/corpus/pipeline_fuzzer");
    fs::create_dir_all(pipeline_dir).unwrap();

    for name in &["linear", "diamond", "reeval", "reroute", "multi_stage", "loop", "stride", "large_chain"] {
        let src = corpus_dir.join(format!("{}.glb", name));
        let dst = pipeline_dir.join(format!("{}.glb", name));
        fs::copy(src, dst).unwrap();
    }

    println!("Generated seed corpus");
}

fn build_linear() -> Vec<u8> {
    let mut b = GraphBuilder::new();
    let sp = b.add_value_pool_data(&[0x01, 0x10, 0x00, 0x08, 0x00, 0x04, 0x00, 0x02, 0x00, 0xAA]);
    let tp = b.add_value_pool_data(&[0x00, 0x00, 0x05]);
    let kp = b.add_value_pool_data(&[0x00]);
    b.add_node(0, format::NODE_SOURCE, sp, 10, &[(1, 0, 0)]);
    b.add_node(1, format::NODE_TRANSFORM, tp, 3, &[(0, 0, 0), (1, 0, 1)]);
    b.add_node(2, format::NODE_SINK, kp, 1, &[(0, 0, 0)]);
    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);
    b.build()
}

fn build_diamond() -> Vec<u8> {
    let mut b = GraphBuilder::new();
    let sp = b.add_value_pool_data(&[0x00, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48]);
    let mp = b.add_value_pool_data(&[0x00, 0x04, 0x01]);
    let fp = b.add_value_pool_data(&[0x01, 0x00, 0x42]);
    let cp = b.add_value_pool_data(&[0x00]);
    let kp = b.add_value_pool_data(&[0x00]);
    b.add_node(0, format::NODE_SOURCE, sp, 9, &[(1, 0, 0)]);
    b.add_node(1, format::NODE_TRANSFORM, mp, 3, &[(0, 0, 0), (1, 0, 1)]);
    b.add_node(2, format::NODE_TRANSFORM, fp, 3, &[(0, 0, 0), (1, 0, 1)]);
    b.add_node(3, format::NODE_COMBINE, cp, 1, &[(0, 0, 0), (0, 0, 1), (1, 0, 2)]);
    b.add_node(4, format::NODE_SINK, kp, 1, &[(0, 0, 0)]);
    b.add_edge(0, 0, 1, 0);
    b.add_edge(0, 0, 2, 0);
    b.add_edge(1, 1, 3, 0);
    b.add_edge(2, 1, 3, 1);
    b.add_edge(3, 2, 4, 0);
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

fn build_reeval() -> Vec<u8> {
    let mut b = GraphBuilder::new();
    let sp = b.add_value_pool_data(&[0x00, 0xAA, 0xBB, 0xCC, 0xDD]);
    let tp = b.add_value_pool_data(&[0x00, 0x00, 0x10]);
    let kp = b.add_value_pool_data(&[0x00]);
    b.add_node(0, format::NODE_SOURCE, sp, 5, &[(1, 0, 0)]);
    b.add_node(1, format::NODE_TRANSFORM, tp, 3, &[(0, 0, 0), (1, 0, 1)]);
    b.add_node(2, format::NODE_SINK, kp, 1, &[(0, 0, 0)]);
    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);
    b.add_instruction(OP_EVAL, &[0]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_EVAL, &[1]);
    b.add_instruction(OP_REEVAL, &[0]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_REEVAL, &[1]);
    b.add_instruction(OP_TRANSFER, &[1]);
    b.add_instruction(OP_EVAL, &[2]);
    b.add_instruction(OP_HALT, &[]);
    b.build()
}

fn build_reroute() -> Vec<u8> {
    let mut b = GraphBuilder::new();
    let s1 = b.add_value_pool_data(&[0x00, 0x11, 0x22, 0x33, 0x44]);
    let s2 = b.add_value_pool_data(&[0x00, 0x55, 0x66, 0x77, 0x88]);
    let kp = b.add_value_pool_data(&[0x00]);
    b.add_node(0, format::NODE_SOURCE, s1, 5, &[(1, 0, 0)]);
    b.add_node(1, format::NODE_SOURCE, s2, 5, &[(1, 0, 0)]);
    b.add_node(2, format::NODE_SINK, kp, 1, &[(0, 0, 0)]);
    b.add_edge(0, 0, 2, 0);
    b.add_instruction(OP_EVAL, &[0]);
    b.add_instruction(OP_EVAL, &[1]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_REROUTE, &[0, 1]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_EVAL, &[2]);
    b.add_instruction(OP_HALT, &[]);
    b.build()
}

fn build_multi_stage() -> Vec<u8> {
    let mut b = GraphBuilder::new();
    let s1 = b.add_value_pool_data(&[0x00, 0xAA, 0xBB]);
    let s2 = b.add_value_pool_data(&[0x00, 0xCC, 0xDD]);
    let cp = b.add_value_pool_data(&[0x00]);
    let tp = b.add_value_pool_data(&[0x00, 0x04, 0xFF]);
    let kp = b.add_value_pool_data(&[0x00]);
    b.add_node(0, format::NODE_SOURCE, s1, 3, &[(1, 0, 0)]);
    b.add_node(1, format::NODE_SOURCE, s2, 3, &[(1, 0, 0)]);
    b.add_node(2, format::NODE_COMBINE, cp, 1, &[(0, 0, 0), (0, 0, 1), (1, 0, 2)]);
    b.add_node(3, format::NODE_TRANSFORM, tp, 3, &[(0, 0, 0), (1, 0, 1)]);
    b.add_node(4, format::NODE_SINK, kp, 1, &[(0, 0, 0)]);
    b.add_edge(0, 0, 2, 0);
    b.add_edge(1, 0, 2, 1);
    b.add_edge(2, 2, 3, 0);
    b.add_edge(3, 1, 4, 0);
    b.add_instruction(OP_EVAL, &[0]);
    b.add_instruction(OP_EVAL, &[1]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_TRANSFER, &[1]);
    b.add_instruction(OP_MERGE, &[2, 2]);
    b.add_instruction(OP_TRANSFER, &[2]);
    b.add_instruction(OP_EVAL, &[3]);
    b.add_instruction(OP_TRANSFER, &[3]);
    b.add_instruction(OP_EVAL, &[4]);
    b.add_instruction(OP_HALT, &[]);
    b.build()
}

fn build_loop() -> Vec<u8> {
    let mut b = GraphBuilder::new();
    let sp = b.add_value_pool_data(&[0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]);
    let tp = b.add_value_pool_data(&[0x00, 0x00, 0x01]);
    let kp = b.add_value_pool_data(&[0x00]);
    b.add_node(0, format::NODE_SOURCE, sp, 9, &[(1, 0, 0)]);
    b.add_node(1, format::NODE_TRANSFORM, tp, 3, &[(0, 0, 0), (1, 0, 1)]);
    b.add_node(2, format::NODE_SINK, kp, 1, &[(0, 0, 0)]);
    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);
    b.add_instruction(OP_EVAL, &[0]);
    b.add_instruction(OP_TRANSFER, &[0]);
    b.add_instruction(OP_LOOP, &[3, 2]);
    b.add_instruction(OP_REEVAL, &[1]);
    b.add_instruction(OP_STORE, &[1, 0]);
    b.add_instruction(OP_TRANSFER, &[1]);
    b.add_instruction(OP_EVAL, &[2]);
    b.add_instruction(OP_HALT, &[]);
    b.build()
}

fn build_stride_transform() -> Vec<u8> {
    let mut b = GraphBuilder::new();
    let sp = b.add_value_pool_data(&[
        0x01,
        0x40, 0x00,
        0x08, 0x00,
        0x08, 0x00,
        0x08, 0x00,
        0x55,
    ]);
    let tp = b.add_value_pool_data(&[
        0x03,
        0x08, 0x00,
        0x06, 0x00,
        0x08, 0x00,
        0x00,
    ]);
    let kp = b.add_value_pool_data(&[0x00]);
    b.add_node(0, format::NODE_SOURCE, sp, 10, &[(1, 0, 0)]);
    b.add_node(1, format::NODE_TRANSFORM, tp, 8, &[(0, 0, 0), (1, 0, 1)]);
    b.add_node(2, format::NODE_SINK, kp, 1, &[(0, 0, 0)]);
    b.add_edge(0, 0, 1, 0);
    b.add_edge(1, 1, 2, 0);
    b.build()
}

fn build_large_chain() -> Vec<u8> {
    let mut b = GraphBuilder::new();
    let sp = b.add_value_pool_data(&[0x02, 0x08, 0x00, 0x01, 0x00, 0x00, 0x00]);
    b.add_node(0, format::NODE_SOURCE, sp, 7, &[(1, 0, 0)]);
    let tp = b.add_value_pool_data(&[0x00, 0x00, 0x01]);
    for i in 1u16..10 {
        b.add_node(i, format::NODE_TRANSFORM, tp, 3, &[(0, 0, 0), (1, 0, 1)]);
        b.add_edge(i - 1, if i == 1 { 0 } else { 1 }, i, 0);
    }
    let kp = b.add_value_pool_data(&[0x00]);
    b.add_node(10, format::NODE_SINK, kp, 1, &[(0, 0, 0)]);
    b.add_edge(9, 1, 10, 0);
    b.build()
}
