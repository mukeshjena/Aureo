# Booking and appointments
Few steps, always clear where one stands, never a dead end. Steps: what, who with (when it matters), when, your details, done. One question per screen on phones; on wide screens a summary beside it that grows with each answer and shows price, length and place. Going back keeps every answer.

## The steps
- **What**: services with length, price and one line on what happens; groups when there are more than six; extras as ticks that add minutes and money.
- **Who with**: people with a photo place, what they are good at, and "whoever is free first" as the default.
- **When**: first the answer most people want: "Next free: today 16:30, tomorrow 9:00, tomorrow 11:15" as buttons. Then a strip of 14 days or a month, each day with a sign for many, few or no free times. Times in groups morning, afternoon, evening. Past days, closed days and taken times look so and cannot be chosen, also not by keyboard. No time free on a day: say it and offer the next day that has one. Name the time zone when people may be elsewhere.
- **Details**: name, phone or e-mail, a note; nothing that is not needed. Right keyboards, autocomplete, errors at the field.
- **Done**: a real confirmation page: day in words ("Friday 12 September, 16:30 to 17:15"), with whom, where with a map link, price and how to pay, what to bring, until when it can be moved free of charge, an .ics file, Move and Cancel.
- **My bookings**: what is coming and what was, Move (the same picker, old time given back), Cancel with one question and Undo.
- **For the place**, when an app is wanted: a day view with a column per person, blocks one can move, walk-ins, breaks and closed days, a list to print.

## Free times come from one function
Inputs: opening hours of that day (several spans, lunch between), breaks, closed days, bookings that are there, length plus time to clean up, step (15 min), earliest notice (2 h), how far ahead (60 days). Work in minutes of a local day; dates as `YYYY-MM-DD` built from year, month and day, never `toISOString()`, which shifts the day.
```js
function free(day,len,person){ // minutes since midnight
  const now=new Date(),soon=day===iso(now)?now.getHours()*60+now.getMinutes()+NOTICE:0,out=[];
  const taken=bookings.filter(b=>b.day===day&&b.person===person).map(b=>[b.at,b.at+b.len+CLEAN]);
  for(const [a,b] of spans(day,person))for(let t=a;t+len<=b;t+=STEP)
    if(t>=soon&&!taken.some(([x,y])=>t<y&&t+len+CLEAN>x))out.push(t);
  return out}
```
Test it in code with: the last slot of the day, a booking that ends exactly when the next begins, today late in the evening, a closed day, 29 February, the day the clock changes.
On a server the same check runs again inside one transaction with a unique rule on person, day and time, so nobody gets the same time twice; on a clash the page says "That time was just taken" and shows the nearest others. Without a server bookings lie in localStorage, and you say plainly that the place does not see them yet.
.ics: `BEGIN:VCALENDAR`, VERSION, PRODID, VEVENT with UID, DTSTAMP, DTSTART and DTEND with TZID or in UTC, SUMMARY, LOCATION, a VALARM; lines end with CRLF; commas and semicolons in texts get a backslash.

## Look
From skill:web-design. The picker is the heart: give it an idea of the place (a barber's day as a strip of tape, a court plan, a ship's cabin plan, a theatre with its seats, a table plan one can tap). Large targets (48 px), the chosen time unmistakable, the button says what it books: "Book Friday 16:30".
Sample bookings fill about half of the times, so that it looks alive.
Look at each step on the phone (`<aureo:look path="index.html"/>`), then book, move and cancel once in your mind through the code, with the keyboard too.
