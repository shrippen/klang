//! The container: a `.glb` file into its JSON and its bytes, and numbers out of those. Every
//! count and offset comes from outside: all are checked, nothing is trusted.

use super::json::{Accessor, Doc, View};

/// Largest file read.
const MOST_FILE: usize = 64 << 20;
/// Largest JSON parsed: in memory it takes up to sixty times as much. A figure of 64 clips
/// needs about 5 MB.
const MOST_JSON: usize = 8 << 20;
const MAGIC: &[u8; 4] = b"glTF";
const VERSION: u32 = 2;
const JSON: &[u8; 4] = b"JSON";
const BIN: &[u8; 4] = b"BIN\0";
const HEADER: usize = 12;

// glTF's component types.
const I8: u32 = 5120;
const U8: u32 = 5121;
const I16: u32 = 5122;
const U16: u32 = 5123;
const U32: u32 = 5125;
const F32: u32 = 5126;

pub struct File<'a> {
    pub doc: Doc,
    bin: &'a [u8],
}

fn word(bytes: &[u8], at: usize) -> Result<usize, String> {
    let four = bytes.get(at..at + 4).and_then(|b| b.try_into().ok());
    let four: [u8; 4] = four.ok_or("the file ends early")?;
    Ok(u32::from_le_bytes(four) as usize)
}

/// The chunk at `at`: what it is, its bytes, and where the next begins.
fn chunk(bytes: &[u8], at: usize) -> Result<(&[u8], &[u8], usize), String> {
    let long = word(bytes, at)?;
    let from = at + 8;
    let end = from.checked_add(long).filter(|&end| end <= bytes.len());
    let end = end.ok_or("the file ends early")?;
    Ok((&bytes[at + 4..from], &bytes[from..end], end))
}

/// What the header says is the file: all of `bytes` but what follows its length.
fn whole(bytes: &[u8]) -> Result<&[u8], String> {
    if bytes.len() > MOST_FILE {
        return Err("the file is too large".into());
    }
    if bytes.get(..4) != Some(MAGIC) || word(bytes, 4)? != VERSION as usize {
        return Err("not a .glb file of glTF 2".into());
    }
    // The length written must be there: a cut file is no file.
    let long = word(bytes, 8)?;
    bytes.get(..long).ok_or("the file ends early".into())
}

impl<'a> File<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Self, String> {
        let bytes = whole(bytes)?;
        let (kind, text, next) = chunk(bytes, HEADER)?;
        if kind != JSON {
            return Err("no JSON at the start".into());
        }
        if text.len() > MOST_JSON {
            return Err("the file's JSON is too large".into());
        }
        let bin = if next < bytes.len() {
            chunk(bytes, next)?
        } else {
            (BIN.as_slice(), &bytes[next..], next)
        };
        if bin.0 != BIN {
            return Err("an unknown chunk".into());
        }
        let doc: Doc = serde_json::from_slice(text).map_err(|e| format!("bad JSON: {e}"))?;
        if doc.buffers.len() > 1 || doc.buffers.iter().any(|b| b.uri.is_some()) {
            return Err("data outside the file is not read".into());
        }
        Ok(Self { doc, bin: bin.1 })
    }

    /// The bytes of a buffer view.
    pub fn view(&self, at: usize) -> Result<(&'a [u8], &View), String> {
        let view = self.doc.buffer_views.get(at).ok_or("no such buffer view")?;
        let end = view.byte_offset.checked_add(view.byte_length);
        let bytes = end.and_then(|end| self.bin.get(view.byte_offset..end));
        match (view.buffer, bytes) {
            (0, Some(bytes)) => Ok((bytes, view)),
            _ => Err("a buffer view past the data".into()),
        }
    }

    pub fn accessor(&self, at: usize) -> Result<&Accessor, String> {
        self.doc.accessors.get(at).ok_or("no such accessor".into())
    }

    /// The numbers of accessor `at`, row by row, `width` to each. Normalised integers come as
    /// 0..1 (or -1..1). More than `most` rows are refused.
    pub fn numbers(&self, at: usize, width: usize, most: usize) -> Result<Vec<f64>, String> {
        let what = self.accessor(at)?;
        if columns(&what.kind) != Some(width) {
            return Err(format!("an accessor of {} where {width} belong", what.kind));
        }
        if what.count == 0 || what.count > most {
            return Err("an accessor of too many numbers, or none".into());
        }
        if what.sparse.is_some() {
            return Err("sparse accessors are not read".into());
        }
        let size = size(what.component_type)?;
        let (bytes, view) = self.view(what.buffer_view.ok_or("an accessor without data")?)?;
        let row = size * width;
        let stride = view.byte_stride.unwrap_or(row);
        let need = stride
            .checked_mul(what.count - 1)
            .and_then(|n| n.checked_add(what.byte_offset))
            .and_then(|n| n.checked_add(row));
        if stride < row || need.is_none_or(|need| need > bytes.len()) {
            return Err("an accessor past its data".into());
        }

        let mut all = Vec::with_capacity(what.count * width);
        for i in 0..what.count {
            let from = what.byte_offset + i * stride;
            for one in bytes[from..from + row].chunks_exact(size) {
                let value = number(one, what.component_type, what.normalized);
                if !value.is_finite() || value.abs() > f64::from(f32::MAX) {
                    return Err("a number that is none".into());
                }
                all.push(value);
            }
        }
        Ok(all)
    }
}

/// Bytes of one number of a component type.
fn size(kind: u32) -> Result<usize, String> {
    match kind {
        I8 | U8 => Ok(1),
        I16 | U16 => Ok(2),
        U32 | F32 => Ok(4),
        _ => Err("an unknown kind of number".into()),
    }
}

fn columns(kind: &str) -> Option<usize> {
    match kind {
        "SCALAR" => Some(1),
        "VEC2" => Some(2),
        "VEC3" => Some(3),
        "VEC4" => Some(4),
        "MAT4" => Some(16),
        _ => None,
    }
}

/// One number of `bytes`, which hold just it.
fn number(bytes: &[u8], kind: u32, normalized: bool) -> f64 {
    let mut four = [0; 4];
    four[..bytes.len()].copy_from_slice(bytes);
    let whole = u32::from_le_bytes(four);
    let (value, one) = match kind {
        F32 => return f64::from(f32::from_bits(whole)),
        I8 => (f64::from(whole as u8 as i8), f64::from(i8::MAX)),
        I16 => (f64::from(whole as u16 as i16), f64::from(i16::MAX)),
        U8 => (f64::from(whole), f64::from(u8::MAX)),
        U16 => (f64::from(whole), f64::from(u16::MAX)),
        _ => (f64::from(whole), f64::from(u32::MAX)),
    };
    if normalized {
        (value / one).max(-1.0)
    } else {
        value
    }
}
