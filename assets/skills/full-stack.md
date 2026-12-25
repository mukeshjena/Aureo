# App with a server
Choose the simplest thing that carries the work well: one Node (Express or Hono) or Python (FastAPI) process with SQLite that also serves the pages. A second service, a queue or a cloud database only when the work needs it. Simple in parts, complete in function: rights, checks, errors and tests are part of the first version.

## Order of work
1. The things and their rules: tables with types, `NOT NULL`, `CHECK`, `UNIQUE`, foreign keys, indexes for what is searched. The database refuses nonsense even when the code forgets.
2. The calls as a list: method, address, who may, input, answer, errors.
3. One path from table to page, tested. Then the next.
4. The page is designed as in skill:web-app or skill:web-design, not a bare form on white.

Folders: `server/` (start, routes by thing, db, checks, sign-in), `migrations/001_….sql`, `public/`, `tests/`, README, `.env.example`. One command starts everything; PORT with a default over 1024, on localhost. Migrations run at the start in order and once; sample data only by its own command or into an empty database.

## Server
- SQLite: `PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000`. Only prepared statements. What belongs together goes in one transaction. Money in whole cents, times in UTC as ISO text.
- Check every input at the edge: type, length, range, unknown fields, size of the body. Answer with one kind of error: `{error:{code:"invalid",message:"The date lies in the past.",fields:{date:"Choose a day from today on."}}}` and 400, 401, 403, 404, 409, 413, 422, 429. The person never sees a stack trace; the log does, with an id that is also in the answer.
- Ownership is checked in every query (`WHERE id=? AND user_id=?`), not only on the page. Sign-in: skill:sign-in.
- Lists: limit and cursor, sorting from a fixed set of names, total only when needed.
- Creating twice by a double tap must not happen: a key from the page (`Idempotency-Key`) or a unique rule. Two people changing the same thing: a version number, and 409 with the newer state.
- Headers: Content-Security-Policy, `X-Content-Type-Options`, cookies `HttpOnly; Secure; SameSite=Lax`, limits per address on sign-in and expensive calls. Secrets only from the environment; stop at the start with a clear line when one is missing.
- `GET /health`. On SIGTERM finish what runs, then close. One log line per request with method, path, status, time, without secrets.

## Between page and server
One `api.js`, a function per call:
```js
export async function api(path,{method='GET',body,ms=15000}={}){
  let r;
  try{r=await fetch('/api'+path,{method,signal:AbortSignal.timeout(ms),headers:body?{'Content-Type':'application/json'}:{},body:body&&JSON.stringify(body)})}
  catch(e){throw{code:'offline',message:e.name==='TimeoutError'?'The server takes too long. Try again.':'No connection. Your text is still here.'}}
  const data=r.status===204?null:await r.json().catch(()=>null);
  if(!r.ok)throw data?.error??{code:'http_'+r.status,message:'That did not work. Try again.'};
  return data}
```
The page shows saving, saved, failed with "Try again"; small changes appear at once and go back when refused; what was typed is never lost; errors stand at their field. Loading keeps the shape of the page. An answer that arrives late for an old search is dropped.
Live: server-sent events with an id so that joining again misses nothing; WebSocket only when both sides talk at once. Files: limit the size, check the kind by content, a random name, stored outside `public/`, sent with the right type.

## Prove it
Start it with background="yes" and wait for the port. Tests with the built-in runner (`node --test`, pytest) against a real server with a database of its own: the good way, wrong input for each field, an unknown id, someone else's thing (must be 404 or 403), twice the same, an empty list, the second page. Then walk the main path once with curl, restart the server and see that the data is still there.
Look at the page with its real data (<aureo:look url="http://localhost:3000"/>), wide and on the phone, also with the server stopped: does it say so kindly? Stop what you started only for a test.

README: start, settings, tests, where the data lies, how to back it up. Last message: how to open it, the sample sign-in, what was tested, and what going online needs (a host with a disk or Postgres, HTTPS, the domain, backups).
