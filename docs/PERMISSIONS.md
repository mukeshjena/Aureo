# Permissions

Aureo asks for a permission when you first use what needs it. Without it, the rest of the app works on.
Settings > Permissions shows the state of all of them.

| Permission | Used for | When it is asked for |
| --- | --- | --- |
| Internet, network state | Your model provider, search, downloads | Granted by Android |
| Notifications | A reply or a task is ready | At the first long reply |
| Foreground service, wake lock | Replies, tasks and reading aloud go on when you leave the app | Granted by Android |
| Microphone | Dictation and voice conversations; "Hey Flora", if you switch it on. A notification stays while it listens | At the first use |
| Location, also in the background | Routines that start when you arrive or leave, or in a Wi-Fi network | When you make such a routine |
| All files | Code projects in any folder, also those from an earlier installation. New ones in `Documents/Aureo-Projects` work without it | When you open such a folder |
| Contacts, phone | "Call Mum" | At the first such request to Flora |
| Change system settings, do not disturb | Brightness, rotation, ringer | At the first such request |
| Install apps | Opening an APK that Swift has built | At the first such file; Android itself asks again before each app |
| Alarms, exact alarms, start after reboot | Alarms and timers; routines at their time | At the first such request |
| Accessibility service | Flora reads the screen and taps in other apps | You turn it on in Android's settings |
| Write secure settings | Turning the accessibility service on and off by itself | Only over `adb`, see below |

## The accessibility service

Flora is the only part that uses it. It reads what is on the screen while a task runs, and sends what the next step needs
to the model provider you chose. When no task runs, it does nothing, except while you use "Show Flora how": then it notes what you tap until you say that you are done,
and never what is in a password field. If you do not want Flora, leave it off.

### Payment and banking apps

Many of these apps refuse to open while any accessibility service is on. You can turn the service off in Android's
settings, or let Aureo turn it on only while a task needs it. Android allows that after one command from a computer:

```sh
adb shell pm grant com.aureo.ai android.permission.WRITE_SECURE_SETTINGS
```

This stays through updates. The floating button of Flora is drawn by the service and keeps it on.

## What Flora never does

- Fill in passwords, PINs or one-time codes, or pass codes on
- Open password managers
- Take the last step of a payment
- Reset the phone

It asks before payments, deleting, installing, granting permissions, signing out, accepting terms and actions in money
apps. It also asks before calls and messages; this can be switched off. Text on a web page or on the screen does not
count as your wish.

## When Play Protect blocks the installation

Google Play Protect blocks apps that were downloaded with a browser, a messenger or a file manager when they ask for text messages,
notification access or the accessibility service. Aureo asks for no text messages and no notification access. It needs the accessibility
service for Flora, so a phone may still block it. An installation from a computer with `adb install -r Aureo-x.y.z.apk` does not
count as such a download.
