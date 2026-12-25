# Restaurant, cafe or shop in town
People stand on the street with a phone and ask: what is there, what does it cost, is it open now, where is it, can I get a table. All of that within two swipes. The rest of the page makes them want to come.

## What this place has that no other has
Find it before designing: the oven, the view, the grandmother's dish, the street, the hour when it is best, the one thing it never sells. It gives the headline ("The bread is out at six.") and the idea of the design: a bakery whose page changes through the day with what is just out of the oven, a noodle shop with a paper ticket order, a wine bar with its shelf as the list, a barber with the chairs and who is free, a florist by what blooms this week. No beige page with a script font and three cards.

## Parts
- **First screen**: the best dish or the room, photographed close and warm, name, one true sentence, today's state ("Open until 22:30", "Kitchen closes in 40 minutes", "Closed, opens tomorrow at 8") worked out from the hours in the script and refreshed each minute, "Reserve a table" and "See the menu".
- **Menu as real text**, never a picture or PDF: by course, tabs or a sticky row of chips on phones; name, a line on what is in it in words that make hungry (how it is cooked, where it comes from), price in one style with aligned figures, marks for vegetarian, vegan, spicy and allergens with a legend and a filter that works. 20 to 40 dishes that belong together, dish of the day by weekday, drinks. 3 to 5 signature dishes with photos.
- **Reservation**: people, day (from today on, closed days shown as closed), then free times made from the opening hours, last seating 90 minutes before the end, larger groups by phone. Name, phone, a wish. The answer repeats everything in words, offers an .ics file, and says honestly that the place still confirms when no server is behind it.
- **Order to take away** when it fits: add dishes, choose a time, a total, the order as a WhatsApp or phone text.
- **The place**: address, tel: link, map link (`https://www.google.com/maps/search/?api=1&query=…`), nearest stop, parking, steps at the door or not, hours as a table with today marked, holidays.
- **Pictures**: 6 to 10 different ones: hands at work, the room by day and by night, details, people from behind. Look at each and cut it with care.
- The people with names and one honest line each, only as given or marked as invented; private evenings; gift cards; jobs.

For a salon, clinic, gym or hotel the same questions hold: services with length and price, who does it, free times, what to bring, how to cancel. A clinic stays calm and clear: emergency number on top, languages, insurance, first visit step by step.

On phones a bar at the bottom with Call, Menu and Reserve is worth more than a header.
```js
// open now, also past midnight: hours[day]=[[17,25]] means 17:00 to 01:00
const state=(d=new Date())=>{const h=d.getHours()+d.getMinutes()/60,w=d.getDay();
 for(const [a,b] of hours[w])if(h>=a&&h<b)return{open:true,until:b%24};
 for(const [a,b] of hours[(w+6)%7])if(b>24&&h<b-24)return{open:true,until:b-24};
 for(let i=0;i<8;i++)for(const [a] of hours[(w+i)%7])if(i||a>h)return{open:false,inDays:i,at:a}};
```
Add JSON-LD of type Restaurant, CafeOrCoffeeShop, BeautySalon, Dentist or Store with address, geo, openingHoursSpecification, menu, telephone and priceRange. Title: name, kind, part of town.

Then look at it (`<aureo:look path="index.html"/>`) as a hungry person: does the first photo make you want to go? Are menu, price, hours and way reachable with one thumb? No invented stars, reviews or press quotes. Name in the last message what was made up: dishes, prices, hours, address.
