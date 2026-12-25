# Documentation
Read the code, the settings and the tests first; document what is there, not what should be. Then decide who reads it: somebody who wants to use it, to change it, or to run it. Each gets a place of their own.

## README, in this order
What it is in one sentence, a picture or a short example with its output, what it needs, how to install, how to run, the most common uses with commands, settings in a table (name, meaning, usual value), how it is built (folders and the way of a request, with a small drawing), how to develop and test, common problems with their answer, licence.

## Larger projects: a folder docs/
- **Start**: from nothing to a first result in ten minutes, each step with what you should see.
- **How to**: one page for each task ("Add a payment provider"), steps in order.
- **Reference**: every command, setting, endpoint: purpose, parameters with types and usual values, result, errors, one example.
- **Why**: how the parts fit together, with a drawing (Mermaid in Markdown), and decisions that would be hard to guess, each with the situation, the choice and what follows from it.

## Rules
- Every command was tried in a fresh folder. Every example runs, and its output is the real one.
- Write for someone who arrives for the first time: short sentences, the usual word, no "simply" or "just". Explain a term where it first stands.
- Say why where the code cannot. Comments explain reasons, limits and surprises, not what the line does.
- Cover it completely: every public setting and command is there. Look for forgotten ones by searching the code for environment variables, routes and options.
- Headings are what people search for. Link from page to page. Remove what is no longer true.
- As a PDF or a manual for customers: skill documents, with pictures of each screen, numbered steps and a chapter on problems.

At the end follow your own instructions from the top, as a stranger would, and repair each place where you had to know something. Look at the pictures and drawings: <aureo:look path="docs/overview.png"/>
