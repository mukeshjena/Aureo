# Web API
- Name resources with plural nouns: GET /orders, POST /orders, GET /orders/{id}, PATCH, DELETE. Actions that do not fit become sub-resources: POST /orders/{id}/refunds.
- Status codes mean something: 200, 201 with a Location, 204, 400 malformed, 401 not signed in, 403 not allowed, 404, 409 conflict, 422 failed checks, 429 too many, 500 our fault.
- One error shape everywhere: {"error":{"code":"...","message":"...","fields":{}}}. No stack traces to clients.
- Check every input at the edge with a schema. Limit body size, page size and text length.
- Lists are paged with a cursor and have a stable order. Times are ISO 8601 in UTC. Money is an integer of the smallest unit.
- Sign-in: passwords with argon2 or bcrypt, short-lived tokens, checks for the owner on every record, rate limits on sign-in.
- Settings come from the environment; provide .env.example and never the real file.
- Add a health route, structured logs with a request id, and a clean shutdown.
- Test each route: the good case, bad input, no rights, not found.
