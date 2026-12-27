//! Three-way merge — reconcile concurrent edits against a common base.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum MergeLine {
    Clean(String),
    Conflict { ours: String, theirs: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MergeResult {
    pub has_conflicts: bool,
    pub lines: Vec<MergeLine>,
    pub clean_count: usize,
    pub conflict_count: usize,
}

/// The largest comparison [`three_way_merge`] makes, in (base lines) x
/// (other lines) after equal starts and ends are set aside.
const MAX_CELLS: usize = 4_000_000;

/// For each base line, the line of `other` it is matched with in a longest
/// common subsequence. `None` if that would be too large to work out.
fn matches(base: &[&str], other: &[&str]) -> Option<Vec<Option<usize>>> {
    let start = base.iter().zip(other).take_while(|(a, b)| a == b).count();
    let end = base[start..]
        .iter()
        .rev()
        .zip(other[start..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let a = &base[start..base.len() - end];
    let b = &other[start..other.len() - end];
    let width = b.len() + 1;
    let cells = (a.len() + 1).checked_mul(width)?;
    if cells > MAX_CELLS {
        return None;
    }
    let mut len = vec![0u32; cells];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            len[i * width + j] = if a[i] == b[j] {
                len[(i + 1) * width + j + 1] + 1
            } else {
                len[(i + 1) * width + j].max(len[i * width + j + 1])
            };
        }
    }
    let mut out = vec![None; base.len()];
    for (i, m) in out.iter_mut().enumerate().take(start) {
        *m = Some(i);
    }
    for k in 0..end {
        out[base.len() - 1 - k] = Some(other.len() - 1 - k);
    }
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            out[start + i] = Some(start + j);
            i += 1;
            j += 1;
        } else if len[(i + 1) * width + j] >= len[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    Some(out)
}

impl MergeResult {
    fn push_chunk(&mut self, base: &[&str], ours: &[&str], theirs: &[&str]) {
        let take = if ours == theirs || theirs == base {
            ours
        } else if ours == base {
            theirs
        } else {
            self.has_conflicts = true;
            self.conflict_count += 1;
            self.lines.push(MergeLine::Conflict {
                ours: ours.join("\n"),
                theirs: theirs.join("\n"),
            });
            return;
        };
        for line in take {
            self.push_clean(line);
        }
    }

    fn push_clean(&mut self, line: &str) {
        self.clean_count += 1;
        self.lines.push(MergeLine::Clean(line.to_string()));
    }
}

/// Three-way merge: reconcile ours and theirs against a common base.
///
/// Changes to separate parts are both kept. Changes to the same or touching
/// lines that differ are a conflict, which may cover several lines. Line
/// endings become `\n`. Texts too large to compare become one conflict.
pub fn three_way_merge(base: &str, ours: &str, theirs: &str) -> MergeResult {
    let base: Vec<&str> = base.lines().collect();
    let ours: Vec<&str> = ours.lines().collect();
    let theirs: Vec<&str> = theirs.lines().collect();
    let mut result = MergeResult {
        has_conflicts: false,
        lines: Vec::new(),
        clean_count: 0,
        conflict_count: 0,
    };

    let (Some(in_ours), Some(in_theirs)) = (matches(&base, &ours), matches(&base, &theirs)) else {
        result.push_chunk(&base, &ours, &theirs);
        return result;
    };
    // Base lines that both sides kept split the texts into chunks.
    let (mut b, mut o, mut t) = (0, 0, 0);
    for (i, (io, it)) in in_ours.iter().zip(&in_theirs).enumerate() {
        if let (Some(io), Some(it)) = (*io, *it) {
            result.push_chunk(&base[b..i], &ours[o..io], &theirs[t..it]);
            result.push_clean(base[i]);
            (b, o, t) = (i + 1, io + 1, it + 1);
        }
    }
    result.push_chunk(&base[b..], &ours[o..], &theirs[t..]);
    result
}

/// Render merge result to text with conflict markers.
pub fn render_merge(result: &MergeResult) -> String {
    let mut out = String::new();
    for line in &result.lines {
        match line {
            MergeLine::Clean(text) => out.push_str(&format!("{}\n", text)),
            MergeLine::Conflict { ours, theirs } => {
                out.push_str("<<<<<<< OURS\n");
                if !ours.is_empty() {
                    out.push_str(&format!("{}\n", ours));
                }
                out.push_str("=======\n");
                if !theirs.is_empty() {
                    out.push_str(&format!("{}\n", theirs));
                }
                out.push_str(">>>>>>> THEIRS\n");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_merge_no_changes() {
        let r = three_way_merge("a\nb", "a\nb", "a\nb");
        assert!(!r.has_conflicts);
        assert_eq!(r.clean_count, 2);
    }
    #[test]
    fn test_merge_ours_only() {
        let r = three_way_merge("a", "b", "a");
        assert!(!r.has_conflicts);
        assert_eq!(r.lines[0], MergeLine::Clean("b".into()));
    }
    #[test]
    fn test_merge_theirs_only() {
        let r = three_way_merge("a", "a", "c");
        assert!(!r.has_conflicts);
        assert_eq!(r.lines[0], MergeLine::Clean("c".into()));
    }
    #[test]
    fn test_merge_both_same() {
        let r = three_way_merge("a", "b", "b");
        assert!(!r.has_conflicts);
    }
    #[test]
    fn test_merge_conflict() {
        let r = three_way_merge("a", "b", "c");
        assert!(r.has_conflicts);
        assert_eq!(r.conflict_count, 1);
    }
    #[test]
    fn test_merge_mixed() {
        let r = three_way_merge("a\nb\nc", "x\nb\nc", "a\nb\ny");
        assert!(!r.has_conflicts);
        assert_eq!(r.clean_count, 3);
    }
    #[test]
    fn test_render_clean() {
        let r = three_way_merge("a", "b", "b");
        let text = render_merge(&r);
        assert!(!text.contains("<<<<<"));
    }
    #[test]
    fn test_render_conflict() {
        let r = three_way_merge("a", "b", "c");
        let text = render_merge(&r);
        assert!(text.contains("OURS"));
        assert!(text.contains("THEIRS"));
    }
    #[test]
    fn test_merge_counts() {
        let r = three_way_merge("a\nb\nc", "d\nb\ne", "a\nf\ne");
        // No line is kept by both sides, so it is one conflict.
        assert_eq!((r.clean_count, r.conflict_count), (0, 1));
    }
}
