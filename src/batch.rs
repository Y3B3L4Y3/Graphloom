use crate::error::Result;
use crate::graph::Graph;
use crate::value_pool::ValuePool;

pub struct BatchProcessor {
    config: BatchConfig,
    results: Vec<BatchResult>,
    stats: BatchStats,
}

pub struct BatchConfig {
    pub max_concurrent: usize,
    pub timeout_per_graph_ms: u64,
    pub fail_fast: bool,
    pub share_resources: bool,
    pub deduplicate_values: bool,
}

#[derive(Debug, Clone)]
pub struct BatchResult {
    pub index: usize,
    pub status: BatchStatus,
    pub output_bytes: usize,
    pub sink_checksums: Vec<u32>,
    pub error: Option<String>,
    pub elapsed_ns: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BatchStatus {
    Success,
    Failed,
    Timeout,
    Skipped,
}

#[derive(Debug, Clone, Default)]
pub struct BatchStats {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub timed_out: usize,
    pub skipped: usize,
    pub total_elapsed_ns: u64,
    pub peak_memory: usize,
}

struct BatchEntry {
    index: usize,
    graph: Graph,
    pool: ValuePool,
    priority: u8,
}

struct SharedResources {
    value_dedup: Vec<(u64, Vec<u8>)>,
    shared_pool_data: Vec<u8>,
}

impl BatchProcessor {
    pub fn new(config: BatchConfig) -> Self {
        Self {
            config,
            results: Vec::new(),
            stats: BatchStats::default(),
        }
    }

    pub fn with_defaults() -> Self {
        Self::new(BatchConfig {
            max_concurrent: 4,
            timeout_per_graph_ms: 5000,
            fail_fast: false,
            share_resources: true,
            deduplicate_values: true,
        })
    }

    pub fn process_batch(&mut self, entries: Vec<(Graph, ValuePool)>) -> &[BatchResult] {
        self.results.clear();
        self.stats = BatchStats::default();
        self.stats.total = entries.len();

        let mut batch_entries: Vec<BatchEntry> = entries
            .into_iter()
            .enumerate()
            .map(|(idx, (graph, pool))| BatchEntry {
                index: idx,
                graph,
                pool,
                priority: 0,
            })
            .collect();

        self.prioritize_entries(&mut batch_entries);

        let shared = if self.config.share_resources {
            Some(self.build_shared_resources(&batch_entries))
        } else {
            None
        };

        for entry in &batch_entries {
            let result = self.process_single(entry, shared.as_ref());
            match result.status {
                BatchStatus::Success => self.stats.succeeded += 1,
                BatchStatus::Failed => {
                    self.stats.failed += 1;
                    if self.config.fail_fast {
                        self.results.push(result);
                        self.skip_remaining(&batch_entries);
                        break;
                    }
                }
                BatchStatus::Timeout => self.stats.timed_out += 1,
                BatchStatus::Skipped => self.stats.skipped += 1,
            }
            self.stats.total_elapsed_ns += result.elapsed_ns;
            self.results.push(result);
        }

        &self.results
    }

    pub fn results(&self) -> &[BatchResult] {
        &self.results
    }

    pub fn stats(&self) -> &BatchStats {
        &self.stats
    }

