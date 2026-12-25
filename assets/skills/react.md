# React
In a project that exists: read package.json, the router, the way data is fetched, two neighbouring components and the styles first, and write as they do. Do not add a second library for something it already has.

New project: `npm create vite@latest NAME -- --template react-ts`, then `npm install`. A site that must be found or load fast from a server: Next.js or Astro. Remove the sample page, logos and styles of the template completely. Design comes from skill:web-design or skill:web-app: own tokens in `src/styles/tokens.css`, not the untouched look of a component library.

## Structure
`src/` with `main.tsx`, `App.tsx` (routes, shell), `features/orders/` (its screens, parts, hooks, types, api together), `ui/` (Button, Field, Dialog, Toast, Empty: shared, without knowledge of the subject), `lib/` (api, format, storage). One component per file once it has state. Split by what changes together, not by kind of file.

## State
- As low as possible. What can be worked out from props or state is worked out while rendering, neither stored nor set in an effect. Address first: filters, tabs, the open item and the page belong in the URL, so Back, reload and sharing work.
- States as unions, so that impossible ones cannot be written:
```tsx
type Load<T>={status:'loading'}|{status:'error';message:string}|{status:'ready';data:T};
```
- `useReducer` when several values change together; context for rare things (theme, person); a small store (zustand) only when many distant parts share quick changes.
- `key={id}` on a form starts it fresh for another item, instead of an effect that copies props.

## Effects
Only for things outside React: network, timers, listeners, focus, other libraries. Each cleans up and lists all it reads. They run twice in development on purpose; if that breaks something, the cleaning is missing. An answer to an event belongs in the event handler, not in an effect.
```tsx
useEffect(()=>{const stop=new AbortController();setS({status:'loading'});
  api.orders(query,stop.signal).then(data=>setS({status:'ready',data}),
    e=>{if(!stop.signal.aborted)setS({status:'error',message:e.message})});
  return()=>stop.abort()},[query]);
```
With several lists and changes use TanStack Query: keys that hold all inputs, `invalidateQueries` after a change, `onMutate` with a way back for changes shown at once.

## Every screen
Loading in the shape of the content, empty with a first step, error with "Try again", ready; plus no match for a filter. An error boundary around each route, so one fault does not empty the page.
Forms: labels tied by `useId`, checks on leaving a field and on sending, `aria-invalid` and `aria-describedby`, focus on the first wrong field, the button shows that it works and cannot be pressed twice, typed text survives a failed save. With many fields react-hook-form and zod, with the same schema for the types.
Dialogs with `<dialog>` and `showModal()`, or Radix; focus goes in and comes back. Buttons are `button type="button"`, ways are links.

## Types and speed
Strict TypeScript, no `any`, no `as` to silence; types of the api in one place, checked at the edge. Keys from the data, never the index when items move. Lists of more than about 200 rows: virtualise. `useDeferredValue` for a search that filters much. Large routes with `lazy`. Memoise after measuring with the Profiler, not by habit; with the React Compiler leave it out.
Styles: CSS Modules or what is there; tokens as CSS variables; `clsx` for conditions. Motion: CSS and view transitions first, `motion` for shared movement and drags (skill:motion).

## Usual faults
A component defined inside another (loses its state at each render). `useEffect` to set state from props. `{count && <X/>}` shows 0. Changing an array in place. `new Date()` or random values while rendering on a server. Handlers that read old state: use `setN(n=>n+1)`. Missing `noopener`. `dangerouslySetInnerHTML` with people's text.

## Prove it
`npx tsc --noEmit`, `npm run lint` when there is one, `npm run build`, and tests with Vitest and Testing Library for the main path (find by role and label, act like a person, no snapshots of whole pages). Start `npm run dev` with background="yes" and look at the real screens (<aureo:look url="http://localhost:5173"/>), wide and on the phone; an empty white page means an error in the console, so read it. Improve what you see, look again, and stop the server when it is no longer needed.
