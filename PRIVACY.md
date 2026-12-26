# Privacy

Aureo has no account, no server of its own, no ads and no tracking. The people who make it receive nothing from your
phone.

## What stays on your phone

Chats, memory, settings and usage figures are in the app's private storage. Projects of Swift are in
`Documents/Aureo-Projects`, where you can reach them with other apps. API keys are encrypted with a key
in the Android Keystore. The app shows a device id at the start; only a salted hash of it is kept, to tie the data to
the phone.

Deleting the app or clearing its data deletes all of this for good, except the projects in Documents. Settings > Data controls writes a backup to a file you
choose. The file is not encrypted and never contains API keys.

## What leaves your phone

| What | To whom | When |
| --- | --- | --- |
| Messages, attachments, and what a task needs, such as files of a project or the text on the screen | The model provider you added | When you send a message or start a task. Facts for the memory and titles are also made by your model; the memory can be switched off |
| Search words, addresses of pages | Search services (Keenable, DuckDuckGo, Wikipedia, Stack Exchange, or one you added) and the pages themselves | When an answer needs the web |
| A place, a currency or the name of a program | Open-Meteo, ExchangeRate-API, CoinGecko, endoflife.date | When you ask for weather, rates, prices or versions |
| Your code, over Git | GitHub or the host you chose | When you or the agent clone, pull or push |
| Nothing but the request | OpenRouter's public model list, Hugging Face and GitHub (voices), Ubuntu (terminal), Google (Android SDK), package sources | For lists and downloads |
| What you say | The speech recognition of your phone, often Google's | While you dictate |

Each of these services has its own privacy policy and sees your IP address. What a provider does with your messages
depends on your contract with it.

The permissions of the app are explained in [docs/PERMISSIONS.md](docs/PERMISSIONS.md).

## Questions

Open an [issue](https://github.com/mukeshjena/Aureo/issues), or report something confidential as described in
[SECURITY.md](SECURITY.md).