    fn process_single(
        &self,
        entry: &BatchEntry,
        _shared: Option<&SharedResources>,
    ) -> BatchResult {
        let start = std::time::Instant::now();
        let graph = &entry.graph;

        let mut vm = crate::state::VmState::new(graph.node_count(), graph.edge_count());

        for node in &graph.nodes {
            vm.init_node(node.id);

            match node.node_type {
                crate::format::NODE_COMBINE => {
                    let mode_byte = entry
                        .pool
                        .read_u8(node.param_offset)
                        .unwrap_or(0);
                    let mode = match mode_byte {
                        0x00 => crate::combine::CombineMode::Concat,
                        0x01 => crate::combine::CombineMode::Merge,
                        0x02 => crate::combine::CombineMode::Zip,
                        0x03 => crate::combine::CombineMode::Interleave,
                        0x04 => crate::combine::CombineMode::Select,
                        0x05 => crate::combine::CombineMode::Accumulate,
                        _ => crate::combine::CombineMode::Concat,
                    };
                    vm.init_combine(node.id, mode);
                }
                crate::format::NODE_SINK => {
                    vm.init_sink(node.id);
                }
                crate::format::NODE_STATE => {
                    vm.init_state_node(node.id);
                }
                _ => {}
            }
        }

        for edge in &graph.edges {
            vm.init_edge(edge.edge_id, edge.source_node, edge.source_slot);
        }

        let order = match crate::topology::topological_sort(graph) {
            Ok(o) => o,
            Err(e) => {
                let elapsed = start.elapsed().as_nanos() as u64;
                return BatchResult {
                    index: entry.index,
                    status: BatchStatus::Failed,
                    output_bytes: 0,
                    sink_checksums: Vec::new(),
                    error: Some(format!("{}", e)),
                    elapsed_ns: elapsed,
                };
            }
        };

        for &node_id in &order {
            if !vm.tick() {
                break;
            }

            let incoming = graph.incoming_edges(node_id);
            for &edge_id in incoming {
                if let Some(edge_def) = graph.edges.iter().find(|e| e.edge_id == edge_id) {
                    let source = edge_def.source_node;
                    if let Some(ns) = vm.node_state(source) {
                        let ptr = ns.data_ptr();
                        let len = ns.data_len();
                        let gen = ns.generation;
                        if let Some(es) = vm.edge_state_mut(edge_id) {
                            es.capture_source(ptr, len, gen);
                            es.mark_transferred();
                        }
                    }
                }
            }

            if let Err(e) = crate::eval::eval_node(graph, node_id, &mut vm, &entry.pool, false) {
                let elapsed = start.elapsed().as_nanos() as u64;
                return BatchResult {
                    index: entry.index,
                    status: BatchStatus::Failed,
                    output_bytes: 0,
                    sink_checksums: Vec::new(),
                    error: Some(format!("{}", e)),
                    elapsed_ns: elapsed,
                };
            }
        }

        let elapsed = start.elapsed().as_nanos() as u64;
        let mut output_bytes = 0;
        let mut sink_checksums = Vec::new();

        for ss in &vm.sink_states {
            output_bytes += ss.accumulated.len();
            sink_checksums.push(ss.checksum);
        }

        BatchResult {
            index: entry.index,
            status: BatchStatus::Success,
            output_bytes,
            sink_checksums,
            error: None,
            elapsed_ns: elapsed,
        }
    }

    fn prioritize_entries(&self, entries: &mut [BatchEntry]) {
        for entry in entries.iter_mut() {
            let complexity = entry.graph.node_count() as u8;
            entry.priority = complexity;
        }
        entries.sort_by(|a, b| a.priority.cmp(&b.priority));
    }

    fn build_shared_resources(&self, entries: &[BatchEntry]) -> SharedResources {
        let mut dedup: Vec<(u64, Vec<u8>)> = Vec::new();
        let mut pool_data = Vec::new();

        if self.config.deduplicate_values {
            for entry in entries {
                let pool_bytes = entry.pool.raw_data();
                let hash = self.hash_bytes(pool_bytes);
                if !dedup.iter().any(|(h, _)| *h == hash) {
                    dedup.push((hash, pool_bytes.to_vec()));
                    pool_data.extend_from_slice(pool_bytes);
                }
            }
        }

        SharedResources {
            value_dedup: dedup,
            shared_pool_data: pool_data,
        }
    }

    fn skip_remaining(&mut self, entries: &[BatchEntry]) {
        let processed = self.results.len();
        for entry in &entries[processed..] {
            self.results.push(BatchResult {
                index: entry.index,
                status: BatchStatus::Skipped,
                output_bytes: 0,
                sink_checksums: Vec::new(),
                error: None,
                elapsed_ns: 0,
            });
            self.stats.skipped += 1;
        }
    }

    fn hash_bytes(&self, data: &[u8]) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        for &byte in data {
            h ^= byte as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        h
    }
}

impl BatchStats {
    pub fn success_rate(&self) -> f64 {
        if self.total > 0 {
            self.succeeded as f64 / self.total as f64
        } else {
            0.0
        }
    }

    pub fn avg_elapsed_ns(&self) -> u64 {
        let processed = self.succeeded + self.failed + self.timed_out;
        if processed > 0 {
            self.total_elapsed_ns / processed as u64
        } else {
            0
        }
    }
}
