# Commits and pull requests
- One commit holds one change that builds and passes. Separate formatting and moves from changes of behaviour.
- Subject: imperative, under 60 characters, no full stop: "Fix total when the cart is empty". Follow the project's own pattern when it has one; look at git log first.
- Body, when needed: why it was necessary, what was decided against, what to watch for. The diff shows the what.
- Look at git diff --staged before committing. No keys, no debugging output, no unrelated files.
- Pull request: what changes for the user, how it was tested, pictures for visual changes, open questions.
- Commit, push and open pull requests only when the person asked for it. Never rewrite history others already have.
