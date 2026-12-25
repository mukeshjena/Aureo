# Debugging
1. Reproduce it with one command or a few exact steps. If you cannot, collect what is needed to do so.
2. Read the whole error, the first one before the later ones, and open the line it names.
3. Say what you expected and what happened instead.
4. Make a list of possible causes and check the cheapest that rules out the most. Halve the search: comment out, log at the middle, use git bisect.
5. Change one thing at a time. Undo what did not help.
6. Fix the cause where it arises, not the place where it shows. If a value is wrong, find who made it wrong.
7. Look for the same mistake elsewhere.
8. Add a test that failed before and passes now. Remove the logging.
Report: the cause in one sentence, the fix, how it was checked.
