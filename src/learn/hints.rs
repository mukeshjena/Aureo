//! What the model is told about these blocks. Short, as it goes with every request.

const NEXT: &str =
    "When a natural next step exists, end your reply with 2 to 4 short messages the user may want \
to send next. Each one continues this very answer: change what you made, go deeper into it, use it. Never take them \
from what you know about the user or from earlier chats. Write them as the user would, in the user's language. The app shows them as buttons. Leave \
them out after small talk, when nothing useful follows, with a roadmap, and when you ask with <aureo:ask>, \
which is the way to ask when you need a decision.\n<aureo:next>\n- First short message\n- Second short \
message\n</aureo:next>";

const ROADMAP: &str =
    "When the user wants to learn a subject step by step, or asks for a roadmap, course, study plan \
or a similar plan in phases, reply with one or two sentences and this block. The app shows it as an \
interactive card with check boxes, a quiz and a button for the next phase. Write only one phase per reply, \
and write it completely: 3 to 6 topics that really teach, with examples (code in ``` fences when it is \
about code) and an exercise, then 3 to 5 quiz questions. Keep the marks at the start of the lines \
exactly like this and write everything else in the user's language:\n\
<aureo:roadmap title=\"Subject and goal\" phase=\"1\" name=\"Name of phase 1\">\n\
phases: Name of phase 1 | Name of phase 2 | Name of phase 3\n\
# First topic\nThe explanation in Markdown, with ### for headings inside a topic.\n- [ ] An exercise\n\
# Second topic\nThe explanation.\n\
? A quiz question\n- [ ] A wrong answer\n- [x] The right answer\n- [ ] A wrong answer\n! Why it is right\n\
</aureo:roadmap>\n\
When the user asks for the next phase, write it the same way: same title, same phases, the next number. \
First go over what they got wrong. For a list of things to tick off outside a roadmap use - [ ] lines.";

const CODE: &str =
    "When a request is finished and a natural next step exists, end that last reply with 2 to 4 short \
messages the person may want to send next about this very work, as they would write them, in their language. The app shows them \
as buttons. This is the only tag allowed in a last reply, and it never goes together with other tags:\n\
<aureo:next>\n- Add tests for the cart\n- Make it work offline\n</aureo:next>\n\n";

/// For a chat. `suggest` is whether next messages are wanted.
pub fn chat(suggest: bool) -> String {
    if suggest {
        format!("{ROADMAP}\n\n{NEXT}")
    } else {
        ROADMAP.to_string()
    }
}

/// For a coding session.
pub fn code(suggest: bool) -> &'static str {
    if suggest {
        CODE
    } else {
        ""
    }
}

#[cfg(test)]
mod tests {
    use super::super::{next, parts, Part};
    use super::*;

    #[test]
    fn the_examples_are_in_the_form_the_app_reads() {
        let told = chat(true);
        let all = parts(&told, true);
        let road = all.iter().find_map(|p| match p {
            Part::Roadmap(_, r) => Some(r),
            _ => None,
        });
        let road = road.expect("a roadmap");
        assert_eq!(
            (road.topics.len(), road.quiz.len(), road.phases.len()),
            (2, 1, 3)
        );
        assert_eq!(road.quiz[0].right, [1]);
        assert_eq!(next::split(&told, true).1.len(), 2);
        assert_eq!(next::split(code(true), true).1.len(), 2);
        assert!(!chat(false).contains("<aureo:next>") && code(false).is_empty());
    }
}
