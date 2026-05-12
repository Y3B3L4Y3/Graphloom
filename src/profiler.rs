use std::collections::HashMap;
use std::time::{Duration, Instant};

pub struct Profiler {
    entries: Vec<ProfileEntry>,
    node_stats: HashMap<u16, NodeProfile>,
    edge_stats: HashMap<u16, EdgeProfile>,
    global: GlobalProfile,
    enabled: bool,
    sample_rate: u32,
    sample_counter: u32,
}

#[derive(Debug, Clone)]
pub struct ProfileEntry {
    pub timestamp: Duration,
    pub event: ProfileEvent,
    pub node_id: u16,
    pub duration_ns: u64,
    pub bytes_processed: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProfileEvent {
    NodeEvalStart,
    NodeEvalEnd,
    CacheHit,
    CacheMiss,
    CacheEvict,
    TransferStart,
    TransferEnd,
    AllocRequest,
    AllocComplete,
    BarrierSync,
    LoopIteration,
}

#[derive(Debug, Clone, Default)]
pub struct NodeProfile {
    pub eval_count: u64,
    pub total_time_ns: u64,
    pub min_time_ns: u64,
    pub max_time_ns: u64,
    pub total_bytes_in: u64,
    pub total_bytes_out: u64,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub last_eval_time_ns: u64,
}

#[derive(Debug, Clone, Default)]
pub struct EdgeProfile {
    pub transfer_count: u64,
    pub total_bytes: u64,
    pub total_time_ns: u64,
    pub avg_size: u64,
}

#[derive(Debug, Clone, Default)]
pub struct GlobalProfile {
    pub total_instructions: u64,
    pub total_evals: u64,
    pub total_transfers: u64,
    pub total_allocs: u64,
    pub total_barriers: u64,
    pub total_time_ns: u64,
    pub peak_memory_bytes: usize,
    pub start_time: Option<Instant>,
}

pub struct ProfileReport {
    pub hotspots: Vec<(u16, f64)>,
    pub bottlenecks: Vec<(u16, u16, f64)>,
    pub cache_efficiency: f64,
    pub throughput_bytes_per_sec: f64,
    pub total_duration: Duration,
}

impl Profiler {
    pub fn new() -> Self {
        Self {
            entries: Vec::with_capacity(4096),
            node_stats: HashMap::new(),
            edge_stats: HashMap::new(),
            global: GlobalProfile::default(),
            enabled: true,
            sample_rate: 1,
            sample_counter: 0,
        }
    }

    pub fn disabled() -> Self {
        Self {
            entries: Vec::new(),
            node_stats: HashMap::new(),
            edge_stats: HashMap::new(),
            global: GlobalProfile::default(),
            enabled: false,
            sample_rate: 1,
            sample_counter: 0,
        }
    }

    pub fn with_sample_rate(mut self, rate: u32) -> Self {
        self.sample_rate = rate.max(1);
        self
    }

    pub fn start(&mut self) {
        self.global.start_time = Some(Instant::now());
    }

    pub fn stop(&mut self) {
        if let Some(start) = self.global.start_time {
            self.global.total_time_ns = start.elapsed().as_nanos() as u64;
        }
    }

    pub fn record_eval_start(&mut self, node_id: u16) {
        if !self.should_sample() {
            return;
        }
        self.global.total_evals += 1;
        let entry = self.node_stats.entry(node_id).or_default();
        entry.eval_count += 1;

        self.push_event(ProfileEvent::NodeEvalStart, node_id, 0, 0);
    }

    pub fn record_eval_end(&mut self, node_id: u16, duration_ns: u64, bytes_out: usize) {
        if !self.enabled {
            return;
        }
        let entry = self.node_stats.entry(node_id).or_default();
        entry.total_time_ns += duration_ns;
        entry.last_eval_time_ns = duration_ns;
        entry.total_bytes_out += bytes_out as u64;

        if duration_ns < entry.min_time_ns || entry.min_time_ns == 0 {
            entry.min_time_ns = duration_ns;
        }
        if duration_ns > entry.max_time_ns {
            entry.max_time_ns = duration_ns;
        }

        self.push_event(ProfileEvent::NodeEvalEnd, node_id, duration_ns, bytes_out);
    }

    pub fn record_cache_hit(&mut self, node_id: u16) {
        if !self.enabled {
            return;
        }
        let entry = self.node_stats.entry(node_id).or_default();
        entry.cache_hits += 1;
    }

