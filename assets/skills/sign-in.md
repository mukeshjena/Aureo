# Accounts and forms
Forms: ask only what is needed now. A label above every field, the hint beneath it, the message at the field in words that help ("Use at least 10 characters"), checked when one leaves the field and again on sending. Right input types, autocomplete (email, new-password, current-password, one-time-code), paste allowed, a button that shows the password. The button says what happens and is locked while it works; what was typed is never lost.

Screens: sign up, sign in, forgot, new password, confirm address, account, sign out. Each leads to the others. The answer to a wrong sign-in is the same whether the address exists or not.

On a server: passwords hashed with argon2id or bcrypt (cost 12), sessions as random ids in a cookie with HttpOnly, Secure, SameSite=Lax, renewed after sign-in and deleted at sign-out. Limits on tries per address and per IP. Reset links are random, stored hashed, valid 30 minutes, once. CSRF tokens for forms that change something. Every request checks whose data it touches: `where id = ? and user_id = ?`.
Never keep passwords or tokens in localStorage, in code or in logs. Secrets come from the environment, with an .env.example that has no values.

Without a server an account can only be shown, not protected: keep a local profile, and say so plainly.
Services such as Supabase, Firebase or Auth.js save this work; use them when the person has one, with row rules switched on.
