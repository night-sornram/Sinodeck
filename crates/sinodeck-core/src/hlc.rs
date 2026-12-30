use chrono::Utc;
use serde::{Deserialize, Serialize};

/// Hybrid Logical Clock (HLC) for local-first causal ordering across offline devices.
/// Encoded as `<15-digit-epoch-ms>-<4-hex-counter>-<node_id>` so lexicographical string
/// comparison equals causal + chronological order.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HlcClock {
    pub node_id: String,
    last_ms: u64,
    counter: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParsedHlc {
    pub physical_ms: u64,
    pub counter: u16,
    pub node_id: String,
}

impl HlcClock {
    pub fn new(node_id: impl Into<String>) -> Self {
        Self {
            node_id: node_id.into(),
            last_ms: 0,
            counter: 0,
        }
    }

    pub fn now_at(&mut self, wall_ms: u64) -> String {
        if wall_ms > self.last_ms {
            self.last_ms = wall_ms;
            self.counter = 0;
        } else {
            self.counter = self.counter.saturating_add(1);
        }
        Self::format(self.last_ms, self.counter, &self.node_id)
    }

    pub fn now(&mut self) -> String {
        let wall_ms = Utc::now().timestamp_millis().max(0) as u64;
        self.now_at(wall_ms)
    }

    /// Advances local clock upon observing a remote HLC timestamp during sync merge.
    pub fn observe_at(&mut self, remote_hlc: &str, wall_ms: u64) -> String {
        if let Some(remote) = Self::parse(remote_hlc) {
            let max_ms = wall_ms.max(self.last_ms).max(remote.physical_ms);
            if max_ms == self.last_ms && max_ms == remote.physical_ms {
                self.counter = self.counter.max(remote.counter).saturating_add(1);
            } else if max_ms == self.last_ms {
                self.counter = self.counter.saturating_add(1);
            } else if max_ms == remote.physical_ms {
                self.last_ms = max_ms;
                self.counter = remote.counter.saturating_add(1);
            } else {
                self.last_ms = max_ms;
                self.counter = 0;
            }
            Self::format(self.last_ms, self.counter, &self.node_id)
        } else {
            self.now_at(wall_ms)
        }
    }

    pub fn observe(&mut self, remote_hlc: &str) -> String {
        let wall_ms = Utc::now().timestamp_millis().max(0) as u64;
        self.observe_at(remote_hlc, wall_ms)
    }

    pub fn format(ms: u64, counter: u16, node_id: &str) -> String {
        format!("{:015}-{:04x}-{}", ms, counter, node_id)
    }

    pub fn parse(raw: &str) -> Option<ParsedHlc> {
        let mut parts = raw.splitn(3, '-');
        let ms_str = parts.next()?;
        let cnt_str = parts.next()?;
        let node = parts.next()?;
        let physical_ms = ms_str.parse::<u64>().ok()?;
        let counter = u16::from_str_radix(cnt_str, 16).ok()?;
        Some(ParsedHlc {
            physical_ms,
            counter,
            node_id: node.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hlc_monotonic_within_same_millisecond() {
        let mut clock = HlcClock::new("macbook");
        let t1 = clock.now_at(1_700_000_000_000);
        let t2 = clock.now_at(1_700_000_000_000);
        let t3 = clock.now_at(1_699_999_999_999); // backward wall drift
        assert!(t1 < t2);
        assert!(t2 < t3);
    }

    #[test]
    fn hlc_advances_past_future_remote_clock() {
        let mut local = HlcClock::new("android_fold");
        let _ = local.now_at(1_700_000_000_000);
        let remote = HlcClock::format(1_700_000_005_000, 3, "macbook");
        let merged = local.observe_at(&remote, 1_700_000_000_100);
        assert!(merged > remote);
    }
}
