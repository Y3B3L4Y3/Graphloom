pub mod arena;
pub mod batch;
pub mod binding;
pub mod buffer_ops;
pub mod cache;
pub mod codec;
pub mod combine;
pub mod compiler;
pub mod decode;
pub mod dependency;
pub mod dispatch;
pub mod edge;
pub mod error;
pub mod eval;
pub mod format;
pub mod frame;
pub mod graph;
pub mod header;
pub mod layout;
pub mod math_ops;
pub mod node;
pub mod node_slot;
pub mod opcode;
pub mod optimizer;
pub mod output;
pub mod pattern_match;
pub mod pipeline;
pub mod profiler;
pub mod reader;
pub mod registry;
pub mod resource;
pub mod schedule;
pub mod serialize;
pub mod sink;
pub mod slot_cache;
pub mod snapshot;
pub mod source;
pub mod state;
pub mod string_ops;
pub mod topology;
pub mod transform;
pub mod type_system;
pub mod validate;
pub mod value_pool;
pub mod vm;

use error::Result;

pub fn process(data: &[u8]) -> Result<output::ExecutionResult> {
    let decoded = decode::decode(data)?;
    let _warnings = validate::validate_graph(&decoded.graph)?;
    let mut engine = vm::Vm::new(&decoded)?;
    engine.execute(&decoded)
}

pub fn process_unchecked(data: &[u8]) -> Result<output::ExecutionResult> {
    let decoded = decode::decode(data)?;
    let mut engine = vm::Vm::new(&decoded)?;
    engine.execute(&decoded)
}
