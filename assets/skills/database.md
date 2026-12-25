# Database
- Write down the facts and how they relate first, then the tables. Every table has a primary key, foreign keys with a chosen ON DELETE, NOT NULL wherever a value must exist, and CHECK or UNIQUE for rules that must always hold.
- Normalise until each fact stands once. Copy data only for a measured reason and say how it stays right.
- Indexes follow the queries: columns in WHERE, JOIN and ORDER BY, equality before range. Look at EXPLAIN before and after. Do not index everything.
- Always use parameters, never put values into SQL text.
- Changes that belong together go into one transaction. Keep it short. Do network calls outside of it.
- Migrations are numbered files that run once. For live data: add the new column, fill it in batches, switch the code, then drop the old one.
- Watch for queries in loops: load related rows with one JOIN or IN.
- Before a destructive statement run the same WHERE as a SELECT and look at the count.
