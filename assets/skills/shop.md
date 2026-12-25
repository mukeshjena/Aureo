# Online shop
A real shop from the first look to the thank-you page. Pages: index.html, shop.html (all goods with filters) when there are more than about 12, product.html?id=…, cart (page or drawer), checkout.html, and delivery and returns, contact.

## The goods
Products live once in products.js and every page draws from it: id, name, price in whole cents or paise, old price, photos (3 to 5 names), kind, colours and sizes with stock for each, two honest sentences, material, measures, care, weight, what goes with it. 12 to 24 products with believable differences: one sold out, one new, one with 2 left, one much dearer than the rest. Names a shopkeeper would give ("Harbour jacket, waxed"), not "Premium Jacket".

Photos sell. Give each product its own names and look at what arrives: a shop needs pictures of the same kind, same crop, same background. If they do not match, cut them the same way (`aspect-ratio:4/5;object-fit:cover`) and set them on one tone, or draw the goods as SVG (bottles, boxes, posters, cards, bags do well). Never put words over a product.

## Pages
**Front**: not a slider. One strong picture or idea with this season's reason to come, then the goods within one swipe, categories as pictures, one story about how a thing is made, delivery and returns in one line, a way to be told of new things.
**List**: chips or a side column for kind, size, colour and price that combine and show how many are left; sorting; the choice stands in the address, so Back and sharing work; the number of results; an empty state that names the filter to drop. Cards: picture, name, price, colours as small dots; the second photo on hover; size and "add" without leaving the page.
**Product**: pictures large (a swipe row on phones with a counter, thumbnails on wide screens, zoom on tap), name, price, colour that changes the picture, sizes with the sold-out ones crossed out and a size table in a dialog, amount, the main button. Next to it when it would arrive (count the days from today) and how to send it back. Details as questions to open. What goes with it. On phones the button sticks to the bottom on its own background once it has left the screen. Choosing nothing and pressing "add" marks what is missing instead of doing nothing.
**Cart**: opens as a drawer after adding, with the thing just added. Lines with picture, choice, amount, remove with Undo; subtotal, delivery with its rule and how much is missing for free delivery, tax as it is usual there, total; a code field folded away. The count stands in the bar of every page.
**Checkout**: one page in blocks: contact, address, delivery, payment. Right keyboards and autocomplete (email, name, street-address, postal-code, tel), errors at the field, the summary beside it, folded on phones. As guest, without an account. Then a thank-you page with number, goods, address, day of arrival, and what happens next.
Take no real card data: payment stands as choices, and the last message says which service must be connected (Stripe, Razorpay, PayPal) and that prices and stock must be checked again on a server.

## In code
```js
const read=(k,d)=>{try{return JSON.parse(localStorage.getItem(k))??d}catch{return d}};
let cart=read('cart',[]); // {id, colour, size, n}
const same=(a,b)=>a.id===b.id&&a.colour===b.colour&&a.size===b.size;
function put(l){const old=cart.find(x=>same(x,l));old?old.n=Math.min(old.n+l.n,stock(l)):cart.push(l);save()}
const money=c=>(c/100).toLocaleString(LANG,{style:'currency',currency:CUR});
addEventListener('storage',e=>{if(e.key==='cart'){cart=read('cart',[]);draw()}}); // other tabs
```
A cart keeps ids, not prices. A product that no longer exists disappears from it quietly.

Extra worth having: wishlist, last seen, search with suggestions, gift note. Only with full function.

## Look
From skill:web-design: the goods decide. A shop for tools may be a catalogue with numbers and measures, a perfumer one scent per screen in its colour, a record shop a crate to flip through. Prices and buttons are easy to find in every design. Never invented reviews, stars or countdowns.
Look at every page at both widths, then play a customer: filter, choose, add twice, change, remove, undo, pay with wrong fields, go back. Add JSON-LD of type Product with price and stock.
