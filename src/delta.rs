//! Delta compression — line-based diff with hashing.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffOp {
    pub line: usize,
    pub op: String, // "ADD" or "REM"
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaPatch {
    pub base_checksum: u64,
    pub current_checksum: u64,
    pub ops: Vec<DiffOp>,
}

/// Compute a simple hash for text content. It finds accidents, not tampering.
pub fn text_hash(text: &str) -> u64 {
    let mut hash: u64 = 5381;
    for b in text.bytes() {
        hash = hash.wrapping_mul(33).wrapping_add(b as u64);
    }
    hash
}

/// Compute a line-by-line delta between two texts. Lines are compared by
/// position, so one inserted line also rewrites the lines after it.
pub fn compute_delta(base: &str, current: &str) -> DeltaPatch {
    let base_lines: Vec<&str> = base.split('\n').collect();
    let curr_lines: Vec<&str> = current.split('\n').collect();
    let mut ops = Vec::new();
    for i in 0..base_lines.len().max(curr_lines.len()) {
        let (old, new) = (base_lines.get(i), curr_lines.get(i));
        if old == new {
            continue;
        }
        if let Some(old) = old {
            ops.push(DiffOp {
                line: i,
                op: "REM".into(),
                text: old.to_string(),
            });
        }
        if let Some(new) = new {
            ops.push(DiffOp {
                line: i,
                op: "ADD".into(),
                text: new.to_string(),
            });
        }
    }

    DeltaPatch {
        base_checksum: text_hash(base),
        current_checksum: text_hash(current),
        ops,
    }
}

/// Apply a delta patch to base text. A `REM` line number counts in the base and
/// an `ADD` line number counts in the result.
///
/// Errors if the patch is for another text, is damaged, or does not give the
/// text it was made for.
pub fn apply_delta(base: &str, patch: &DeltaPatch) -> Result<String, String> {
    if text_hash(base) != patch.base_checksum {
        return Err("the patch was made for a different text".into());
    }
    let lines: Vec<&str> = base.split('\n').collect();
    let mut removed = HashSet::new();
    let mut added = HashMap::new();
    for op in &patch.ops {
        match op.op.as_str() {
            "ADD" => {
                if added.insert(op.line, op.text.as_str()).is_some() {
                    return Err(format!("two additions at line {}", op.line));
                }
            }
            "REM" => {
                if lines.get(op.line) != Some(&op.text.as_str()) || !removed.insert(op.line) {
                    return Err(format!("cannot remove line {}", op.line));
                }
            }
            other => return Err(format!("unknown operation {other:?}")),
        }
    }
    let mut kept = lines
        .iter()
        .enumerate()
        .filter(|(i, _)| !removed.contains(i))
        .map(|(_, l)| *l);
    let mut out = Vec::new();
    while let Some(line) = added.remove(&out.len()).or_else(|| kept.next()) {
        out.push(line);
    }
    if !added.is_empty() {
        return Err("an addition is past the end of the text".into());
    }
    let out = out.join("\n");
    if text_hash(&out) != patch.current_checksum {
        return Err("the result does not match the patch checksum".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_deterministic() {
        let h1 = text_hash("hello");
        let h2 = text_hash("hello");
        assert_eq!(h1, h2);
    }
    #[test]
    fn test_hash_different() {
        let h1 = text_hash("hello");
        let h2 = text_hash("world");
        assert_ne!(h1, h2);
    }
    #[test]
    fn test_delta_no_change() {
        let d = compute_delta("abc", "abc");
        assert!(d.ops.is_empty());
    }
    #[test]
    fn test_delta_line_change() {
        let d = compute_delta("old line", "new line");
        assert_eq!(d.ops.len(), 2);
        assert_eq!(d.ops[0].op, "REM");
        assert_eq!(d.ops[1].op, "ADD");
    }
    #[test]
    fn test_delta_addition() {
        let d = compute_delta("line1", "line1\nline2");
        assert_eq!(d.ops.len(), 1);
        assert_eq!(d.ops[0].op, "ADD");
    }
    #[test]
    fn test_delta_deletion() {
        let d = compute_delta("line1\nline2", "line1");
        assert_eq!(d.ops.len(), 1);
        assert_eq!(d.ops[0].op, "REM");
    }
    #[test]
    fn test_delta_checksums() {
        let d = compute_delta("a", "b");
        assert_ne!(d.base_checksum, d.current_checksum);
    }
    #[test]
    fn test_apply_delta_change() {
        let base = "old";
        let patch = compute_delta(base, "new");
        let result = apply_delta(base, &patch).unwrap();
        assert_eq!(result, "new");
    }
    #[test]
    fn test_apply_delta_add() {
        let base = "line1";
        let patch = compute_delta(base, "line1\nline2");
        let result = apply_delta(base, &patch).unwrap();
        assert!(result.contains("line2"));
    }
}
