# Refactoring
- Behaviour stays the same. If tests are missing, first write a few that pin down what it does now.
- Go in small steps that each build and pass. Keep moves and renames apart from changes of logic.
- Remove first: dead code, unused parameters, layers with one caller, comments that repeat the code.
- Join what always changes together, separate what changes for different reasons.
- Names say what something is for. Functions do one thing at one level.
- Replace flags and nested conditions with early returns or separate functions.
- Repeat code twice before sharing it. The wrong shared code is worse than a copy.
- Do not touch public interfaces unless asked. Follow the style of the project.
End with what changed, why it is simpler, and which checks passed.
