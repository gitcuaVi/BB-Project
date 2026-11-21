//! Đếm kết quả Engine trả về (06.03: hiển thị accepted/rejected).
use std::collections::BTreeMap;
use std::fmt::Write as _;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Summary {
    pub sent: u64,
    by_status: BTreeMap<String, u64>,
    by_code: BTreeMap<String, u64>,
}
impl Summary {
    pub fn record(&mut self, status: &str, code: Option<&str>) {
        self.sent += 1;
        *self.by_status.entry(status.to_owned()).or_default() += 1;
        if let Some(code) = code {
            *self.by_code.entry(format!("{status}/{code}")).or_default() += 1;
        }
    }
    pub fn count(&self, status: &str) -> u64 {
        self.by_status.get(status).copied().unwrap_or(0)
    }
    pub fn code_count(&self, status: &str, code: &str) -> u64 {
        self.by_code
            .get(&format!("{status}/{code}"))
            .copied()
            .unwrap_or(0)
    }
    pub fn render(&self) -> String {
        let mut text = format!("sent {}\n", self.sent);
        for (status, count) in &self.by_status {
            let _ = writeln!(text, "  {status}: {count}");
        }
        for (code, count) in &self.by_code {
            let _ = writeln!(text, "    {code}: {count}");
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_status_and_codes_and_renders_sorted() {
        let mut summary = Summary::default();
        summary.record("accepted", Some("answer_buffered"));
        summary.record("accepted", Some("answer_buffered"));
        summary.record("rejected", Some("outside_answer_window"));
        summary.record("backpressure", None);
        assert_eq!(summary.sent, 4);
        assert_eq!(summary.count("accepted"), 2);
        assert_eq!(summary.code_count("accepted", "answer_buffered"), 2);
        assert_eq!(summary.count("duplicate"), 0);
        assert_eq!(
            summary.render(),
            "sent 4\n  accepted: 2\n  backpressure: 1\n  rejected: 1\n    accepted/answer_buffered: 2\n    rejected/outside_answer_window: 1\n"
        );
    }
}
