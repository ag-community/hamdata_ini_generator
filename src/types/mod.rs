#[derive(Debug, Clone, Copy)]
pub struct LargeNumber {
    pub high: u32,
    pub low: u32,
    pub is_unsigned: bool,
}

impl LargeNumber {
    pub fn new(value: u64) -> Self {
        Self {
            high: (value >> 32) as u32,
            low: (value & 0xFFFFFFFF) as u32,
            is_unsigned: true,
        }
    }

    pub fn to_u64(&self) -> u64 {
        ((self.high as u64) << 32) | (self.low as u64)
    }

    pub fn is_zero(&self) -> bool {
        self.low == 0 && self.high == 0
    }

    pub fn key(&self) -> String {
        format!("{:08x}{:08x}", self.high, self.low)
    }
}

impl From<u64> for LargeNumber {
    fn from(value: u64) -> Self {
        Self::new(value)
    }
}

#[derive(Debug, Clone)]
pub struct RodataChunk {
    pub offset: LargeNumber,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct SymbolInfo {
    pub section: usize,
    pub address: LargeNumber,
    pub size: LargeNumber,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct RelocationInfo {
    pub address: LargeNumber,
    pub target: LargeNumber,
}

#[derive(Debug, Clone)]
pub struct VTableFunction {
    pub id: Option<String>,
    pub name: String,
    pub symbol: Option<String>,
    pub search_key: Option<String>,
    pub short_name: Option<String>,
    pub is_thunk: bool,
    pub is_multi: bool,
}

#[derive(Debug, Clone)]
pub struct VTableInfo {
    pub offset: i32,
    pub functions: Vec<VTableFunction>,
}

#[derive(Debug, Clone)]
pub struct ClassInfo {
    pub id: String,
    pub name: String,
    pub search_key: String,
    pub vtables: Vec<VTableInfo>,
    pub has_missing_functions: bool,
    pub has_multi_functions: bool,
}

#[derive(Debug)]
pub struct ProgramInfo {
    pub error: String,
    pub address_size: usize,
    pub rodata_index: usize,
    pub rodata_start: LargeNumber,
    pub rodata_chunks: Vec<RodataChunk>,
    pub rel_rodata_index: usize,
    pub rel_rodata_start: LargeNumber,
    pub rel_rodata_chunks: Vec<RodataChunk>,
    pub symbols: Vec<SymbolInfo>,
    pub relocations: Vec<RelocationInfo>,
}

impl Default for ProgramInfo {
    fn default() -> Self {
        Self {
            error: String::new(),
            address_size: 0,
            rodata_index: 0,
            rodata_start: LargeNumber::new(0),
            rodata_chunks: Vec::new(),
            rel_rodata_index: 0,
            rel_rodata_start: LargeNumber::new(0),
            rel_rodata_chunks: Vec::new(),
            symbols: Vec::new(),
            relocations: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct VTableFunctionEntry {
    pub linux: String,
    pub windows: String,
    pub function: String,
}

#[derive(Debug, Clone)]
pub struct FunctionOffset {
    pub linux: usize,
    pub windows: usize,
}