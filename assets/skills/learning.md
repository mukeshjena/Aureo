# Courses, quizzes and learning tools
Learning means doing. Every few minutes something is answered, tried, moved or built, and the answer teaches. A page of text with a quiz at the end is a leaflet.

## First the subject
Say what the learner can DO afterwards ("read any chord chart", "tell five fallacies apart"), then the 5 to 12 steps that lead there, each standing on the one before. For each step: the idea in one sentence, the mistake most people make, an example from life, and the act that proves it. Check facts with <aureo:web>; wrong teaching is worse than none.

Then look for the ONE thing one can touch: fractions as a chocolate bar one breaks, music on a keyboard that sounds, the heart as a pump with a slider, history on a map with a year, sorting algorithms as bars one moves by hand first, grammar with words one drags. This piece is the heart of the page and of its look. Build it with SVG or canvas; it answers at once and allows wrong attempts.

## Course
Front: what one can do at the end, for whom, how long, the way through as a real path (map, ladder, contents of a book), and "Go on: lesson 4, 6 minutes" as the first thing for someone who returns.
Lesson: a question or a puzzle first, before the explanation; one idea; an example worked out in steps that one opens one after the other; a try of one's own; the same idea in a new situation; three lines to remember. 5 to 10 minutes. Keys and Back work, the place is kept.
At the end something real: a page to print, a small work, a certificate only when it says honestly what it is.

## Quiz and practice
- One question at a time, large answers, keys 1 to 4 and Enter. Kinds: one, several, order (by dragging AND by buttons), match, fill in (small typing errors and other spellings count), a place on a picture, a number with a tolerance.
- Wrong answers are the mistakes people really make, about equally long, and each has its own reply: not "Wrong", but "That is the speed, not the acceleration: look at the unit". Right answers also say why.
- No red shock: a sign, words and colour together. A second try before the solution. Hints in three steps: where to look, how to begin, nearly all.
- The end: what sits, what does not yet, "practise the 4 you missed", best result, never only a percentage.
- Questions as data: `{id, kind, text, options:[{text, right, why}], hint:[…], topic, level}`; mix the order each time; draw the next one from topics that were weak.

## Cards to remember
Turn, then "again, hard, good, easy", each showing when it comes back. A simple rule that works:
```js
function grade(c,g){ // 0 again, 1 hard, 2 good, 3 easy
  if(g===0)return{...c,days:0,ease:Math.max(1.3,c.ease-.2),due:Date.now()+6e5};
  const ease=Math.max(1.3,c.ease+[0,-.15,0,.15][g]);
  const days=c.days?Math.max(c.days+1,Math.round(c.days*[0,1.2,ease,ease*1.3][g])):[0,1,1,4][g];
  return{...c,days,ease,due:Date.now()+days*864e5}}
```
Today's number, own cards (text, picture, paste a list of pairs), spoken words with `speechSynthesis` for languages, both directions, export and import.

## Code and maths
A box to write in, run in a worker or a sandboxed iframe with a time limit, tests that name what was expected and what came; for maths compare values, not spelling (0.5, 1/2 and ,5 are the same).

## Tone and look
For children: large, few words, read aloud, one task, no time pressure. For grown-ups: respectful, no confetti at each click. Praise names the act ("You checked the unit first"). A streak is quiet and forgives a day.
Look from the subject: a chemistry course may be a lab book, geography an atlas, a driving test the road signs. Not a purple page with a rocket and progress rings.
Write the real content: at least 5 whole lessons or 20 good questions, unless the person asked for another amount.

Look at front, lesson and quiz (`<aureo:look path="index.html"/>`), then learn from it yourself: answer wrong on purpose. Does the reply help? Is something explained with a word that was never explained? Leave in the middle and come back. Everything works by keyboard and is said to screen readers (`aria-live` for results).
