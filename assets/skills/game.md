# Games
Fun first: one clear action that feels good within ten seconds, on a phone and with keys. Then depth, then content, and polish through all of it. A grey board that follows the rules is not finished; neither is a pretty one that plays badly.

## Decide
- The verb (jump, match, aim, bluff), the choice that makes it interesting (risk now or safety later), what ends a round, why one plays "just once more". A known game: exact rules first, look up doubtful ones (<aureo:web>), then one twist or an outstanding look.
- A world for it, in a sentence: Snake as a night train that picks up wagons, 2048 as cells that divide, Memory with bird calls, chess on a kitchen table. Everything follows from it: palette of 4 to 6 colours, shapes, sounds, words. No black screen with neon outlines, no emoji as figures.

## Ground
```js
let state='start',acc=0,last=0;const STEP=1/60;            // start, play, pause, over
function frame(t){requestAnimationFrame(frame);
  const dt=Math.min(.1,(t-last)/1000);last=t;
  if(state==='play'){acc+=dt;while(acc>=STEP){update(STEP);acc-=STEP}}
  draw(acc/STEP)}                                           // draws between the last two steps
requestAnimationFrame(frame);
document.addEventListener('visibilitychange',()=>{if(document.hidden&&state==='play')pause()});
```
- Canvas: logical size fixed, times `devicePixelRatio` (at most 2.5), fitted into `100dvh` with room for the controls, again on resize and turning. Board and card games: elements with CSS grid, transform for the way of a piece; easier to press, to read and to animate.
- Rules apart from drawing: `update(state, input)` without the DOM, so that it can be tested with node: wins, draws, full board, illegal moves, 10,000 random games without an error.
- Keep objects in pools and grids for collisions when there are more than a hundred.
- Input: keys (by `e.code`), pointer and gamepad lead to the same actions. `touch-action:none` on the board, `preventDefault` on game keys. Remember a press for 100 ms, allow a jump 80 ms after the edge. Phone controls large, at the bottom, under the thumbs, or better: the whole board is the control (swipe, drag, tap).

## Feel
Each act gets an answer in the same frame, on three channels: movement, picture, sound.
- Squash and stretch 80 to 120 ms, a flash of 2 frames, 6 to 20 particles, a stop of 40 to 80 ms on a heavy hit, a shake that fades (3 to 8 px, can be switched off), numbers that fly to the score, a trail behind quick things.
- Things speed up and slow down; the camera runs a little ahead. Falling faster than rising makes a jump feel right.
- Sound with WebAudio after the first tap: short tones with an envelope and slight changes of pitch each time, rising with a series; a quiet bed of music if it fits; a mute button that is remembered.
- `navigator.vibrate?.(10)` on hits.
```js
let ac;const beep=(f=440,d=.12,type='triangle',to=f,v=.15)=>{if(muted)return;ac??=new AudioContext;const o=ac.createOscillator(),g=ac.createGain(),t=ac.currentTime;
 o.type=type;o.frequency.setValueAtTime(f*(.97+Math.random()*.06),t);o.frequency.exponentialRampToValueAtTime(to,t+d);
 g.gain.setValueAtTime(v,t);g.gain.exponentialRampToValueAtTime(.001,t+d);o.connect(g).connect(ac.destination);o.start();o.stop(t+d)};
```

## Fair and long-lasting
- Hit boxes a little smaller than the picture; dangers announce themselves; luck comes from a shuffled bag; what kills one is always visible beforehand.
- Harder by speed, number or a new element every 20 to 40 seconds, in waves with a breather. The first tries succeed. The player learns by playing: the first level has only one thing to do.
- Reasons to return: levels with stars, a daily puzzle from the date as seed, best list, aims ("three in one jump"), unlocked looks. At least 10 real levels, or an endless mode with growing variety.
- Computer opponents: minimax with alpha-beta for small boards, evaluation plus a few moves ahead for chess-like ones (in a worker), rules with human mistakes elsewhere; three strengths; a short pause for thought.
- Two at one device, undo and hints for puzzles.

## Frame
Start picture that already moves and shows the game; one line on how to play, with the keys and gestures of this device; pause; the end with result, best, what was good, and "Again" in one tap and under a second. Settings: sound, shake, colours that colour-blind people can tell apart (shape as well as colour). Everything kept in localStorage, a round in progress too for slow games.

## Check
Look at start, middle of a round and end (`<aureo:look path="index.html"/>`; a `?demo=play` address that lets a simple bot play for the picture is worth building). Is it clear what is me, what is good, what is bad? Does it look like a world or like boxes? Is the score readable, do controls cover the board on 360 px?
Then in code: win, lose, draw, restart twice, turn the phone, switch the tab, hold two keys, touch only, 5 minutes without slowing down. Balance by numbers: let the bot play 200 rounds and see how long they last. Improve feel and looks once more before you hand it over.
