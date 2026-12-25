# Installable web app
- manifest.webmanifest with name, short_name, start_url, scope, display "standalone", theme_color, background_color, icons of 192 and 512 px and one with purpose "maskable".
- Register a service worker from the page after load. Cache the shell under a name with a version, delete old caches in activate.
- Pages: network first with the cached page as a reserve. Files with a hash in their name: cache first. API answers: network, and the last good one when offline.
- Never cache sign-in answers or POST requests.
- Tell people when a new version is ready and let them reload.
- Data made offline goes into IndexedDB and is sent when the connection returns, with an id so that nothing arrives twice.
- It needs https or localhost. Test with the network switched off.
