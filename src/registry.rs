use crate::error::{GraphError, Result};
use crate::format;

pub struct NodeRegistry {
    entries: Vec<RegistryEntry>,
    categories: Vec<Category>,
}

pub struct RegistryEntry {
    pub type_id: u8,
    pub name: &'static str,
    pub category: &'static str,
    pub min_inputs: u8,
    pub max_inputs: u8,
    pub min_outputs: u8,
    pub max_outputs: u8,
    pub capabilities: Capabilities,
    pub param_spec: ParamSpec,
}

#[derive(Debug, Clone, Copy)]
pub struct Capabilities {
    pub stateful: bool,
    pub deterministic: bool,
    pub parallelizable: bool,
    pub reentrant: bool,
    pub requires_flush: bool,
    pub supports_streaming: bool,
    pub can_merge: bool,
}

pub struct ParamSpec {
    pub min_length: u16,
    pub max_length: u16,
    pub fields: Vec<ParamField>,
}

pub struct ParamField {
    pub name: &'static str,
    pub offset: u16,
    pub size: u8,
    pub field_type: FieldType,
    pub required: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldType {
    U8,
    U16,
    U32,
    F32,
    Enum { count: u8 },
    Bitfield { bits: u8 },
}

struct Category {
    name: &'static str,
    type_ids: Vec<u8>,
}

impl NodeRegistry {
    pub fn new() -> Self {
        let mut reg = Self {
            entries: Vec::new(),
            categories: Vec::new(),
        };
        reg.register_builtins();
        reg
    }

    pub fn lookup(&self, type_id: u8) -> Option<&RegistryEntry> {
        self.entries.iter().find(|e| e.type_id == type_id)
    }

    pub fn lookup_by_name(&self, name: &str) -> Option<&RegistryEntry> {
        self.entries.iter().find(|e| e.name == name)
    }

    pub fn category_types(&self, category: &str) -> Vec<u8> {
        self.categories
            .iter()
            .find(|c| c.name == category)
            .map(|c| c.type_ids.clone())
            .unwrap_or_default()
    }

    pub fn all_types(&self) -> &[RegistryEntry] {
        &self.entries
    }

    pub fn validate_params(&self, type_id: u8, params: &[u8]) -> Result<()> {
        let entry = self
            .lookup(type_id)
            .ok_or(GraphError::InvalidNodeType(type_id))?;

        if (params.len() as u16) < entry.param_spec.min_length {
            return Err(GraphError::InvalidParameter);
        }

        for field in &entry.param_spec.fields {
            if field.required {
                let end = field.offset as usize + field.size as usize;
                if end > params.len() {
                    return Err(GraphError::InvalidParameter);
                }

                match field.field_type {
                    FieldType::Enum { count } => {
                        let val = params[field.offset as usize];
                        if val >= count {
                            return Err(GraphError::InvalidParameter);
                        }
                    }
                    _ => {}
                }
            }
        }

        Ok(())
    }

    pub fn is_compatible_input(&self, type_id: u8, input_count: u8) -> bool {
        self.lookup(type_id)
            .map(|e| input_count >= e.min_inputs && input_count <= e.max_inputs)
            .unwrap_or(false)
    }

    pub fn requires_state(&self, type_id: u8) -> bool {
        self.lookup(type_id)
            .map(|e| e.capabilities.stateful)
            .unwrap_or(false)
    }