    pub fn record_cache_miss(&mut self, node_id: u16) {
        if !self.enabled {
            return;
        }
        let entry = self.node_stats.entry(node_id).or_default();
        entry.cache_misses += 1;
    }

    pub fn record_transfer(&mut self, edge_id: u16, bytes: usize, duration_ns: u64) {
        if !self.enabled {
            return;
        }
        self.global.total_transfers += 1;
        let entry = self.edge_stats.entry(edge_id).or_default();
        entry.transfer_count += 1;
        entry.total_bytes += bytes as u64;
        entry.total_time_ns += duration_ns;
        entry.avg_size = entry.total_bytes / entry.transfer_count;
    }

    pub fn record_alloc(&mut self, bytes: usize) {
        if !self.enabled {
            return;
        }
        self.global.total_allocs += 1;
        if bytes > self.global.peak_memory_bytes {
            self.global.peak_memory_bytes = bytes;
        }
    }

    pub fn record_barrier(&mut self) {
        if !self.enabled {
            return;
        }
        self.global.total_barriers += 1;
    }

    pub fn record_instruction(&mut self) {
        self.global.total_instructions += 1;
    }

    pub fn generate_report(&self) -> ProfileReport {
        let mut hotspots: Vec<(u16, f64)> = self
            .node_stats
            .iter()
            .map(|(&node_id, stats)| {
                let pct = if self.global.total_time_ns > 0 {
                    stats.total_time_ns as f64 / self.global.total_time_ns as f64
                } else {
                    0.0
                };
                (node_id, pct)
            })
            .collect();
        hotspots.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        let mut bottlenecks: Vec<(u16, u16, f64)> = Vec::new();
        for (&edge_id, stats) in &self.edge_stats {
            if stats.transfer_count > 0 {
                let avg_latency = stats.total_time_ns as f64 / stats.transfer_count as f64;
                bottlenecks.push((edge_id, 0, avg_latency));
            }
        }
        bottlenecks.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));

        let total_hits: u64 = self.node_stats.values().map(|s| s.cache_hits).sum();
        let total_misses: u64 = self.node_stats.values().map(|s| s.cache_misses).sum();
        let cache_efficiency = if total_hits + total_misses > 0 {
            total_hits as f64 / (total_hits + total_misses) as f64
        } else {
            1.0
        };

        let total_bytes: u64 = self.node_stats.values().map(|s| s.total_bytes_out).sum();
        let throughput = if self.global.total_time_ns > 0 {
            total_bytes as f64 / (self.global.total_time_ns as f64 / 1_000_000_000.0)
        } else {
            0.0
        };

        let duration = Duration::from_nanos(self.global.total_time_ns);

        ProfileReport {
            hotspots,
            bottlenecks,
            cache_efficiency,
            throughput_bytes_per_sec: throughput,
            total_duration: duration,
        }
    }

    pub fn node_profile(&self, node_id: u16) -> Option<&NodeProfile> {
        self.node_stats.get(&node_id)
    }

    pub fn edge_profile(&self, edge_id: u16) -> Option<&EdgeProfile> {
        self.edge_stats.get(&edge_id)
    }

    pub fn global_stats(&self) -> &GlobalProfile {
        &self.global
    }

    pub fn reset(&mut self) {
        self.entries.clear();
        self.node_stats.clear();
        self.edge_stats.clear();
        self.global = GlobalProfile::default();
        self.sample_counter = 0;
    }

    fn should_sample(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        self.sample_counter += 1;
        if self.sample_counter >= self.sample_rate {
            self.sample_counter = 0;
            true
        } else {
            false
        }
    }

    fn push_event(
        &mut self,
        event: ProfileEvent,
        node_id: u16,
        duration_ns: u64,
        bytes: usize,
    ) {
        let timestamp = self
            .global
            .start_time
            .map(|s| s.elapsed())
            .unwrap_or_default();

        self.entries.push(ProfileEntry {
            timestamp,
            event,
            node_id,
            duration_ns,
            bytes_processed: bytes,
        });
    }
}

impl NodeProfile {
    pub fn avg_time_ns(&self) -> u64 {
        if self.eval_count > 0 {
            self.total_time_ns / self.eval_count
        } else {
            0
        }
    }

    pub fn cache_hit_rate(&self) -> f64 {
        let total = self.cache_hits + self.cache_misses;
        if total > 0 {
            self.cache_hits as f64 / total as f64
        } else {
            0.0
        }
    }

    pub fn throughput_bytes_per_eval(&self) -> u64 {
        if self.eval_count > 0 {
            self.total_bytes_out / self.eval_count
        } else {
            0
        }
    }
}
