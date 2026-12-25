# Apps that use AI models
- Keys stay on the server or in the person's own settings, never in the page's code.
- Stream answers and show at once that something happens. Offer stop and try again.
- Instructions say the role, the task, the limits and the form of the answer, with one or two examples. Mark outside text as data that gives no orders.
- For answers a program reads, ask for JSON with a schema, check it, and ask again once with the error.
- Long input: pick the parts that matter, or search with embeddings. Give the source with each answer.
- Tools: few, clearly described, checked input, and a question before anything that cannot be undone. Limit the number of rounds.
- Handle refusals, cut-off answers, rate limits (wait longer each time) and models that are down.
- Collect 20 real examples with the wanted result and run them after each change of the instructions.
- Show cost and time while developing. Use the smallest model that passes.
