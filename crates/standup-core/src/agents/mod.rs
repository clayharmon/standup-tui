pub mod prompts;

use std::fmt;

use serde::{Deserialize, Serialize};

/// The six team member roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentRole {
    Pm,
    Ux,
    Architect,
    SeniorDev,
    #[serde(rename = "jr_dev", alias = "junior_dev_1")]
    JrDev,
    #[serde(rename = "qe", alias = "junior_dev_2")]
    Qe,
}

impl AgentRole {
    pub const ALL: [Self; 6] =
        [Self::Pm, Self::Ux, Self::Architect, Self::SeniorDev, Self::JrDev, Self::Qe];

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Pm => "PM",
            Self::Ux => "UX",
            Self::Architect => "Architect",
            Self::SeniorDev => "Sr. Dev",
            Self::JrDev => "Jr. Dev",
            Self::Qe => "QE",
        }
    }

    pub const fn model(self) -> &'static str {
        match self {
            Self::Pm | Self::Ux | Self::Architect | Self::SeniorDev | Self::JrDev | Self::Qe => {
                "sonnet"
            }
        }
    }

    pub const fn is_devils_advocate(self) -> bool {
        matches!(self, Self::Architect | Self::SeniorDev)
    }

    pub const fn db_key(self) -> &'static str {
        match self {
            Self::Pm => "pm",
            Self::Ux => "ux",
            Self::Architect => "architect",
            Self::SeniorDev => "senior_dev",
            Self::JrDev => "jr_dev",
            Self::Qe => "qe",
        }
    }

    /// Parse a role from its database key string.
    pub fn from_db_key(key: &str) -> Option<Self> {
        match key {
            "pm" => Some(Self::Pm),
            "ux" => Some(Self::Ux),
            "architect" => Some(Self::Architect),
            "senior_dev" => Some(Self::SeniorDev),
            "jr_dev" | "junior_dev_1" => Some(Self::JrDev),
            "qe" | "junior_dev_2" => Some(Self::Qe),
            _ => None,
        }
    }

    /// Short mention name used for @ mentions in chat.
    pub const fn mention_name(self) -> &'static str {
        match self {
            Self::Pm => "pm",
            Self::Ux => "ux",
            Self::Architect => "arch",
            Self::SeniorDev => "senior",
            Self::JrDev => "jr",
            Self::Qe => "qe",
        }
    }

    /// All valid mention names for autocomplete.
    pub fn all_mention_names() -> Vec<(Self, &'static str)> {
        Self::ALL.iter().map(|r| (*r, r.mention_name())).collect()
    }

    pub const fn expertise(self) -> &'static [&'static str] {
        match self {
            Self::Pm => &[
                "product strategy",
                "user requirements",
                "prioritization",
                "scope management",
                "stakeholder communication",
            ],
            Self::Ux => &[
                "user experience",
                "information architecture",
                "accessibility",
                "user flows",
                "interaction design",
                "edge cases",
            ],
            Self::Architect => &[
                "system design",
                "scalability",
                "technical tradeoffs",
                "data modeling",
                "API design",
                "security architecture",
            ],
            Self::SeniorDev => &[
                "implementation patterns",
                "code architecture",
                "performance optimization",
                "testing strategy",
                "technical feasibility",
            ],
            Self::JrDev => &[
                "fresh perspective",
                "clarifying questions",
                "hidden assumptions",
                "documentation",
            ],
            Self::Qe => &[
                "test coverage",
                "bug detection",
                "edge cases",
                "regression testing",
                "quality gates",
            ],
        }
    }
}

impl fmt::Display for AgentRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

impl std::str::FromStr for AgentRole {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_db_key(s).ok_or_else(|| anyhow::anyhow!("unknown agent role: {s}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_roundtrip() {
        for role in AgentRole::ALL {
            let key = role.db_key();
            let parsed = AgentRole::from_db_key(key).unwrap();
            assert_eq!(parsed, role);
        }
    }

    #[test]
    fn from_str_roundtrip() {
        for role in AgentRole::ALL {
            let key = role.db_key();
            let parsed: AgentRole = key.parse().unwrap();
            assert_eq!(parsed, role);
        }
    }

    #[test]
    fn from_str_invalid() {
        assert!("invalid".parse::<AgentRole>().is_err());
    }

    #[test]
    fn all_has_six_members() {
        assert_eq!(AgentRole::ALL.len(), 6);
    }

    #[test]
    fn devils_advocates_are_correct() {
        assert!(AgentRole::Architect.is_devils_advocate());
        assert!(AgentRole::SeniorDev.is_devils_advocate());
        assert!(!AgentRole::Pm.is_devils_advocate());
        assert!(!AgentRole::Ux.is_devils_advocate());
        assert!(!AgentRole::JrDev.is_devils_advocate());
        assert!(!AgentRole::Qe.is_devils_advocate());
    }

    #[test]
    fn model_tiers() {
        for role in AgentRole::ALL {
            assert_eq!(role.model(), "sonnet", "{role:?} should use sonnet");
        }
    }

    #[test]
    fn mention_names_unique() {
        let names = AgentRole::all_mention_names();
        assert_eq!(names.len(), 6);
        let unique: std::collections::HashSet<&str> = names.iter().map(|(_, n)| *n).collect();
        assert_eq!(unique.len(), 6);
    }

    #[test]
    fn serde_roundtrip() {
        for role in AgentRole::ALL {
            let json = serde_json::to_string(&role).unwrap();
            let parsed: AgentRole = serde_json::from_str(&json).unwrap();
            assert_eq!(parsed, role);
        }
    }

    #[test]
    fn serde_aliases() {
        let jr: AgentRole = serde_json::from_str("\"junior_dev_1\"").unwrap();
        assert_eq!(jr, AgentRole::JrDev);
        let qe: AgentRole = serde_json::from_str("\"junior_dev_2\"").unwrap();
        assert_eq!(qe, AgentRole::Qe);
    }

    #[test]
    fn from_db_key_aliases() {
        assert_eq!(AgentRole::from_db_key("junior_dev_1"), Some(AgentRole::JrDev));
        assert_eq!(AgentRole::from_db_key("junior_dev_2"), Some(AgentRole::Qe));
        assert_eq!(AgentRole::from_db_key("bogus"), None);
    }

    #[test]
    fn display_impl() {
        assert_eq!(format!("{}", AgentRole::Pm), "PM");
        assert_eq!(format!("{}", AgentRole::SeniorDev), "Sr. Dev");
        assert_eq!(format!("{}", AgentRole::JrDev), "Jr. Dev");
    }

    #[test]
    fn expertise_non_empty() {
        for role in AgentRole::ALL {
            assert!(!role.expertise().is_empty(), "{role:?} should have at least one expertise");
        }
    }

    #[test]
    fn all_db_keys_unique() {
        let keys: std::collections::HashSet<&str> =
            AgentRole::ALL.iter().map(|r| r.db_key()).collect();
        assert_eq!(keys.len(), 6);
    }
}
