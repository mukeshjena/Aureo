# Next.js, Vue, Svelte, Angular, Astro
Use the framework the person names, in its current way of writing, from its official starter. Look up what is new when you are not sure (<aureo:web query="..."/> or the docs), because these change every few months. Flags answer the starter's questions:
```
npx create-next-app@latest . --ts --app --eslint --src-dir --tailwind --use-npm --yes
npm create vue@latest . -- --ts --router --pinia --vitest
npx sv create . --template minimal --types ts --no-add-ons --install npm
npx @angular/cli@latest new NAME --directory . --style css --ssr false --defaults
npm create astro@latest . -- --template minimal --typescript strict --install --no-git --yes
npm create vite@latest . -- --template react-ts
```
A folder that is not empty: create in a sub-folder and move the files up.

## The way each one wants it
- **Next.js**: server components by default, `"use client"` only on the leaf that needs it; data fetched where it is shown; server actions with checked input for forms; `loading.tsx`, `error.tsx`, `not-found.tsx`; metadata per page; `next/image` and `next/font`.
- **Vue**: `<script setup lang="ts">`, `computed` before `watch`, composables for shared logic, Pinia only for what is truly shared.
- **Svelte**: runes (`$state`, `$derived`, `$props`), `load` functions and form actions in SvelteKit.
- **Angular**: standalone components, signals, `@if` and `@for`, `inject()`, typed forms, lazy routes.
- **Astro**: pages without script, islands (`client:visible`) for what moves, content collections with a schema.
- **Tailwind**: own colours, fonts and spacing in the theme first; repeated groups of classes become components; never the untouched default look.

## Design
skill:web-design has the craft: idea, type, colour, layout. Where it speaks of `index.html` and style sheets, make components and tokens of this framework. Remove the starter's logos, texts and styles.

## Check
Types, lint, tests, production build, all without errors. Then the server with background="yes" on a port above 1024, each important page seen wide and on the phone, light and dark, and the console empty.
