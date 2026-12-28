//! Temporal edges over run-local object IDs. End indices are exclusive.
use serde::Serialize;
use std::collections::BTreeMap;
type Location = (usize, u64);
#[derive(Debug, Serialize)]
pub struct Relation {
    slot: Location,
    target: Location,
    pub start: u64,
    pub end: Option<u64>,
    reason: &'static str,
}
#[derive(Default)]
pub struct Timeline {
    active: BTreeMap<Location, usize>,
    history: Vec<Relation>,
}
impl Timeline {
    /// LP64 adapter supplies pointer width eight. Other byte stores close
    /// overlapping edges even when the new bytes are opaque.
    pub fn write(
        &mut self,
        event: u64,
        (id, offset): Location,
        width: u64,
        target: Option<Location>,
    ) {
        if width == 0 {
            return;
        }
        let keys = self
            .active
            .range((id, offset.saturating_sub(7))..(id, offset.saturating_add(width)))
            .map(|(&k, _)| k)
            .collect::<Vec<_>>();
        for key in keys {
            let old = self.active.remove(&key).unwrap();
            self.history[old].end = Some(event);
            self.history[old].reason = "overwritten";
        }
        if let Some(target) = target {
            self.active.insert((id, offset), self.history.len());
            self.history.push(Relation {
                slot: (id, offset),
                target,
                start: event,
                end: None,
                reason: "open_at_end",
            });
        }
    }
    pub fn finish(mut self, expiry: impl Fn(usize) -> Option<u64>) -> Vec<Relation> {
        for edge in &mut self.history {
            for (id, reason) in [
                (edge.slot.0, "source_ended"),
                (edge.target.0, "target_ended"),
            ] {
                if let Some(at) = expiry(id) {
                    if edge.end.is_none_or(|e| e > at) {
                        edge.end = Some(at);
                        edge.reason = reason;
                    }
                }
            }
        }
        self.history
    }
}
#[test]
fn overlap_and_expiry_are_distinct() {
    let mut t = Timeline::default();
    t.write(1, (1, 0), 8, Some((2, 6)));
    t.write(2, (1, 8), 8, Some((3, 0)));
    t.write(3, (1, 7), 1, None);
    t.write(6, (1, 8), 8, None);
    let log = t.finish(|i| (i == 3).then_some(4));
    assert_eq!(log[0].end, Some(3));
    assert_eq!(log[1].end, Some(4));
    assert_eq!(log[1].reason, "target_ended");
}
