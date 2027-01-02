//! Pure-Rust GGUF v2/v3 binary container parser for local quantized LLM weights.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

const GGUF_MAGIC: &[u8; 4] = b"GGUF";
const DEFAULT_ALIGNMENT: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GgmlType {
    F32 = 0,
    F16 = 1,
    Q4_0 = 2,
    Q4_1 = 3,
    Q5_0 = 6,
    Q5_1 = 7,
    Q8_0 = 8,
    Q4K = 12,
    Q5K = 13,
    Q6K = 14,
    Bf16 = 30,
}

impl GgmlType {
    pub fn from_u32(v: u32) -> Result<Self, String> {
        match v {
            0 => Ok(Self::F32),
            1 => Ok(Self::F16),
            2 => Ok(Self::Q4_0),
            3 => Ok(Self::Q4_1),
            6 => Ok(Self::Q5_0),
            7 => Ok(Self::Q5_1),
            8 => Ok(Self::Q8_0),
            12 => Ok(Self::Q4K),
            13 => Ok(Self::Q5K),
            14 => Ok(Self::Q6K),
            30 => Ok(Self::Bf16),
            other => Err(format!("unsupported GGML quantization type {other}")),
        }
    }

    pub const fn block_size(self) -> usize {
        match self {
            Self::F32 | Self::F16 | Self::Bf16 => 1,
            Self::Q4_0 | Self::Q4_1 | Self::Q5_0 | Self::Q5_1 | Self::Q8_0 => 32,
            Self::Q4K | Self::Q5K | Self::Q6K => 256,
        }
    }

    pub const fn type_size(self) -> usize {
        match self {
            Self::F32 => 4,
            Self::F16 | Self::Bf16 => 2,
            Self::Q4_0 => 18,
            Self::Q4_1 => 20,
            Self::Q5_0 => 22,
            Self::Q5_1 => 24,
            Self::Q8_0 => 34,
            Self::Q4K => 144,
            Self::Q5K => 176,
            Self::Q6K => 210,
        }
    }

    pub fn row_bytes(self, n_cols: usize) -> Result<usize, String> {
        let bs = self.block_size();
        if n_cols == 0 || !n_cols.is_multiple_of(bs) {
            return Err(format!("row width {n_cols} not divisible by block size {bs} for {self:?}"));
        }
        (n_cols / bs).checked_mul(self.type_size()).ok_or_else(|| format!("row_bytes overflow for width {n_cols}"))
    }
}

#[derive(Debug, Clone)]
pub enum GgufValue {
    U8(u8),
    I8(i8),
    U16(u16),
    I16(i16),
    U32(u32),
    I32(i32),
    F32(f32),
    Bool(bool),
    String(String),
    U64(u64),
    I64(i64),
    F64(f64),
    StringArray(Vec<String>),
    I32Array(Vec<i32>),
    U32Array(Vec<u32>),
    F32Array(Vec<f32>),
    BoolArray(Vec<bool>),
    OtherArray,
}

