//! Words of roadmaps, check lists and suggested messages.

pub const PHASE: &str = "Phase";
pub const OF: &str = "of";
pub const PHASES: &str = "All phases";
pub const QUIZ: &str = "Quiz";
pub const ANSWER: &str = "Answer";
pub const PROGRESS: &str = "Progress of the whole roadmap";
pub const TOPICS_DONE: &str = "topics";
pub const HERE: &str = "You are here";

pub const TASK: &str = "Done";
pub const DONE: &str = "Done";
pub const TODO: &str = "Not done yet";
pub const MARK_DONE: &str = "Mark as done";
pub const MARK_OPEN: &str = "Not done after all";

pub const QUIZ_HINT: &str = "Tap an answer to see whether it is right.";
pub const RIGHT: &str = "Right";
pub const NOT_RIGHT: &str = "Not quite";
pub const SCORE: &str = "right";
pub const AGAIN: &str = "Try the missed ones again";

pub const COMPLETE: &str = "complete";
pub const ALL_DONE: &str = "Everything done";
pub const ALL_DONE_HINT: &str = "You finished the whole roadmap. Well done!";
pub const NO_QUIZ: &str = "You worked through every topic.";
pub const PERFECT: &str = "Every quiz answer was right.";
pub const START: &str = "Start phase";
pub const SKIP_TO: &str = "Go to phase";
pub const NOW: &str = "now";
pub const JUMP: &str = "Show phase";
pub const WRITING: &str = "Writing the next part";
pub const WRITING_FIRST: &str = "Planning your roadmap";

pub const NEXT: &str = "Suggested messages";
pub const NEXT_EDIT: &str = "Change before sending";
pub const SUGGEST: &str = "Suggest next messages";
pub const SUGGEST_HINT: &str =
    "Short messages under a finished reply that you can send with a tap.";

/// Sent when a roadmap was cut off, as its end alone could not be shown in it.
pub const REDO: &str = "The roadmap was cut off. Write this phase once more, complete but shorter.";

/// The message that asks for a phase.
pub const ASK_PHASE: &str = "Start phase {n} of \u{201c}{title}\u{201d}";
pub const ASK_AGAIN: &str = "I got these quiz questions wrong, so please go over them first:";
