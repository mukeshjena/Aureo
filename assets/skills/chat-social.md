# Chat, feed and social screens
People use the best of these for hours a day, so they notice each wrong pixel and each jump. The feeling is made of details: build all of them.

## Chat
**Talks**: picture, name, last line (with "You:" or the sender in groups), time as people say it (14:05, Yesterday, Mon, 3 Sep), unread count, muted, pinned on top, a draft in another colour. Search over names and messages. Swipe or menu: pin, mute, archive, with Undo.
**One talk**
- Bubbles as wide as their words, at most 75% (560 px on wide screens). Messages of one person within 5 minutes stand 2 px apart with joined corners, else 12 px; the time stands inside at the end of the last line, not below every bubble. Days as dividers that stick while scrolling.
- States: at once on the screen, then sent, delivered, read; failed in red with "Try again". Same order after a reload.
- Reply with a quote that jumps to the original, reactions, change, delete, copy, forward: by long press or a menu on hover. Pictures in the right proportion before they load, a viewer, voice messages with a wave, files with size, links as addresses that open safely. Emoji alone are large, without a bubble.
- The box grows to 6 lines, keeps a draft per talk, takes pasted and dropped pictures. On a computer Enter sends and Shift+Enter breaks; on a phone Enter breaks and the button sends. Do not send while an input method is composing (`e.isComposing`).
- Scrolling: open at the first unread with a line "3 new". Stay at the end only when one was there; else a round button with a count. Loading older messages must not move what one reads: keep `scrollHeight - scrollTop` and set it again.
- "Is typing", who is online, an empty talk with a first step, very long words (`overflow-wrap:anywhere`), right-to-left names (`dir="auto"`).
```css
.talk{height:100dvh;display:grid;grid-template-rows:auto 1fr auto}
.list{overflow-y:auto;overscroll-behavior:contain;display:flex;flex-direction:column}
.list::before{content:"";margin-top:auto} /* few messages stand at the bottom */
```
On phones list and talk are two screens, and Back works; with the keyboard open the last message stays visible (`interactive-widget=resizes-content` in the viewport tag, and `visualViewport` as a fallback). On wide screens two or three columns.
A chat with an AI: words appear as they come, Stop, again, copy, code in blocks with a copy button, the view stays quiet when the reader scrolls up.

## Feed
- Posts divided by a line or by space, no heavy cards. Picture, name, time, text at reading size, cut after 6 lines with "More", media with fixed proportion (1 to 4 pictures each with their own layout), a row of actions with counts that change at once, move a little, and go back when it fails. 1,204 is shown as 1.2K.
- New posts do not push the page: "5 new posts" on top. Load on with a sentinel and a button as a fallback; coming back lands on the same post.
- Writing: grows, a counter only near the limit, pictures with preview and alt text, who can see it, a draft that stays, sending switched off while empty.
- Comments nested one level, the rest behind "3 replies". Report, mute and block exist and work.
- Stories, polls, saved posts, search with people, topics and posts: only when complete.
**Profile**: cover, picture, name, one line, numbers that open lists, follow that changes at once, tabs that keep their place. **Notifications**: grouped ("Mara and 4 others"), by day, unread marked, each leads to the thing itself.

## Life in it
8 to 12 people with different ways of writing: one only short lines, one with typing errors, one with long thoughts, one in two languages. Talks have a story one could follow. Drawn portraits or photos (`photos/smiling-older-man-portrait.jpg`), never grey circles only. Without a server let answers come from a small script after a believable delay with "is typing", and say so. Save everything in localStorage.
With a server: WebSocket or server-sent events, an own id per message against doubles, joining again with the last id, rights checked on the server.
Text of people is always escaped before it becomes HTML; links get `rel="noopener nofollow"`; only http and https are opened.

Own look instead of a copy: decide what kind of talk this is for (a family, a ward, a guild of players) and let shape, colour and words come from there.
Look at list, talk and feed on the phone and wide, light and dark (`<aureo:look path="index.html"/>`), then test through the code: 1 message, 2,000 messages, 5 sent quickly, a failed one, a 3,000-letter word, a talk opened from its address.