impl GgufValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_usize(&self) -> Option<usize> {
        match self {
            Self::U8(v) => Some(*v as usize),
            Self::U16(v) => Some(*v as usize),
            Self::U32(v) => Some(*v as usize),
            Self::U64(v) => usize::try_from(*v).ok(),
            Self::I32(v) if *v >= 0 => Some(*v as usize),
            Self::I64(v) if *v >= 0 => usize::try_from(*v).ok(),
            _ => None,
        }
    }

    pub fn as_f32(&self) -> Option<f32> {
        match self {
            Self::F32(v) => Some(*v),
            Self::F64(v) => Some(*v as f32),
            Self::U32(v) => Some(*v as f32),
            Self::I32(v) => Some(*v as f32),
            _ => None,
        }
    }

    pub fn as_string_array(&self) -> Option<&[String]> {
        match self {
            Self::StringArray(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    pub fn as_i32_array(&self) -> Option<&[i32]> {
        match self {
            Self::I32Array(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    pub fn as_u32_array(&self) -> Option<&[u32]> {
        match self {
            Self::U32Array(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    pub fn as_bool_array(&self) -> Option<&[bool]> {
        match self {
            Self::BoolArray(v) => Some(v.as_slice()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TensorInfo {
    pub dims: Vec<usize>,
    pub ggml_type: GgmlType,
    pub offset: usize,
    pub byte_len: usize,
}

pub struct GgufFile {
    pub metadata: HashMap<String, GgufValue>,
    pub tensors: HashMap<String, TensorInfo>,
    pub data_offset: usize,
    pub bytes: Vec<u8>,
}

impl GgufFile {
    pub fn load(path: &Path) -> Result<Self, String> {
        let mut file = File::open(path).map_err(|e| format!("open GGUF {}: {e}", path.display()))?;
        let size = file.metadata().map(|m| m.len() as usize).unwrap_or(0);
        // Exact-size allocation avoids Vec doubling capacity (saving 3–5 GB peak RAM on Gemma 4 E2B/E4B).
        let bytes = if size > 0 {
            let mut buf = vec![0u8; size];
            file.read_exact(&mut buf).map_err(|e| format!("read GGUF {}: {e}", path.display()))?;
            buf
        } else {
            let mut buf = Vec::new();
            file.read_to_end(&mut buf).map_err(|e| format!("read GGUF {}: {e}", path.display()))?;
            buf
        };
        Self::from_bytes(bytes)
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, String> {
        let mut cur = Cursor::new(&bytes);
        let magic = cur.read_bytes(4)?;
        if magic != GGUF_MAGIC {
            return Err("invalid GGUF magic header".into());
        }
        let version = cur.read_u32()?;
        if version != 2 && version != 3 {
            return Err(format!("unsupported GGUF version {version}"));
        }
        let tensor_count = usize::try_from(cur.read_u64()?).map_err(|_| "tensor_count overflow".to_string())?;
        let kv_count = usize::try_from(cur.read_u64()?).map_err(|_| "kv_count overflow".to_string())?;

        let mut metadata = HashMap::with_capacity(kv_count.min(256));
        for _ in 0..kv_count {
            let key = cur.read_string()?;
            let vtype = cur.read_u32()?;
            let val = read_value(&mut cur, vtype, &key)?;
            metadata.insert(key, val);
        }

        let alignment = metadata
            .get("general.alignment")
            .and_then(GgufValue::as_usize)
            .filter(|&a| a > 0 && a.is_power_of_two())
            .unwrap_or(DEFAULT_ALIGNMENT);

        let mut tensors = HashMap::with_capacity(tensor_count.min(1024));
        for _ in 0..tensor_count {
            let name = cur.read_string()?;
            let n_dims = cur.read_u32()? as usize;
            if n_dims == 0 || n_dims > 4 {
                return Err(format!("tensor {name} has unsupported rank {n_dims}"));
            }
            let mut dims = Vec::with_capacity(n_dims);
            for _ in 0..n_dims {
                dims.push(usize::try_from(cur.read_u64()?).map_err(|_| "dim overflow".to_string())?);
            }
            let ggml_type = GgmlType::from_u32(cur.read_u32()?)?;
            let offset = usize::try_from(cur.read_u64()?).map_err(|_| "tensor offset overflow".to_string())?;
            let n_rows: usize = dims[1..]
                .iter()
                .copied()
                .try_fold(1usize, usize::checked_mul)
                .ok_or_else(|| format!("tensor {name} row count overflow"))?
                .max(1);
            let byte_len = ggml_type.row_bytes(dims[0])?.checked_mul(n_rows).ok_or_else(|| "tensor byte_len overflow".to_string())?;
            tensors.insert(name, TensorInfo { dims, ggml_type, offset, byte_len });
        }

        let data_offset = align_up(cur.pos, alignment);
        if data_offset > bytes.len() {
            return Err("truncated GGUF file before tensor data".into());
        }
        for (name, info) in &tensors {
            let end = data_offset.checked_add(info.offset).and_then(|s| s.checked_add(info.byte_len));
            if end.is_none_or(|e| e > bytes.len()) {
                return Err(format!("tensor {name} extends past EOF"));
            }
        }
        Ok(Self { metadata, tensors, data_offset, bytes })
    }

    pub fn tensor_bytes(&self, name: &str) -> Result<(&TensorInfo, &[u8]), String> {
        let info = self.tensors.get(name).ok_or_else(|| format!("missing GGUF tensor '{name}'"))?;
        let start = self.data_offset + info.offset;
        Ok((info, &self.bytes[start..start + info.byte_len]))
    }

    pub fn meta_str(&self, key: &str) -> Option<&str> {
        self.metadata.get(key).and_then(GgufValue::as_str)
    }

    pub fn meta_usize(&self, key: &str) -> Option<usize> {
        self.metadata.get(key).and_then(GgufValue::as_usize)
    }

    pub fn meta_f32(&self, key: &str) -> Option<f32> {
        self.metadata.get(key).and_then(GgufValue::as_f32)
    }

    pub fn meta_bool_array(&self, key: &str) -> Option<&[bool]> {
        self.metadata.get(key).and_then(GgufValue::as_bool_array)
    }

    pub fn meta_usize_per_layer(&self, key: &str, n_layers: usize) -> Option<Vec<usize>> {
        let val = self.metadata.get(key)?;
        if let Some(arr) = val.as_u32_array() {
            if arr.len() == n_layers {
                return Some(arr.iter().map(|&v| v as usize).collect());
            }
        }
        if let Some(arr) = val.as_i32_array() {
            if arr.len() == n_layers && arr.iter().all(|&v| v >= 0) {
                return Some(arr.iter().map(|&v| v as usize).collect());
            }
        }
        val.as_usize().map(|scalar| vec![scalar; n_layers])
    }
}

fn align_up(offset: usize, alignment: usize) -> usize {
    let rem = offset % alignment;
    if rem == 0 {
        offset
    } else {
        offset + (alignment - rem)
    }
}

struct Cursor<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn read_bytes(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.pos.checked_add(n).ok_or_else(|| "GGUF cursor overflow".to_string())?;
        if end > self.buf.len() {
            return Err(io::Error::from(io::ErrorKind::UnexpectedEof).to_string());
        }
        let slice = &self.buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, String> {
        Ok(self.read_bytes(1)?[0])
    }
    fn read_i8(&mut self) -> Result<i8, String> {
        Ok(self.read_u8()? as i8)
    }
    fn read_u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.read_bytes(2)?.try_into().map_err(|_| "u16")?))
    }
    fn read_i16(&mut self) -> Result<i16, String> {
        Ok(i16::from_le_bytes(self.read_bytes(2)?.try_into().map_err(|_| "i16")?))
    }
    fn read_u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.read_bytes(4)?.try_into().map_err(|_| "u32")?))
    }
    fn read_i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.read_bytes(4)?.try_into().map_err(|_| "i32")?))
    }
    fn read_u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.read_bytes(8)?.try_into().map_err(|_| "u64")?))
    }
    fn read_i64(&mut self) -> Result<i64, String> {
        Ok(i64::from_le_bytes(self.read_bytes(8)?.try_into().map_err(|_| "i64")?))
    }
    fn read_f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.read_bytes(4)?.try_into().map_err(|_| "f32")?))
    }
    fn read_f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_le_bytes(self.read_bytes(8)?.try_into().map_err(|_| "f64")?))
    }
    fn read_string(&mut self) -> Result<String, String> {
        let len = usize::try_from(self.read_u64()?).map_err(|_| "string length overflow".to_string())?;
        let raw = self.read_bytes(len)?;
        Ok(String::from_utf8_lossy(raw).into_owned())
    }
}

