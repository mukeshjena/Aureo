//! System prompt assembly from settings, memory and the chat's summary.

use crate::domain::Chat;
use crate::services::summarizer::system_prompt;
use crate::state::session::KEY_NAME;
use crate::state::Ctx;
use crate::storage::repos::settings;

/// Setting keys.
pub const KEY_MEMORY_ENABLED: &str = "memory.enabled";
pub const KEY_GLOBAL_INSTRUCTIONS: &str = "instructions.global";
/// Whether replies end with messages to send next.
pub const KEY_NEXT: &str = "chat.next";

/// Tells the model how to ask in chat. Kept short, as it goes with every request.
pub const ASK_HINT: &str =
    "If only the user can decide something that changes your answer, you may end \
your reply with this block, which the app shows as buttons: 2 to 5 options, your recommendation \
first, none for an open question, multi=\"yes\" to pick several.\n<aureo:ask question=\"...\" \
multi=\"no\">\n- Title: short explanation\n</aureo:ask>";

/// Approximate characters per token used to turn the memory token cap into characters.
const MEMORY_CHARS_PER_TOKEN: usize = 4;

impl Ctx {
    /// Whether memory facts are used and collected.
    pub fn memory_enabled(&self) -> bool {
        settings::get_bool(&self.db, &self.owner_id, KEY_MEMORY_ENABLED, true)
    }

    /// Whether the next messages are suggested, in chats and in coding.
    pub fn suggests_next(&self) -> bool {
        settings::get_bool(&self.db, &self.owner_id, KEY_NEXT, true)
    }

    /// Global custom instructions text.
    pub fn global_instructions(&self) -> String {
        settings::get(&self.db, &self.owner_id, KEY_GLOBAL_INSTRUCTIONS)
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    /// The global instructions, led by the user's profile name so replies can use it.
    pub fn personal_instructions(&self) -> String {
        let name = settings::get(&self.db, &self.owner_id, KEY_NAME)
            .ok()
            .flatten()
            .unwrap_or_default();
        with_name(&name, &self.global_instructions())
    }

    /// System prompt for a request in `chat` that says `about`.
    pub fn system_for(&self, chat: Option<&Chat>, about: &str) -> Option<String> {
        let cap = self.cfg.limits.memory_cap_tokens as usize * MEMORY_CHARS_PER_TOKEN;
        system_prompt(
            &self.personal_instructions(),
            chat.and_then(|c| c.instructions.as_deref()),
            &crate::memory::facts_for(self, about, cap),
            chat.and_then(|c| c.summary.as_deref()),
            cap,
        )
    }
}

/// Puts a line about who is asking before the instructions; nothing without a name.
fn with_name(name: &str, instructions: &str) -> String {
    // One line only, so a name cannot smuggle in further instructions.
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return instructions.to_string();
    }
    format!("The user's name is {name}. When they greet you, greet \
them back with their first name. Start every other answer with the answer itself, without a greeting.\n\n{instructions}")
}

#[cfg(test)]
mod tests {
    use super::with_name;

    #[test]
    fn the_name_leads_the_instructions() {
        assert!(with_name(" Asha  Rao ", "Be brief.").starts_with("The user's name is Asha Rao."));
        assert!(with_name("Asha", "Be brief.").ends_with("Be brief."));
        assert_eq!(with_name("  ", "Be brief."), "Be brief.");
    }
}
