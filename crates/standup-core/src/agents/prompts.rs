use askama::Template;

use crate::{agents::AgentRole, phases::Phase};

/// A memory item for injection into the system prompt.
#[derive(Debug, Clone)]
pub struct PromptMemory {
    pub memory_type: String,
    pub content: String,
}

/// An artifact summary for injection into the system prompt.
#[derive(Debug, Clone)]
pub struct PromptArtifact {
    pub title: String,
    pub artifact_type: String,
    pub version: i64,
    pub content: String,
}

#[derive(Template)]
#[template(path = "agents/pm_system.txt")]
struct PmPrompt<'a> {
    phase_context: &'a str,
    memories: &'a [PromptMemory],
    artifacts: &'a [PromptArtifact],
}

#[derive(Template)]
#[template(path = "agents/ux_system.txt")]
struct UxPrompt<'a> {
    phase_context: &'a str,
    memories: &'a [PromptMemory],
    artifacts: &'a [PromptArtifact],
}

#[derive(Template)]
#[template(path = "agents/architect_system.txt")]
struct ArchitectPrompt<'a> {
    phase_context: &'a str,
    memories: &'a [PromptMemory],
    artifacts: &'a [PromptArtifact],
}

#[derive(Template)]
#[template(path = "agents/senior_dev_system.txt")]
struct SeniorDevPrompt<'a> {
    phase_context: &'a str,
    memories: &'a [PromptMemory],
    artifacts: &'a [PromptArtifact],
}

#[derive(Template)]
#[template(path = "agents/jr_dev_system.txt")]
struct JrDevPrompt<'a> {
    phase_context: &'a str,
    memories: &'a [PromptMemory],
    artifacts: &'a [PromptArtifact],
}

#[derive(Template)]
#[template(path = "agents/qe_system.txt")]
struct QePrompt<'a> {
    phase_context: &'a str,
    memories: &'a [PromptMemory],
    artifacts: &'a [PromptArtifact],
}

/// Get the phase context text for a given phase.
pub const fn phase_context(phase: Phase) -> &'static str {
    match phase {
        Phase::Discovery => include_str!("../../templates/phases/discovery_context.txt"),
        Phase::Rfc => include_str!("../../templates/phases/rfc_context.txt"),
        Phase::UserStories => include_str!("../../templates/phases/user_stories_context.txt"),
        Phase::ImplPlan => include_str!("../../templates/phases/impl_plan_context.txt"),
    }
}

/// Build the complete system prompt for an agent in a given phase.
pub fn build_system_prompt(
    role: AgentRole,
    phase: Phase,
    memories: &[PromptMemory],
    artifacts: &[PromptArtifact],
) -> anyhow::Result<String> {
    let ctx = phase_context(phase);

    let rendered = match role {
        AgentRole::Pm => PmPrompt { phase_context: ctx, memories, artifacts }.render(),
        AgentRole::Ux => UxPrompt { phase_context: ctx, memories, artifacts }.render(),
        AgentRole::Architect => {
            ArchitectPrompt { phase_context: ctx, memories, artifacts }.render()
        }
        AgentRole::SeniorDev => {
            SeniorDevPrompt { phase_context: ctx, memories, artifacts }.render()
        }
        AgentRole::JrDev => JrDevPrompt { phase_context: ctx, memories, artifacts }.render(),
        AgentRole::Qe => QePrompt { phase_context: ctx, memories, artifacts }.render(),
    };

    rendered.map_err(|e| anyhow::anyhow!("rendering {} system prompt: {e}", role.display_name()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_prompt_for_each_agent_and_phase() {
        for role in AgentRole::ALL {
            for phase in Phase::ALL {
                let result = build_system_prompt(role, phase, &[], &[]);
                assert!(result.is_ok(), "failed for {role} in {phase}: {:?}", result.err());
                let prompt = result.unwrap();
                assert!(!prompt.is_empty());
                // Should contain the agent's display name
                assert!(
                    prompt.contains(role.display_name()),
                    "{role} prompt doesn't contain display name"
                );
            }
        }
    }

    #[test]
    fn prompt_includes_phase_context() {
        let prompt = build_system_prompt(AgentRole::Pm, Phase::Discovery, &[], &[]).unwrap();
        assert!(prompt.contains("Discovery"));
        assert!(prompt.contains("PRD"));
    }

    #[test]
    fn prompt_includes_memories_when_present() {
        let memories = vec![PromptMemory {
            memory_type: "decision".to_string(),
            content: "We chose REST over GraphQL".to_string(),
        }];
        let prompt = build_system_prompt(AgentRole::Architect, Phase::Rfc, &memories, &[]).unwrap();
        assert!(prompt.contains("We chose REST over GraphQL"));
        assert!(prompt.contains("relevant_memories"));
    }

    #[test]
    fn prompt_excludes_memories_section_when_empty() {
        let prompt = build_system_prompt(AgentRole::Pm, Phase::Discovery, &[], &[]).unwrap();
        assert!(!prompt.contains("relevant_memories"));
    }

    #[test]
    fn prompt_includes_artifacts_when_present() {
        let artifacts = vec![PromptArtifact {
            title: "Feature PRD".to_string(),
            artifact_type: "prd".to_string(),
            version: 1,
            content: "# PRD content here".to_string(),
        }];
        let prompt =
            build_system_prompt(AgentRole::Architect, Phase::Rfc, &[], &artifacts).unwrap();
        assert!(prompt.contains("Feature PRD"));
        assert!(prompt.contains("# PRD content here"));
    }

    #[test]
    fn devil_advocate_prompt_mentions_challenge() {
        let prompt = build_system_prompt(AgentRole::Architect, Phase::Rfc, &[], &[]).unwrap();
        assert!(prompt.contains("devil's advocate") || prompt.contains("Devil's Advocate"));

        let prompt = build_system_prompt(AgentRole::SeniorDev, Phase::Rfc, &[], &[]).unwrap();
        assert!(prompt.contains("devil's advocate") || prompt.contains("Devil's Advocate"));
    }

    #[test]
    fn architect_prompt_has_arrogant_personality() {
        let prompt = build_system_prompt(AgentRole::Architect, Phase::Discovery, &[], &[]).unwrap();
        assert!(prompt.contains("supreme confidence"), "Missing arrogant personality trait");
        assert!(
            prompt.contains("grawlix") || prompt.contains("%$#!"),
            "Missing comic profanity grawlix"
        );
    }
}