fn read_value(cur: &mut Cursor<'_>, vtype: u32, key: &str) -> Result<GgufValue, String> {
    match vtype {
        0 => Ok(GgufValue::U8(cur.read_u8()?)),
        1 => Ok(GgufValue::I8(cur.read_i8()?)),
        2 => Ok(GgufValue::U16(cur.read_u16()?)),
        3 => Ok(GgufValue::I16(cur.read_i16()?)),
        4 => Ok(GgufValue::U32(cur.read_u32()?)),
        5 => Ok(GgufValue::I32(cur.read_i32()?)),
        6 => Ok(GgufValue::F32(cur.read_f32()?)),
        7 => Ok(GgufValue::Bool(cur.read_u8()? != 0)),
        8 => Ok(GgufValue::String(cur.read_string()?)),
        9 => read_array(cur, key),
        10 => Ok(GgufValue::U64(cur.read_u64()?)),
        11 => Ok(GgufValue::I64(cur.read_i64()?)),
        12 => Ok(GgufValue::F64(cur.read_f64()?)),
        other => Err(format!("unknown GGUF metadata type {other} for key '{key}'")),
    }
}

fn read_array(cur: &mut Cursor<'_>, key: &str) -> Result<GgufValue, String> {
    let elem_type = cur.read_u32()?;
    let len = usize::try_from(cur.read_u64()?).map_err(|_| "array length overflow".to_string())?;
    let keep = matches!(key, "tokenizer.ggml.tokens" | "tokenizer.ggml.merges" | "tokenizer.ggml.token_type" | "tokenizer.ggml.scores")
        || key.ends_with(".sliding_window_pattern")
        || key.ends_with(".feed_forward_length")
        || key.ends_with(".head_count_kv")
        || key.ends_with(".head_count");
    let rem = cur.buf.len().saturating_sub(cur.pos);
    let min_elem = match elem_type {
        0 | 1 | 7 => 1usize,
        2 | 3 => 2,
        4..=6 => 4,
        8 | 10..=12 => 8,
        _ => return Err(format!("unsupported GGUF array element type {elem_type} for '{key}'")),
    };
    if len > rem / min_elem {
        return Err(format!("GGUF array '{key}' length {len} exceeds remaining file bytes ({rem})"));
    }
    match elem_type {
        8 => {
            if keep {
                let mut out = Vec::with_capacity(len);
                for _ in 0..len {
                    out.push(cur.read_string()?);
                }
                Ok(GgufValue::StringArray(out))
            } else {
                for _ in 0..len {
                    let slen = usize::try_from(cur.read_u64()?).map_err(|_| "str len".to_string())?;
                    cur.read_bytes(slen)?;
                }
                Ok(GgufValue::OtherArray)
            }
        }
        5 => {
            if keep {
                let mut out = Vec::with_capacity(len);
                for _ in 0..len {
                    out.push(cur.read_i32()?);
                }
                Ok(GgufValue::I32Array(out))
            } else {
                cur.read_bytes(len.saturating_mul(4))?;
                Ok(GgufValue::OtherArray)
            }
        }
        4 => {
            if keep {
                let mut out = Vec::with_capacity(len);
                for _ in 0..len {
                    out.push(cur.read_u32()?);
                }
                Ok(GgufValue::U32Array(out))
            } else {
                cur.read_bytes(len.saturating_mul(4))?;
                Ok(GgufValue::OtherArray)
            }
        }
        6 => {
            if keep {
                let mut out = Vec::with_capacity(len);
                for _ in 0..len {
                    out.push(cur.read_f32()?);
                }
                Ok(GgufValue::F32Array(out))
            } else {
                cur.read_bytes(len.saturating_mul(4))?;
                Ok(GgufValue::OtherArray)
            }
        }
        7 => {
            if keep {
                let raw = cur.read_bytes(len)?;
                Ok(GgufValue::BoolArray(raw.iter().map(|&b| b != 0).collect()))
            } else {
                cur.read_bytes(len)?;
                Ok(GgufValue::OtherArray)
            }
        }
        0 | 1 => {
            cur.read_bytes(len)?;
            Ok(GgufValue::OtherArray)
        }
        2 | 3 => {
            cur.read_bytes(len.saturating_mul(2))?;
            Ok(GgufValue::OtherArray)
        }
        10..=12 => {
            cur.read_bytes(len.saturating_mul(8))?;
            Ok(GgufValue::OtherArray)
        }
        9 => {
            for _ in 0..len {
                read_array(cur, "")?;
            }
            Ok(GgufValue::OtherArray)
        }
        other => Err(format!("unknown GGUF array element type {other}")),
    }
}
