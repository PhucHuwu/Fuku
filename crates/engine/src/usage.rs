use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What an answer took.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usage {
    /// Tokens the model has read, also those it had read before.
    pub input: u64,
    /// Tokens the model has written.
    pub output: u64,
    /// How much of the account's plan is used up. Only Claude Code tells.
    pub limits: Vec<Limit>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Limit {
    pub period: Period,
    /// 1 when nothing is left.
    pub used: f64,
    /// Seconds since 1970.
    pub resets: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Period {
    /// Five hours.
    Session,
    Week,
}

/// Reads what Claude Code tells about the plan.
pub(crate) fn limits(info: &Value) -> Vec<Limit> {
    let windows = [("five_hour", Period::Session), ("seven_day", Period::Week)];
    let read = |(name, period)| {
        let window = &info["unifiedWindows"][name];
        Some(Limit {
            period,
            used: window["utilization"].as_f64()?,
            resets: window["resetsAt"].as_u64()?,
        })
    };
    windows.into_iter().filter_map(read).collect()
}

/// How long the model may think. More takes longer and uses up more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    Medium,
    High,
}

impl Effort {
    /// All engines use the same words.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn limits_of_a_plan_are_read() {
        let info = json!({ "status": "allowed", "unifiedWindows": {
            "five_hour": { "utilization": 0.54, "resetsAt": 1_798_043_400_u64 },
            "seven_day": { "utilization": 0.28 },
        } });
        let limit = Limit {
            period: Period::Session,
            used: 0.54,
            resets: 1_798_043_400,
        };
        assert_eq!(limits(&info), [limit]);
        assert_eq!(limits(&json!({ "status": "allowed" })), []);
    }
}
