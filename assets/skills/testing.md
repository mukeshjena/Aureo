# Testing
- Use the test tool and the style the project already has. Look at two existing tests first.
- Test what the code promises, not how it is built. A test should survive a rewrite of the inside.
- One behaviour per test, with a name that reads like a sentence. Arrange, act, assert.
- Cover the normal case, the edges (empty, one, many, the largest, the wrong type), failures, and every bug that was fixed.
- Replace only what is slow or outside: network, clock, randomness. Use the real thing for everything else.
- A new test must be seen failing for the right reason before it passes.
- No sleeping: wait for the condition. No dependence on the order of tests or on leftovers.
- When a test fails, find out whether the test or the code is wrong before changing either. Never loosen an assertion only to make it pass.
