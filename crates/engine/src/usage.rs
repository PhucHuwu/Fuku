use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What an answer took.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usage {
    /// The one that answered. Only Claude Code tells.
    pub model: String,
    /// Tokens the model has read, also those it had read before.
    pub input: u64,
    /// The part of `input` that the server still knew from the call before. It costs much less.
    pub cached: u64,
    /// Tokens the model has written.
    pub output: u64,
    /// How often the model was called. It reads everything again after each use of a tool. Only Claude Code tells.
    pub calls: u64,
    /// How much of the account's plan is used up. Only Claude Code tells.
    pub limits: Vec<Limit>,
    /// How full the model's memory is after the answer.
    pub context: Option<Context>,
}

/// How much the model has in mind: the conversation, the instructions and the files it has read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Context {
    /// In tokens.
    pub used: u64,
    /// The most the model can have in mind. Nothing when nobody has told.
    pub size: Option<u64>,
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    Medium,
    High,
    XHigh,
    Max,
}

impl Effort {
    pub const ALL: [Self; 5] = [Self::Low, Self::Medium, Self::High, Self::XHigh, Self::Max];

    pub(crate) fn find(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|effort| effort.name() == name)
    }

    /// What comes closest without taking more, when a model does not offer every level.
    pub(crate) fn within(self, offered: impl IntoIterator<Item = Self>) -> Option<Self> {
        offered.into_iter().filter(|one| *one <= self).max()
    }

    /// All engines use the same words.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::XHigh => "xhigh",
            Self::Max => "max",
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_level_that_is_not_offered_becomes_the_next_lower_one() {
        let offered = [Effort::Low, Effort::High];
        assert_eq!(Effort::Max.within(offered), Some(Effort::High));
        assert_eq!(Effort::Medium.within(offered), Some(Effort::Low));
        assert_eq!(Effort::Low.within([]), None);
        assert_eq!(Effort::find("xhigh"), Some(Effort::XHigh));
        assert_eq!(serde_json::to_value(Effort::XHigh).unwrap(), "xhigh");
    }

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
