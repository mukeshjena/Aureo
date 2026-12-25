# Accessibility
- Use the element made for the job: button, a, label, input, nav, main, h1 to h6 in order. ARIA only when no element fits.
- Everything works with the keyboard: Tab order follows the page, Enter and Space activate, Escape closes, focus is visible.
- Dialogs take the focus, keep it, and give it back when closed.
- Every input has a label. Errors are text next to the field and announced.
- Pictures have alt text that says what matters, or alt="" when they are decoration. Icon buttons have a name.
- Contrast 4.5:1 for text and 3:1 for controls. Never colour alone.
- Zoom to 200 percent and 320 px width still works. Touch targets 44 px.
- Respect prefers-reduced-motion. Changes that happen by themselves use aria-live="polite".
Go through the page with the keyboard only, and read it top to bottom as a screen reader would.
