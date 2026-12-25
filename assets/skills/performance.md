# Performance
Measure first, with real amounts of data, and write the number down. Change one thing, then measure again.
- Pages: largest paint under 2.5 s, no layout shift, answers to a tap under 200 ms. Ship less JavaScript, size and compress pictures, load what is below the first screen later, preload the one font that matters.
- Rendering: avoid reading layout after writing it, animate transform and opacity only, show long lists in windows.
- Servers: look for queries in loops, missing indexes, work that could be done once and cached, and calls that could run side by side.
- Algorithms: a map instead of a search in a loop, streaming instead of loading everything.
- Caches need a key, a limit and a rule for when they become wrong.
Keep a change only when the number improved enough to be worth its complexity.