    fn register_builtins(&mut self) {
        self.entries.push(RegistryEntry {
            type_id: format::NODE_SOURCE,
            name: "source",
            category: "io",
            min_inputs: 0,
            max_inputs: 0,
            min_outputs: 1,
            max_outputs: 4,
            capabilities: Capabilities {
                stateful: false,
                deterministic: true,
                parallelizable: true,
                reentrant: true,
                requires_flush: false,
                supports_streaming: true,
                can_merge: false,
            },
            param_spec: ParamSpec {
                min_length: 1,
                max_length: 1024,
                fields: vec![
                    ParamField {
                        name: "generator_type",
                        offset: 0,
                        size: 1,
                        field_type: FieldType::Enum { count: 8 },
                        required: true,
                    },
                    ParamField {
                        name: "output_size",
                        offset: 1,
                        size: 2,
                        field_type: FieldType::U16,
                        required: true,
                    },
                ],
            },
        });

        self.entries.push(RegistryEntry {
            type_id: format::NODE_TRANSFORM,
            name: "transform",
            category: "processing",
            min_inputs: 1,
            max_inputs: 1,
            min_outputs: 1,
            max_outputs: 1,
            capabilities: Capabilities {
                stateful: false,
                deterministic: true,
                parallelizable: true,
                reentrant: true,
                requires_flush: false,
                supports_streaming: true,
                can_merge: false,
            },
            param_spec: ParamSpec {
                min_length: 1,
                max_length: 256,
                fields: vec![
                    ParamField {
                        name: "transform_type",
                        offset: 0,
                        size: 1,
                        field_type: FieldType::Enum { count: 6 },
                        required: true,
                    },
                ],
            },
        });

        self.entries.push(RegistryEntry {
            type_id: format::NODE_COMBINE,
            name: "combine",
            category: "processing",
            min_inputs: 1,
            max_inputs: 16,
            min_outputs: 1,
            max_outputs: 1,
            capabilities: Capabilities {
                stateful: true,
                deterministic: true,
                parallelizable: false,
                reentrant: false,
                requires_flush: true,
                supports_streaming: false,
                can_merge: true,
            },
            param_spec: ParamSpec {
                min_length: 1,
                max_length: 64,
                fields: vec![
                    ParamField {
                        name: "combine_mode",
                        offset: 0,
                        size: 1,
                        field_type: FieldType::Enum { count: 6 },
                        required: true,
                    },
                ],
            },
        });

        self.entries.push(RegistryEntry {
            type_id: format::NODE_SINK,
            name: "sink",
            category: "io",
            min_inputs: 1,
            max_inputs: 4,
            min_outputs: 0,
            max_outputs: 0,
            capabilities: Capabilities {
                stateful: true,
                deterministic: true,
                parallelizable: true,
                reentrant: false,
                requires_flush: true,
                supports_streaming: true,
                can_merge: false,
            },
            param_spec: ParamSpec {
                min_length: 1,
                max_length: 16,
                fields: vec![ParamField {
                    name: "sink_mode",
                    offset: 0,
                    size: 1,
                    field_type: FieldType::Enum { count: 4 },
                    required: true,
                }],
            },
        });

        self.entries.push(RegistryEntry {
            type_id: format::NODE_MATH,
            name: "math",
            category: "processing",
            min_inputs: 1,
            max_inputs: 2,
            min_outputs: 1,
            max_outputs: 1,
            capabilities: Capabilities {
                stateful: false,
                deterministic: true,
                parallelizable: true,
                reentrant: true,
                requires_flush: false,
                supports_streaming: true,
                can_merge: false,
            },
            param_spec: ParamSpec {
                min_length: 1,
                max_length: 32,
                fields: vec![ParamField {
                    name: "math_op",
                    offset: 0,
                    size: 1,
                    field_type: FieldType::Enum { count: 6 },
                    required: true,
                }],
            },
        });

        self.entries.push(RegistryEntry {
            type_id: format::NODE_BUFFER,
            name: "buffer",
            category: "memory",
            min_inputs: 1,
            max_inputs: 1,
            min_outputs: 1,
            max_outputs: 2,
            capabilities: Capabilities {
                stateful: true,
                deterministic: true,
                parallelizable: false,
                reentrant: false,
                requires_flush: true,
                supports_streaming: false,
                can_merge: false,
            },
            param_spec: ParamSpec {
                min_length: 1,
                max_length: 64,
                fields: vec![ParamField {
                    name: "buffer_op",
                    offset: 0,
                    size: 1,
                    field_type: FieldType::Enum { count: 8 },
                    required: true,
                }],
            },
        });

        self.entries.push(RegistryEntry {
            type_id: format::NODE_STRING,
            name: "string",
            category: "processing",
            min_inputs: 1,
            max_inputs: 2,
            min_outputs: 1,
            max_outputs: 1,
            capabilities: Capabilities {
                stateful: false,
                deterministic: true,
                parallelizable: true,
                reentrant: true,
                requires_flush: false,
                supports_streaming: false,
                can_merge: false,
            },
            param_spec: ParamSpec {
                min_length: 1,
                max_length: 64,
                fields: vec![ParamField {
                    name: "string_op",
                    offset: 0,
                    size: 1,
                    field_type: FieldType::Enum { count: 5 },
                    required: true,
                }],
            },
        });

        self.entries.push(RegistryEntry {
            type_id: format::NODE_STATE,
            name: "state",
            category: "memory",
            min_inputs: 1,
            max_inputs: 4,
            min_outputs: 1,
            max_outputs: 1,
            capabilities: Capabilities {
                stateful: true,
                deterministic: false,
                parallelizable: false,
                reentrant: false,
                requires_flush: true,
                supports_streaming: false,
                can_merge: false,
            },
            param_spec: ParamSpec {
                min_length: 0,
                max_length: 128,
                fields: vec![],
            },
        });

        self.categories.push(Category {
            name: "io",
            type_ids: vec![format::NODE_SOURCE, format::NODE_SINK],
        });
        self.categories.push(Category {
            name: "processing",
            type_ids: vec![
                format::NODE_TRANSFORM,
                format::NODE_COMBINE,
                format::NODE_MATH,
                format::NODE_STRING,
            ],
        });
        self.categories.push(Category {
            name: "memory",
            type_ids: vec![format::NODE_BUFFER, format::NODE_STATE],
        });
    }
}
