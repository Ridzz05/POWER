# User guide

How to talk to Power and what it does with each kind of request. For installation and settings, see the
[README](../README.md).

- [Talking to Power](#talking-to-power)
- [Apps, folders and files](#apps-folders-and-files)
- [Songs, weather and questions](#songs-weather-and-questions)
- [Quick answers](#quick-answers)
- [Volume and screen](#volume-and-screen)
- [Reminders and battery](#reminders-and-battery)
- [Lists and notes](#lists-and-notes)
- [The day at a glance](#the-day-at-a-glance)
- [Clicking, typing and closing](#clicking-typing-and-closing)
- [The hologram and the settings page](#the-hologram-and-the-settings-page)
- [Sleep and autostart](#sleep-and-autostart)
- [Phone](#phone)
- [Mandarin](#mandarin)

## Talking to Power

Ask "Peter, apa saja yang bisa kau lakukan?" or "what can you do?" to hear what it can do.

Speech is heard on this PC. With `POWER_STT=groq` and `GROQ_API_KEY` in `.env`, Groq's Whisper is asked first and the local one
only when that fails: faster, but everything the microphone picks up, other people's talk too, is then sent to Groq.
"Hey Power", "hi Power", "hello Power" and "okay Power" all call it. "Peter" also calls it, with or without "hey": "Peter, open
YouTube".

Follow-ups need no wake phrase for 30 seconds. A sentence that stops at "and" or a comma, or that sounds unfinished
(with the Smart Turn model), is given two more seconds. If you carry on talking before Power has acted, it treats both
parts as one request. To interrupt a reply, say "stop" or "hey Power"; to hear one again, "ulangi" or
"what did you say?". Simple commands such as "scroll down",
"open Chrome" and "search for ..." run at once, without the language model.

With `POWER_TALK_KEY=ctrl+space` in `.env` you can also hold those keys while you talk. Everything until you let go is one
request, pauses included, without "hey Power"; it wakes Power and cuts off a reply, too. `f9` or `ctrl+alt+t` work as well. The
app in front no longer gets that key as long as Power runs. The wake phrase still works. In a room with other people,
`POWER_FOLLOW_UP=0` keeps Power from taking their talk for a follow-up.

With `POWER_LANGUAGE=id`, Power also understands Indonesian ("Hai Power, buka YouTube") and answers in the language you
used. While you speak Indonesian, it takes a sentence for English only when it is clearly English.

## Apps, folders and files
Installed apps open by the names people use for them, and "browser" means the default browser. A desktop shortcut asks for
a "yes" first, because it can run a script.

"Open the projects folder", "buka folder skripsi di drive D" or "buka folder src di folder project" finds a folder by name on
every fixed drive.

"Buka PDF skripsi bab 2", "open the file budget 2026" or "buka file foto wisuda di folder keluarga" finds a document, picture,
video or archive by name, in your own folders first; of several that fit, the newest. A name that only sounds alike is
asked about.

"Pindah ke Word", "switch to Chrome" or "tampilkan browser" brings a window that is already open to the front.
"Minimalkan jendela ini", "maximize the window" and "geser jendela ke kiri" (half of the
screen) work on the window in front, and "tampilkan desktop" puts all of them away. With a name they work on the window of that
app: "minimize Spotify", "geser Chrome ke kiri". With more than one monitor, "pindahkan Chrome ke monitor kedua" or "move the
window to the other screen" takes it there; the first monitor is the main one in Windows.

"Ambil screenshot" or "take a screenshot" keeps a picture of the screen in Pictures\Screenshots.
"Kunci laptop" or "lock the PC" shows the lock screen. "Tidurkan laptop", "matikan laptop" and "restart
the PC" ask first; an app with unsaved work can still hold up a shutdown.

## Songs, weather and questions
- "Play the song Bohemian Rhapsody" or "putar lagu Kangen" pauses what is playing and starts the first video YouTube
  finds. If YouTube's page cannot be read, its results are opened instead.
- "Will it rain in Surabaya tomorrow?" or "cuaca hari ini gimana?" is answered with the forecast, up to seven days
  ahead. For your own city, say once where you live, or set `POWER_CITY`. Weather data by
  [Open-Meteo.com](https://open-meteo.com/) (CC BY 4.0, free for non-commercial use).
- "Who won the last Ballon d'Or?" or "berapa harga emas hari ini?" is looked up on the web. Without
  `POWER_SEARCH_KEY`, Power opens Google and reads the results off the screen, which takes longer.

## Quick answers
Power works these out itself, without the language model, so they are quick and exact:
- The time and date: "jam berapa sekarang?", "what's the date today?", "jam berapa di Tokyo?", "besok hari apa?", "10 hari lagi tanggal
  berapa?".
- Days until a date: "berapa hari lagi 17 Agustus?", "how many days until Christmas?", "until Friday?".
- Sums: "berapa 15 persen dari 240 ribu?", "what is 2 plus 3 times 4?". Times and divided go before plus and minus.
  Also "20 berapa persen dari 80?" and "what is the square root of 144?".
- Units: "5 mil berapa kilometer?", "how many cups are in 2 liters?", "100 fahrenheit ke celsius", "100 km/jam berapa mph?".
- Chance: "lempar koin", "roll the dice", "pick a number between 1 and 10".
- Money: "100 dolar berapa rupiah?", at the European Central Bank's reference rate of the last working day, from
  [Frankfurter](https://frankfurter.dev). Only the two currencies are sent.
- News: "apa berita hari ini?" reads four headlines from [Antara](https://www.antaranews.com), "what's in the news?" from
  [BBC News](https://www.bbc.com/news).
- A sleep timer: "matikan musik 30 menit lagi" or "stop the music in an hour" pauses whatever plays by then, as long as Power
  runs; "batalkan timer musik" calls it off.
- What you copied: "bacakan yang saya salin" or "read my clipboard" reads the text aloud, up to about 1000 characters. Like
  any answer it is kept in `power.log` and in the conversation, which goes to the provider of your language model with the next
  question. What a password manager marks as private is not read.
- This PC: "baterai tinggal berapa?", "how much disk space is left?", "aplikasi apa saja yang terbuka?", "volume berapa?",
  "aplikasi apa yang paling banyak memakai RAM?".

## Volume and screen
"Volume 50", "atur suaranya ke 30 persen" or "set the volume to half" sets the volume to that level. "Volume up" and "kecilkan
suaranya" change it by a step, "naikkan volume 15" by that much. "Mute" and "unmute" do what they say, whichever it was before.

One app alone: "kecilkan Spotify", "turn Chrome down to 20", "bisukan Discord", "nyalakan suara Spotify". The app has to have
played something since it was started, and Windows remembers its level for the next time.

"Kecerahan 40 persen", "set the brightness to 70%", "redupkan layar" or "make the screen brighter" does the same for a
laptop's own screen. A separate monitor cannot be set this way.

## Reminders and battery
"Remind me at 7 pm to call the bank", "set a timer for ten minutes", "what reminders do I have?" and "cancel the
timer" all work, as do their Indonesian equivalents ("ingatkan saya besok jam 7 pagi untuk rapat"). Power
announces a reminder when it is due, even while asleep. If it was not running at the time, it does so at the next
start and says when the reminder was for.

To cancel one of several, name its time: "cancel the 7 pm one". When more than one fits, Power asks instead of cancelling them all.

After a reminder was said, "tunda 15 menit", "snooze" (ten minutes) or "remind me again in 2 hours" sets it once more.

Reminders repeat every day, every workday or every week: "remind me every Monday at 9 about the meeting", "ingatkan
saya minum obat setiap hari jam 7 pagi". Other rhythms, such as every 30 minutes, are refused.

"Apa saja pengingat saya?" and "how much time is left on the timer?" are answered at once, without the language model.

On battery power, it warns you at 20% and again at 10%.

## Lists and notes
"Tambahkan susu ke daftar belanja", "add milk to the shopping list", "hapus susu dari daftar belanja" and "what's on my to-do list?"
work with any list you name. "Catat nomor antrean 27" or "take a note: call the bank" goes to your notes, and "bacakan
catatan saya" reads them. "Kosongkan daftar belanja" asks for a "yes" first. "Kembalikan daftar
belanja" or "undo my shopping list" takes back the last change, until Power is restarted. All of it is in `lists.md`, which you can edit.

## The day at a glance
"Ringkasan pagi", "apa agenda hari ini?" or "what's on my agenda today?" tells the date, the weather in your city, the reminders left
for today, your to-do list, and the battery when it is at 30% or less. The city is the one you told Power you live in,
or `POWER_CITY`.

## Clicking, typing and closing
- A click on something with its own label ("click Sign in") uses Windows' accessibility tree and needs no vision
  model. Anything else is found on a picture of the screen.
- Buttons, links, tabs and check boxes found that way are pressed without your mouse: Power's own pointer, in its
  colour, shows where. Other things are still clicked with the mouse.
- Power waits while you are using the mouse or keyboard, and gives up after a few seconds.
- Enter in a search box needs no "yes". Anywhere else Power still asks before it submits.
- "Close Google Chrome" closes the app as its own close button would, without a command or a "yes". Terminals and
  Claude's window are never closed this way.
- "Tutup semua aplikasi kecuali Chrome dan Word" or "close everything except this window" names what will close and asks first.
  When an app to be kept is not open, nothing is closed. Terminals and Claude's window stay; unsaved work is asked about.
- "Close the YouTube tab" or "tutup tab YouTube" closes the browser tab with that name, in the window in front.
  "Buka lagi tab yang tadi ditutup" or "reopen the tab" brings the last one back.
- "Zoom in", "perkecil halaman" and "reset zoom" change the size of the page. Scrolling, going back, changing tabs and zooming
  can be repeated: "scroll down three times", "mundur 2 kali", at most ten.
- "Off" sends it to sleep in any form that means Power: "turn off", "Peter, off", "switch off now". Say
  "hey Power" to wake it; `power stop` ends the program.
- `app-notes.md`, beside `.env`, holds your notes for single apps; only the notes of the app in front are sent.
  A heading is part of the window's title or program name:

  ```
  ## tern
  Never press Enter here.
  ```

## The hologram and the settings page
The hologram rests in a corner and can be dragged, also while open: rest the pointer on the orb, then drag. While Power
listens, thinks or speaks, it opens to show captions, the time and the PC's load, and clicks pass through it.

Say "change color to blue" (gold, blue, red, green, purple or white) or "make the orb smaller" or "bigger",
or in Indonesian "ganti warna ke biru" (emas, biru, merah, hijau, ungu, putih) or "perkecil orbnya".
The choice is kept in `settings.json`.

Say "open your settings", or run `power settings`, for a page with sliders for the resting orb, the open orb
and the caption text, the colours, captions on or off, the QR code for the phone, and a switch between English and
Indonesian. Another switch has Power start when you sign in to Windows. The language switch also changes the hologram's labels and the phone app, at once; it starts as `POWER_LANGUAGE` says,
and the conversation still follows the language you speak. The page listens on `127.0.0.1:8179` only, so no other
machine can reach it, and needs a token made at each start.

## Sleep and autostart
"Goodbye", "go to sleep" or "shut down" hides the hologram, as do "sampai nanti", "tidur dulu" and "matikan
dirimu". Say "hey Power" or "hello there" to bring it back. The program keeps running while asleep; `power stop`
or Ctrl+C ends it.

`power autostart on` installs a copy in `%LOCALAPPDATA%\power` and starts it asleep at logon. The copy still
reads `.env` from the project folder, so keep the folder in place. After a rebuild, run `power stop` and
`power autostart on` again to update the copy.

## Phone
The Android app in `phone/` (Android 10 or later) makes your phone Power's microphone and, if you like, its
speaker. Everything still runs on the PC.

1. Install the APK from the latest [release](../../../releases).
2. On the PC, say "show the QR code" ("buka QR"), or press the button on the settings page. `power phone pair` shows it in
   a terminal. Allow Power in the Windows firewall.
3. In the app, scan the code, then talk: "hey Power", as at the desk.

The phone and the PC must reach each other: the same Wi-Fi, or a VPN such as [Tailscale](https://tailscale.com)
on both when you are away. With Tailscale running, open the QR code again and rescan. Do not forward
port 8176 on your router.

While the phone's microphone is on, the PC's is not heard. Switching it off and on again gives you 30 seconds
to carry on the conversation without calling Power by name. The link is TLS to a certificate the pairing code
pins, with a 256-bit token. Anyone with the code can talk to your PC, so do not share it; `power phone off`
withdraws it, and `pair` then makes a new one. Questions Power asks before risky actions are asked of the phone too.

The first time you turn the microphone on, the app asks to be left out of Android's battery saving. Without that, Android may
cut the link while the screen is off. When the phone changes between Wi-Fi and mobile data, the app connects again by itself,
as long as it can still reach the PC.

## Mandarin
With `POWER_LANGUAGE=zh`, Power also understands Mandarin ("嘿 Power，打开记事本") and answers in the language you
used. Its Mandarin voice is Melo: unpack `vits-melo-tts-zh_en` (sherpa-onnx release `tts-models`) to
`%LOCALAPPDATA%\power-voice`. Say "停" to interrupt and "再见" to send it to sleep.
