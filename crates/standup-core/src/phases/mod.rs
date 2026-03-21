use std::fmt;

use serde::{Deserialize, Serialize};

/// The four planning phases, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Discovery,
    Rfc,
    UserStories,
    ImplPlan,
}

impl Phase {
    pub const ALL: [Self; 4] = [Self::Discovery, Self::Rfc, Self::UserStories, Self::ImplPlan];

    /// The next phase in the workflow, or `None` if terminal.
    pub const fn next(self) -> Option<Self> {
        match self {
            Self::Discovery => Some(Self::Rfc),
            Self::Rfc => Some(Self::UserStories),
            Self::UserStories => Some(Self::ImplPlan),
            Self::ImplPlan => None,
        }
    }

    /// Whether transitioning from `self` to `target` is valid.
    ///
    /// Forward skips are allowed (e.g. `Discovery` → `UserStories`) except
    /// that nothing may skip directly to `ImplPlan` — only
    /// `UserStories` → `ImplPlan` is permitted.
    pub const fn can_transition_to(self, target: Self) -> bool {
        matches!(
            (self, target),
            (Self::Discovery, Self::Rfc | Self::UserStories)
                | (Self::Rfc, Self::UserStories)
                | (Self::UserStories, Self::ImplPlan)
        )
    }

    /// Whether this phase is valid as a session starting phase.
    ///
    /// `ImplPlan` can never be a starting phase — it always requires
    /// user stories to have been produced first.
    pub const fn is_valid_starting_phase(self) -> bool {
        !matches!(self, Self::ImplPlan)
    }

    /// Artifact types required before entering this phase.
    pub const fn required_artifacts(self) -> &'static [&'static str] {
        match self {
            Self::Discovery => &[],
            Self::Rfc => &["prd"],
            Self::UserStories => &["rfc"],
            Self::ImplPlan => &["user_story"],
        }
    }

    /// The artifact type this phase produces.
    pub const fn output_artifact(self) -> &'static str {
        match self {
            Self::Discovery => "prd",
            Self::Rfc => "rfc",
            Self::UserStories => "user_story",
            Self::ImplPlan => "impl_plan",
        }
    }

    pub const fn db_key(self) -> &'static str {
        match self {
            Self::Discovery => "discovery",
            Self::Rfc => "rfc",
            Self::UserStories => "user_stories",
            Self::ImplPlan => "impl_plan",
        }
    }

    pub fn from_db_key(key: &str) -> Option<Self> {
        match key {
            "discovery" => Some(Self::Discovery),
            "rfc" => Some(Self::Rfc),
            "user_stories" => Some(Self::UserStories),
            "impl_plan" => Some(Self::ImplPlan),
            _ => None,
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Discovery => "Discovery",
            Self::Rfc => "RFC",
            Self::UserStories => "User Stories",
            Self::ImplPlan => "Implementation Plan",
        }
    }
}

impl fmt::Display for Phase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

impl std::str::FromStr for Phase {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_db_key(s).ok_or_else(|| anyhow::anyhow!("unknown phase: {s}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_chain_is_linear() {
        let mut phase = Phase::Discovery;
        let mut count = 1;
        while let Some(next) = phase.next() {
            assert!(phase.can_transition_to(next));
            phase = next;
            count += 1;
        }
        assert_eq!(count, 4);
        assert_eq!(phase, Phase::ImplPlan);
    }

    #[test]
    fn can_skip_to_rfc_and_user_stories() {
        assert!(Phase::Discovery.can_transition_to(Phase::Rfc));
        assert!(Phase::Discovery.can_transition_to(Phase::UserStories));
        assert!(Phase::Rfc.can_transition_to(Phase::UserStories));
    }

    #[test]
    fn cannot_skip_to_impl_plan() {
        assert!(!Phase::Discovery.can_transition_to(Phase::ImplPlan));
        assert!(!Phase::Rfc.can_transition_to(Phase::ImplPlan));
    }

    #[test]
    fn is_valid_starting_phase() {
        assert!(Phase::Discovery.is_valid_starting_phase());
        assert!(Phase::Rfc.is_valid_starting_phase());
        assert!(Phase::UserStories.is_valid_starting_phase());
        assert!(!Phase::ImplPlan.is_valid_starting_phase());
    }

    #[test]
    fn cannot_go_backwards() {
        assert!(!Phase::Rfc.can_transition_to(Phase::Discovery));
        assert!(!Phase::ImplPlan.can_transition_to(Phase::Discovery));
        assert!(!Phase::UserStories.can_transition_to(Phase::Discovery));
        assert!(!Phase::UserStories.can_transition_to(Phase::Rfc));
        assert!(!Phase::ImplPlan.can_transition_to(Phase::Rfc));
        assert!(!Phase::ImplPlan.can_transition_to(Phase::UserStories));
    }

    #[test]
    fn cannot_transition_to_self() {
        for phase in Phase::ALL {
            assert!(!phase.can_transition_to(phase), "{phase} should not transition to itself");
        }
    }

    #[test]
    fn only_user_stories_can_reach_impl_plan() {
        // Exhaustively verify only UserStories → ImplPlan is valid
        for phase in Phase::ALL {
            if phase == Phase::UserStories {
                assert!(phase.can_transition_to(Phase::ImplPlan));
            } else {
                assert!(
                    !phase.can_transition_to(Phase::ImplPlan),
                    "{phase} should not reach ImplPlan"
                );
            }
        }
    }

    #[test]
    fn phase_ordering_matches_workflow() {
        assert!(Phase::Discovery < Phase::Rfc);
        assert!(Phase::Rfc < Phase::UserStories);
        assert!(Phase::UserStories < Phase::ImplPlan);
    }

    #[test]
    fn output_artifact_matches_phase() {
        assert_eq!(Phase::Discovery.output_artifact(), "prd");
        assert_eq!(Phase::Rfc.output_artifact(), "rfc");
        assert_eq!(Phase::UserStories.output_artifact(), "user_story");
        assert_eq!(Phase::ImplPlan.output_artifact(), "impl_plan");
    }

    #[test]
    fn terminal_phase_has_no_next() {
        assert!(Phase::ImplPlan.next().is_none());
    }

    #[test]
    fn db_key_roundtrip() {
        for phase in Phase::ALL {
            let key = phase.db_key();
            let parsed = Phase::from_db_key(key).unwrap();
            assert_eq!(parsed, phase);
        }
    }

    #[test]
    fn from_str_roundtrip() {
        for phase in Phase::ALL {
            let key = phase.db_key();
            let parsed: Phase = key.parse().unwrap();
            assert_eq!(parsed, phase);
        }
    }

    #[test]
    fn required_artifacts_empty_for_discovery() {
        assert!(Phase::Discovery.required_artifacts().is_empty());
    }

    #[test]
    fn required_artifacts_chain() {
        assert_eq!(Phase::Rfc.required_artifacts(), &["prd"]);
        assert_eq!(Phase::UserStories.required_artifacts(), &["rfc"]);
        assert_eq!(Phase::ImplPlan.required_artifacts(), &["user_story"]);
    }

    #[test]
    fn output_artifacts_are_distinct() {
        let outputs: Vec<&str> = Phase::ALL.iter().map(|p| p.output_artifact()).collect();
        let unique: std::collections::HashSet<&str> = outputs.iter().copied().collect();
        assert_eq!(unique.len(), 4);
    }

    #[test]
    fn serde_roundtrip() {
        for phase in Phase::ALL {
            let json = serde_json::to_string(&phase).unwrap();
            let parsed: Phase = serde_json::from_str(&json).unwrap();
            assert_eq!(parsed, phase);
        }
    }
}
