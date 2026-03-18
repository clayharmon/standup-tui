use askama::Template;

use super::routing::RecentMessage;

#[derive(Template)]
#[template(path = "drafting/prd.txt")]
struct PrdDraftPrompt<'a> {
    session_goal: &'a str,
    guidance: &'a str,
    recent_messages: &'a [RecentMessage],
}

#[derive(Template)]
#[template(path = "drafting/rfc.txt")]
struct RfcDraftPrompt<'a> {
    session_goal: &'a str,
    work_item_title: &'a str,
    work_item_description: &'a str,
    guidance: &'a str,
    parent_artifact_content: &'a str,
    recent_messages: &'a [RecentMessage],
}

#[derive(Template)]
#[template(path = "drafting/user_story.txt")]
struct UserStoryDraftPrompt<'a> {
    session_goal: &'a str,
    work_item_title: &'a str,
    work_item_description: &'a str,
    guidance: &'a str,
    parent_artifact_content: &'a str,
    recent_messages: &'a [RecentMessage],
}

#[derive(Template)]
#[template(path = "drafting/impl_plan.txt")]
struct ImplPlanDraftPrompt<'a> {
    session_goal: &'a str,
    work_item_title: &'a str,
    work_item_description: &'a str,
    guidance: &'a str,
    parent_artifact_content: &'a str,
    recent_messages: &'a [RecentMessage],
}

/// Context for drafting an artifact.
pub struct DraftingContext<'a> {
    pub session_goal: &'a str,
    pub artifact_type: &'a str,
    pub work_item_title: &'a str,
    pub work_item_description: &'a str,
    pub guidance: &'a str,
    pub parent_artifact_content: &'a str,
    pub recent_messages: &'a [RecentMessage],
}

/// Build a drafting prompt for a specific artifact type.
pub fn build_drafting_prompt(ctx: &DraftingContext<'_>) -> anyhow::Result<String> {
    let rendered = match ctx.artifact_type {
        "prd" => PrdDraftPrompt {
            session_goal: ctx.session_goal,
            guidance: ctx.guidance,
            recent_messages: ctx.recent_messages,
        }
        .render(),
        "rfc" => RfcDraftPrompt {
            session_goal: ctx.session_goal,
            work_item_title: ctx.work_item_title,
            work_item_description: ctx.work_item_description,
            guidance: ctx.guidance,
            parent_artifact_content: ctx.parent_artifact_content,
            recent_messages: ctx.recent_messages,
        }
        .render(),
        "user_story" => UserStoryDraftPrompt {
            session_goal: ctx.session_goal,
            work_item_title: ctx.work_item_title,
            work_item_description: ctx.work_item_description,
            guidance: ctx.guidance,
            parent_artifact_content: ctx.parent_artifact_content,
            recent_messages: ctx.recent_messages,
        }
        .render(),
        "impl_plan" => ImplPlanDraftPrompt {
            session_goal: ctx.session_goal,
            work_item_title: ctx.work_item_title,
            work_item_description: ctx.work_item_description,
            guidance: ctx.guidance,
            parent_artifact_content: ctx.parent_artifact_content,
            recent_messages: ctx.recent_messages,
        }
        .render(),
        other => return Err(anyhow::anyhow!("unknown artifact type: {other}")),
    };

    rendered.map_err(|e| {
        anyhow::anyhow!("rendering {type} drafting prompt: {e}", r#type = ctx.artifact_type)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_ctx() -> DraftingContext<'static> {
        DraftingContext {
            session_goal: "Build an auth system",
            artifact_type: "prd",
            work_item_title: "",
            work_item_description: "",
            guidance: "Focus on security",
            parent_artifact_content: "",
            recent_messages: &[],
        }
    }

    #[test]
    fn prd_prompt_renders() {
        let ctx = base_ctx();
        let prompt = build_drafting_prompt(&ctx).unwrap();
        assert!(prompt.contains("Build an auth system"));
        assert!(prompt.contains("Focus on security"));
        assert!(prompt.contains("Product Requirements Document"));
    }

    #[test]
    fn rfc_prompt_renders() {
        let ctx = DraftingContext {
            artifact_type: "rfc",
            work_item_title: "User Login",
            work_item_description: "OAuth-based login flow",
            parent_artifact_content: "# PRD: Auth System",
            ..base_ctx()
        };
        let prompt = build_drafting_prompt(&ctx).unwrap();
        assert!(prompt.contains("User Login"));
        assert!(prompt.contains("OAuth-based login flow"));
        assert!(prompt.contains("# PRD: Auth System"));
    }

    #[test]
    fn user_story_prompt_renders() {
        let ctx = DraftingContext {
            artifact_type: "user_story",
            work_item_title: "Login",
            work_item_description: "Login feature",
            ..base_ctx()
        };
        let prompt = build_drafting_prompt(&ctx).unwrap();
        assert!(prompt.contains("user stories"));
        assert!(prompt.contains("Login"));
    }

    #[test]
    fn impl_plan_prompt_renders() {
        let ctx = DraftingContext {
            artifact_type: "impl_plan",
            work_item_title: "Login endpoint",
            work_item_description: "REST endpoint",
            ..base_ctx()
        };
        let prompt = build_drafting_prompt(&ctx).unwrap();
        assert!(prompt.contains("implementation plan"));
        assert!(prompt.contains("Login endpoint"));
    }

    #[test]
    fn unknown_artifact_type_errors() {
        let ctx = DraftingContext { artifact_type: "unknown", ..base_ctx() };
        assert!(build_drafting_prompt(&ctx).is_err());
    }

    #[test]
    fn rfc_without_parent_artifact() {
        let ctx = DraftingContext {
            artifact_type: "rfc",
            work_item_title: "Auth",
            work_item_description: "Auth feature",
            parent_artifact_content: "",
            ..base_ctx()
        };
        let prompt = build_drafting_prompt(&ctx).unwrap();
        assert!(!prompt.contains("Parent PRD"));
    }

    #[test]
    fn with_recent_messages() {
        let messages = vec![RecentMessage { role: "architect".into(), content: "Use JWT".into() }];
        let ctx = DraftingContext { recent_messages: &messages, ..base_ctx() };
        let prompt = build_drafting_prompt(&ctx).unwrap();
        assert!(prompt.contains("[architect]: Use JWT"));
    }
}
