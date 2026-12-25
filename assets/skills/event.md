# Event, wedding, festival or conference
A good event page is the first minute of the event. What, when, where and how to come stand in the first screen, with the date in words, the year and the town; the mood does the rest.

## The idea
Take it from the event itself: a wedding by the sea from tide times or a ship's ticket, a jazz night from a set list, a marathon from the height profile of the route that runs through the whole page, a design conference from its programme grid that is itself the poster, a birthday from the year of birth. Think of a printed poster or invitation: name or date may be as large as the screen. Colour is bold for a festival, calm for a funeral, personal for a wedding. No gold script on white with two rings, no dark stage with purple light, no flip clock.

## Parts
- **First screen**: name, day and time, place, one sentence that gives the reason to come, the main action: tickets, answer the invitation, or keep the date.
- **What awaits me**: the day told in hours, not adjectives.
- **Programme** as real data: time, end, room, title, people, kind. Wide: a table with a column per room and blocks as long as they last. Phone: a list by hour with a room filter and a line at "now" on the day itself. A star marks one's own plan, kept in localStorage; two at the same time are pointed out; "My day" can go into the calendar.
- **People**: speakers, artists or hosts with photo, name, role and what they will really do there; each opens to more and to their programme items. Sizes differ by weight, no wall of equal circles.
- **Place**: address, map link, a drawn sketch of the way from the station, last train, parking, steps and lift, hotels with distance and price, what to wear and to bring, what happens in rain.
- **Tickets**: kinds with what is included, until when the price holds, how many are left only when that is true, amount, names, total, a summary, then "payment must be connected". A ticket page with name, number and code that looks like a ticket and prints well.
- **Questions**: children, food, pictures, refund, letting someone else go.
- A quiet countdown only when it helps; on the day it says "Today, doors at 18:00", afterwards "Thank you" with pictures.

## Answering an invitation
Name, coming or not (two large choices), how many with their names, food for each, song or message, until when. "Not coming" asks nothing further and is kind. The answer greets by name, repeats all, can be changed later, and offers the calendar file. For the hosts a page with the list, sums by food and CSV export. Without a server say in your last message where answers must be sent; `mailto:` with the finished text is a working way until then.
Several events in one wedding (ceremony, dinner, brunch): each person sees and answers those they are invited to.

```js
const z=n=>String(n).padStart(2,'0'),utc=d=>d.toISOString().replace(/[-:]|\.\d+/g,'');
const t=s=>s.replace(/[\\;,]/g,'\\$&').replace(/\n/g,'\\n');
const ics=e=>['BEGIN:VCALENDAR','VERSION:2.0','PRODID:-//event//EN','BEGIN:VEVENT','UID:'+e.id+'@event','DTSTAMP:'+utc(new Date),
'DTSTART:'+utc(e.from),'DTEND:'+utc(e.to),'SUMMARY:'+t(e.name),'LOCATION:'+t(e.place),'END:VEVENT','END:VCALENDAR'].join('\r\n');
```
Offer "Google Calendar" as a link beside the file. Write times with their zone (`2027-06-12T15:00+02:00`) and show the zone when guests come from elsewhere.

Words: warm and exact. "Dinner at seven, dancing until the last guest" beats "Join us for an unforgettable celebration". Do not invent famous guests, sponsors or numbers of visitors.
JSON-LD of type Event with place, times, offers and status; og:image made like the poster, because the link is sent in chats.

Look at it wide and on the phone (`<aureo:look path="index.html"/>`): would someone keep a picture of the first screen? Can a guest in a taxi find time and address in three seconds? Make the weakest part better and look again. See skill:web-design for the way of working.
