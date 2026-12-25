# Security review
Follow data from where it enters to where it is used, and report only what can really be reached.
- Injection: SQL, shell, HTML, file paths, templates. Fix with parameters, argument lists, escaping, and resolved paths that stay inside their folder.
- Access: is each route checked on the server, and is the record's owner compared with the signed-in person?
- Sign-in: password hashing, session lifetime, httpOnly, secure and sameSite cookies, limits on attempts, reset links that work once.
- Secrets: in the code, the history, logs, or sent to the browser. A leaked key has to be replaced, not only removed.
- Browser: XSS through innerHTML or dangerouslySetInnerHTML, CSRF, open redirects, CORS with credentials.
- Fetching addresses given by users: block internal addresses. Uploads: check type and size, store outside the web root.
- Dependencies: npm audit, pip-audit, cargo audit. Update what is used and vulnerable.
For each finding: file and line, how it is abused, how bad it is, the fix.
