use crate::cache::CachedRef;
use crate::slot_cache::CacheSlot;

pub struct EvalFrame {
    pub node_id: u16,
    pub step_index: usize,
    pub input_refs: Vec<CachedRef>,
    pub slot_refs: Vec<CacheSlot>,
    pub locals: Vec<u8>,
    pub phase: FramePhase,
}

pub struct FrameState {
    pub generation: u32,
    pub input_count: usize,
    pub output_ready: bool,
    pub needs_reeval: bool,
}

pub struct StateFrame {
    pub node_id: u16,
    pub accum_data: Vec<u8>,
    pub iteration: u32,
    pub converged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FramePhase {
    Init,
    Collecting,
    Evaluating,
    Flushing,
    Done,
}

pub struct FrameStack {
    frames: Vec<EvalFrame>,
    max_depth: usize,
}

impl EvalFrame {
    pub fn new(node_id: u16, step_index: usize) -> Self {
        Self {
            node_id,
            step_index,
            input_refs: Vec::new(),
            slot_refs: Vec::new(),
            locals: Vec::new(),
            phase: FramePhase::Init,
        }
    }

    pub fn add_input_ref(&mut self, cached: CachedRef) {
        self.input_refs.push(cached);
    }

    pub fn add_slot_ref(&mut self, slot: CacheSlot) {
        self.slot_refs.push(slot);
    }

    pub fn read_input(&self, index: usize, offset: usize) -> Option<u8> {
        self.input_refs.get(index).map(|r| r.read_byte(offset))
    }

    pub fn read_slot(&self, index: usize, offset: usize) -> Option<u8> {
        self.slot_refs.get(index).map(|s| s.read_byte(offset))
    }

    pub fn collect_input_data(&self) -> Vec<u8> {
        let mut result = Vec::new();
        for input_ref in &self.input_refs {
            let data = input_ref.read_slice(0, input_ref.len);
            result.extend_from_slice(data);
        }
        result
    }

    pub fn total_input_bytes(&self) -> usize {
        self.input_refs.iter().map(|r| r.len).sum()
    }

    pub fn advance_phase(&mut self) {
        self.phase = match self.phase {
            FramePhase::Init => FramePhase::Collecting,
            FramePhase::Collecting => FramePhase::Evaluating,
            FramePhase::Evaluating => FramePhase::Flushing,
            FramePhase::Flushing => FramePhase::Done,
            FramePhase::Done => FramePhase::Done,
        };
    }
}

impl FrameState {
    pub fn new() -> Self {
        Self {
            generation: 0,
            input_count: 0,
            output_ready: false,
            needs_reeval: false,
        }
    }

    pub fn mark_reeval(&mut self) {
        self.needs_reeval = true;
        self.output_ready = false;
        self.generation += 1;
    }

    pub fn mark_done(&mut self) {
        self.needs_reeval = false;
        self.output_ready = true;
    }
}

impl StateFrame {
    pub fn new(node_id: u16) -> Self {
        Self {
            node_id,
            accum_data: Vec::new(),
            iteration: 0,
            converged: false,
        }
    }

    pub fn accumulate(&mut self, data: &[u8]) {
        self.accum_data.extend_from_slice(data);
        self.iteration += 1;
    }

    pub fn check_convergence(&mut self, threshold: f32) -> bool {
        if self.accum_data.len() < 4 {
            return false;
        }
        let last = self.accum_data.len();
        let val = f32::from_le_bytes([
            self.accum_data[last - 4],
            self.accum_data[last - 3],
            self.accum_data[last - 2],
            self.accum_data[last - 1],
        ]);
        self.converged = val.abs() < threshold;
        self.converged
    }
}

impl FrameStack {
    pub fn new(max_depth: usize) -> Self {
        Self {
            frames: Vec::new(),
            max_depth,
        }
    }

    pub fn push(&mut self, frame: EvalFrame) -> bool {
        if self.frames.len() >= self.max_depth {
            return false;
        }
        self.frames.push(frame);
        true
    }

    pub fn pop(&mut self) -> Option<EvalFrame> {
        self.frames.pop()
    }

    pub fn current(&self) -> Option<&EvalFrame> {
        self.frames.last()
    }

    pub fn current_mut(&mut self) -> Option<&mut EvalFrame> {
        self.frames.last_mut()
    }

    pub fn depth(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }
}
