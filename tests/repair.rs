use plato_runtime_kernel::delta::{apply_delta, compute_delta};
use plato_runtime_kernel::merge::{render_merge, three_way_merge};
use plato_runtime_kernel::{extract_assertions, validate_payload};

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

#[test]
fn a_patch_rebuilds_the_text_exactly() {
    let mut r = Rng(3);
    let mut text = || -> String {
        (0..r.below(12))
            .map(|_| ["a", "b", "", "\n", "\r\n"][r.below(5) as usize])
            .collect()
    };
    for _ in 0..4000 {
        let (a, b) = (text(), text());
        assert_eq!(
            apply_delta(&a, &compute_delta(&a, &b)).unwrap(),
            b,
            "{a:?} {b:?}"
        );
    }
    assert!(apply_delta("x", &compute_delta("a", "b")).is_err());
}

/// Each side edits its own stretches of a base with all lines different, with
/// an untouched line between stretches. The merge must hold every edit.
#[test]
fn separate_edits_are_both_kept() {
    let mut r = Rng(11);
    for round in 0..2000 {
        let (mut base, mut ours, mut theirs, mut want) = (vec![], vec![], vec![], vec![]);
        for block in 0..1 + r.below(6) {
            let keep = format!("keep{block}");
            for v in [&mut base, &mut ours, &mut theirs, &mut want] {
                v.push(keep.clone());
            }
            let old: Vec<String> = (0..r.below(3)).map(|i| format!("old{block}.{i}")).collect();
            let new: Vec<String> = (0..r.below(3)).map(|i| format!("new{block}.{i}")).collect();
            let who = r.below(3);
            base.extend(old.clone());
            ours.extend(if who == 0 { new.clone() } else { old.clone() });
            theirs.extend(if who == 1 { new.clone() } else { old.clone() });
            want.extend(if who == 2 { old } else { new });
        }
        let join = |v: &[String]| v.iter().map(|l| format!("{l}\n")).collect::<String>();
        let m = three_way_merge(&join(&base), &join(&ours), &join(&theirs));
        assert!(!m.has_conflicts, "round {round}");
        assert_eq!(render_merge(&m), join(&want), "round {round}");
    }
}

#[test]
fn what_cannot_be_checked_does_not_pass() {
    for rule in [
        "pressure must be below 5",
        "output should be calm",
        "be nice",
        "must not contain ERROR or FAIL",
        "shall not contain 'A' unless tested",
    ] {
        assert!(
            !validate_payload("all good", &[rule.into()]).passed,
            "{rule}"
        );
    }
    assert!(!validate_payload("all good", &[]).passed);
}

#[test]
fn hyphens_and_sections_survive_extraction() {
    let spec = "## Behavioral Constraints\n- must not contain e-stop\n### More\n1. must contain a*b\n## Other\n- no\n## Behavioral Constraints\n- must contain Z";
    let a = extract_assertions(spec);
    assert_eq!(
        a,
        [
            "must not contain e-stop",
            "must contain a*b",
            "must contain Z"
        ]
    );
    assert!(!validate_payload("e-stop a*b Z", &a).passed);
    assert!(validate_payload("a*b Z", &a).passed);
}
