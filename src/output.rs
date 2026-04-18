use crate::state::VmState;

pub struct ExecutionResult {
    pub sink_outputs: Vec<SinkOutput>,
    pub node_count: usize,
    pub edge_count: usize,
    pub iterations: u32,
    pub cache_hits: usize,
    pub arena_bytes: usize,
    pub cache_capture_count: u32,
}

pub struct SinkOutput {
    pub node_id: u16,
    pub data: Vec<u8>,
    pub checksum: u32,
}

impl ExecutionResult {
    pub fn collect(vm: &VmState, node_count: usize, edge_count: usize) -> Self {
        let mut sink_outputs = Vec::new();

        for ss in &vm.sink_states {
            sink_outputs.push(SinkOutput {
                node_id: ss.node_id,
                data: ss.accumulated.clone(),
                checksum: ss.checksum,
            });
        }

        Self {
            sink_outputs,
            node_count,
            edge_count,
            iterations: vm.iteration,
            cache_hits: vm.cache.valid_count(),
            arena_bytes: vm.arena.total_allocated(),
            cache_capture_count: vm.cache.capture_count,
        }
    }

    pub fn total_output_bytes(&self) -> usize {
        self.sink_outputs.iter().map(|s| s.data.len()).sum()
    }

    pub fn sink_count(&self) -> usize {
        self.sink_outputs.len()
    }

    pub fn get_sink(&self, node_id: u16) -> Option<&SinkOutput> {
        self.sink_outputs.iter().find(|s| s.node_id == node_id)
    }

    pub fn combined_checksum(&self) -> u32 {
        let mut h: u32 = 0;
        for sink in &self.sink_outputs {
            h = h.wrapping_mul(31).wrapping_add(sink.checksum);
        }
        h
    }
}

pub fn format_result(result: &ExecutionResult) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "Execution complete: {} nodes, {} edges, {} iterations\n",
        result.node_count, result.edge_count, result.iterations
    ));
    out.push_str(&format!(
        "Cache: {} entries, Arena: {} bytes\n",
        result.cache_hits, result.arena_bytes
    ));
    for sink in &result.sink_outputs {
        out.push_str(&format!(
            "  Sink {}: {} bytes, checksum {:#010x}\n",
            sink.node_id,
            sink.data.len(),
            sink.checksum
        ));
    }
    out
}
