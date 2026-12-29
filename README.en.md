# SayHand

[中文](README.md) | **English**

Operate a Windows PC by voice. You say what you want; a model looks at screenshots and uses the mouse and keyboard for you, or draws on the screen to show you how.

<p align="center">
  <img src="docs/images/ball-listening.png" width="170" alt="The ball: listening">
  <img src="docs/images/ball-working.png" width="170" alt="The ball: working">
  <img src="docs/images/ball-confirm.png" width="283" alt="The ball: Empty the recycle bin? Cancel, confirm">
</p>

- **It starts before you have finished.** As soon as it has heard enough, it opens the program or begins the search, and corrects itself if the rest of the sentence does not fit.
- **It does not take your mouse.** It has a pointer of its own and borrows the system pointer only for the moment of a click. Click or press a key and it stops; keep still for a few seconds and it goes on.
- **It works with any program.** It only sees screenshots and only sends mouse and keyboard input. No browser extension, no accessibility API.
- **No window in your way.** There is only a small ball at the top of the screen. While it works, the name of the task and a stop button appear beside it.

Written in Rust. Works with OpenAI (an API key or a ChatGPT plan) and DeepSeek; other services with a compatible Responses API can be added.

> [!WARNING]
> A language model operates your PC for real. It can misread the screen and click the wrong thing. Screenshots and what you say are sent to the model provider you choose. Read [Safety](#safety) and [Privacy](#privacy) first.

## Getting started

1. **Download.** Open [Releases](https://github.com/Lenfaa/SayHand/releases/latest) and, under Assets, click the file whose name ends in `windows-x64.zip`. Right-click it, choose "Extract All" and unpack it into a folder of its own. Do not run it from inside the zip.
2. **Open it.** Double-click `sayhand.exe`. If "Windows protected your PC" appears, that is because the program is not code-signed. Make sure it came from the link above, then click "More info" and "Run anyway".
3. **Follow the window.** Choose the language, connect an account, choose the microphone and how to talk. Each step can be skipped and changed later in the settings.
4. **Say something.** Hold `F8`, say "open Notepad" and let go.
5. **Stop whenever you like.** Press `Esc` twice, or click the square beside the ball.

| Connect an account | Enter the API key | How to talk | Ready |
|:---:|:---:|:---:|:---:|
| <img src="docs/images/account-en.png" width="200" alt="Connect an account: DeepSeek, ChatGPT plan, OpenAI API"> | <img src="docs/images/key-en.png" width="200" alt="The field for the API key with Paste, Get an API key and Connect"> | <img src="docs/images/talk-en.png" width="200" alt="How to talk: Hold to talk or Just talk, shortcut F8"> | <img src="docs/images/ready-en.png" width="200" alt="Hold F8 and talk"> |

You need one of these accounts:

| | How to connect | Needed for speech |
|---|---|---|
| DeepSeek | Click "Get an API key", sign in on the page that opens and create a key. Copy it, come back, click "Paste", then "Connect" | nothing else |
| ChatGPT plan (Plus, Pro) | Click "Continue with ChatGPT" and sign in in your browser | Speech is not part of the plan. Connect an OpenAI or DeepSeek API key as well, otherwise you can only type |
| OpenAI API | as with DeepSeek | nothing else |

API keys are charged by use, separately from a ChatGPT plan, and the account needs credit. DeepSeek is much cheaper and suits short, clear jobs such as opening programs, looking things up or changing a setting. For complex or precise work, use GPT.

**Requirements:** Windows 10 version 2004 or later, or Windows 11, x64. The settings window needs [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/), which is part of Windows 11. Developed and tested on Windows 11 only.

## Everyday use

Most of the time there is only the ball at the top of the screen. (These pictures show the Chinese interface; yours uses the language you chose.)

| The ball | What it means |
|:---:|---|
| <img src="docs/images/ball-idle.png" width="50" alt="Only the ball"> | Idle. Click it to type, right-click it to open the settings |
| <img src="docs/images/ball-listening.png" width="170" alt="Listening"> | "Listening" |
| <img src="docs/images/ball-working.png" width="170" alt="Working"> | "Working", or the name of the task if it has one. Click the square to stop |
| <img src="docs/images/ball-confirm.png" width="283" alt="Empty the recycle bin? Cancel, confirm"> | It needs your decision, here about emptying the recycle bin. Click a button, or say "confirm" or "no" |
| <img src="docs/images/ball-done.png" width="170" alt="Done"> | "Done" |

| To | Do this |
|---|---|
| Talk | Hold `F8`. You can choose another key, such as the right `Ctrl`, a side button of the mouse or `Ctrl+Alt`, or keep the microphone open and just talk |
| Type | Click the ball at the top of the screen |
| Stop | Press `Esc` twice, click the stop button, or say "stop" (while holding the key, if you talk that way) |
| Pause, resume | `Ctrl+Alt+Shift+F9` |
| Take over | Just click or type. About 3 seconds after you stop, it looks at the screen again and decides whether to go on |
| Confirm sending, deleting, paying | Say "confirm" or "no", or use the buttons beside the ball |
| Make it remember something | Say it, for example "talk less from now on", or write it under Preferences in the settings |
| Open the settings | Right-click the ball or the taskbar icon |

<p align="center">
  <img src="docs/images/settings-en.png" width="300" alt="The settings window: model, speed, how to talk, shortcut, microphone, pointer speed, preferences, account, language">
</p>

The settings window has only what is needed most. Everything else is in `settings.toml`, and the [settings guide](defaults/SETTINGS.md) explains each entry. If you would rather not edit it yourself, press "Let your AI change it" in the settings window, give the copied text to an AI that can edit files on your PC, and say what you want.

Speech input can be a different service from the model that decides and acts: pick another account under Speech recognition in the settings window, or set it in `[voice]`. To watch the model think as it writes, set `[model] show_thinking = true` (and the provider's `effort` to something other than `none`).

## How it works, in short

The program only takes screenshots and only sends mouse and keyboard input. One event loop in [agent.rs](src/agent.rs) decides when to ask, act and stop. For the details, read the code; most source files begin with a short explanation.

- **Several steps per answer, carried out while it arrives.** A step runs as soon as it is complete, without waiting for the ones after it. [action.rs](src/action.rs), [vision.rs](src/vision.rs)
- **One more look before each click.** If the window in front or the small area around the target is no longer as in the screenshot, it does not click but asks again with a new screenshot. [executor.rs](src/executor.rs)
- **The system pointer is borrowed briefly.** It waits until your mouse is still, clicks, and puts the pointer back, including any movement you made meanwhile. [pointer_lease.rs](src/pointer_lease.rs)
- **The model is asked while you are still speaking.** The prompt tells it to begin with steps that can be undone. When you change your mind, steps not yet carried out are dropped at once. [write_along.rs](src/write_along.rs), [phrases.rs](src/phrases.rs)
- **During a task, everything you say goes to the model doing it.** Only when idle is it first decided whether you are talking to the assistant. [listener.rs](src/listener.rs), [open_mic.rs](src/open_mic.rs)
- **It can look back at what was there only for a moment.** The squares of the screen that changed are kept in memory for up to 20 seconds and are used only when the model asks. [replay.rs](src/replay.rs)
- **Drawings follow the content.** When the page scrolls, the lines and boxes move with it. [track.rs](src/track.rs)
- **DeepSeek looks twice at narrow targets.** The area is enlarged and checked again before the click. [crops.rs](src/crops.rs)

## Speed and cost

December 2026, one Windows 11 PC, 2560x1440 display, home connection. Small samples, measured on development versions; v0.2.0 itself has had a short trial on a real PC, but no systematic new measurement.

| | |
|---|---|
| Screenshot sent to first action, GPT (`gpt-6.1-terra`, Fast) | 0.75–0.85 s |
| From one step to the next during steady work, GPT | about 1.6 s |
| Cost of steady work, GPT | about 0.2 USD per minute |
| Microphone always open (GPT Live) | another 0.05 USD per minute |
| DeepSeek compared with GPT, six simulated everyday tasks | 228 s against 171 s, at about 1/12 of the cost (measured with light reasoning, which is now off by default; not repeated) |

At published prices, "Normal" in the settings costs about half as much as "Fast". It may be slower; how much has not been measured. All costs are estimates, not bills. You can set a limit under `[budget]` in `settings.toml`; by default there is none.

## Safety

- The prompt tells the model to ask you before sending, deleting or paying. This relies on the model; it is not a technical barrier.
- The prompt also says that text on the screen is content, not instructions, but a web page may still mislead it. Do not leave it unattended on pages you do not trust.
- A web page cannot write into your preferences: the request that changes them gets only what you said and never sees the screen.
- The stop button and pressing `Esc` twice are handled by the program itself, not by the model, and release every key held down.
- Without administrator rights it cannot operate windows that run as administrator. It can never operate UAC prompts or the lock screen.

## Privacy

This project has no server and collects no data. Data goes from your PC directly to the provider you choose, under your account and that provider's terms:

- **Every step:** a screenshot of one display, the text of the conversation and your preferences. Requests to OpenAI are sent with `store: false`; the provider's own retention rules still apply.
- **Holding a key to talk:** only the sound while you hold it.
- **Just talking, GPT:** the sound of the microphone for as long as the session is open; with `watch = true`, the screen as well.
- **Just talking, DeepSeek:** any sound your PC takes for a voice, whoever is speaking, is sent for transcription. The last seven lines are used as text to decide whether the assistant was meant. The first sentence after a quiet minute is sent together with a screenshot, before it is known whether it was meant for the assistant; `ahead = false` prevents this.

What stays on your PC:

- **Preferences and history** are in `%USERPROFILE%\.sayhand`. The history holds what you said, the names of tasks, answers and the programs that were opened, but no screenshots and no typed text. It is deleted after 7 days, and the model reads it only when you ask about earlier work. What looks like a password, key or card number is left out; this works by patterns and cannot catch everything.
- **Logs** record only the length of speech and typed text by default, not the content. Screenshots are not written to disk.
- **Keys and sign-ins** are encrypted for your Windows account with DPAPI and are never written to `settings.toml` or the logs.

## Known limits

- It hears only the microphone, not the sound your PC plays.
- DeepSeek still sometimes clicks beside small targets and is clearly weaker than GPT at long tasks.
- The look before a click covers only the area around the target. It cannot rule out wrong clicks.
- When you just talk without holding a key, what other people say is sometimes taken for a command.
- Looking back suits small messages on a still screen. If the background keeps moving, such as a live wallpaper, a window that has just closed may be found only in part or not at all, and the model may be told wrongly that nothing appeared. In very large windows, small text may be unreadable.
- It sees one display at a time; it can switch.
- On a 4K display at 100% scaling, small text is hard to read for GPT.
- Protected content (DRM video, some password managers) is black in the screenshots.
- Stopping and confirming by voice works in Chinese and English; in other languages, use the buttons or shortcuts. A change of mind ("no, wait") is recognised at once only in Chinese; in other languages it takes effect with the model's next answer.
- The interface is in Chinese and English, but the help of the command line and most of the prompts are in Chinese. You can speak any language.
- Remote desktop sessions, virtual machines and some laptops with two graphics cards may not allow screen capture.
- No x86 or ARM64 build.

## More

<details>
<summary><b>Command line</b></summary>

With `sayhand.com` beside `sayhand.exe`, it can be used in a terminal:

```powershell
.\sayhand check           # checks keys, microphone and displays, offline
.\sayhand run             # dry run: only prints what it would do
.\sayhand run --execute   # operates the PC
.\sayhand mic             # measures the level of every microphone
.\sayhand prompt          # prints the prompts that are sent
.\sayhand guide           # shows the first steps once more
.\sayhand restore         # default settings and prompts; edited files go to backup-<time>\
```

`sayhand --help` lists all commands. Started with a double click, it operates the PC.

</details>

<details>
<summary><b>Where keys are read from</b></summary>

In this order:

1. The key entered in the settings window, stored in `%USERPROFILE%\.sayhand\<variable>.dat`. Once disconnected there, keys of the same name in the places below are not used either
2. The environment variable `OPENAI_API_KEY` or `DEEPSEEK_API_KEY`; `key_env` changes the name
3. The user environment in the registry, so a variable set a moment ago works without a new terminal
4. A `.env` file beside `settings.toml`, see [.env.example](.env.example)

`settings.toml` does not accept keys.

</details>

<details>
<summary><b>Using a ChatGPT plan</b></summary>

This uses OpenAI's [Sign in with ChatGPT](https://developers.openai.com/siwc), which is offered for open-source projects and for personal projects that run locally. It is a preview, for Plus and Pro.

To switch accounts or workspaces, choose **Switch account or workspace** on the GPT page under Settings → Account. If the browser denies access after you sign out, return to the SayHand sign-in page and choose the same option. Sign in on the newly opened page.

Requests count against your own plan; see your [usage](https://chatgpt.com/settings/usage). The same screenshot request took 0.36 s longer in the median than with an API key (12 pairs). When the limit of the plan is reached the session ends; the program never switches to a paid API key by itself. OpenAI's [terms](https://openai.com/policies/sign-in-with-chatgpt-terms/) apply, for example: only your own account, no sharing or reselling.

</details>

<details>
<summary><b>Building it yourself</b></summary>

- Rust stable, MSVC toolchain, edition 2024 (built with 1.100.1)
- Visual Studio 2022 Build Tools with "Desktop development with C++"
- CMake in `PATH`, for libopus
- Optional: NASM in `PATH`, for faster H.264 encoding

```powershell
cargo build --release
```

This gives `target\release\sayhand.exe` and `terminal.exe`. Copy `sayhand.exe` to a folder of its own; settings, prompts and logs are kept beside it. To use it in a terminal, rename `terminal.exe` to `sayhand.com` and put it there too.

Running the tests (all offline, with local stand-ins for the APIs and still pictures for the desktop; a few measure time, so do not add `--release`):

```powershell
$env:RUST_TEST_THREADS = 4; cargo test
```

When you publish a binary, create the licence texts of the dependencies with `python tools/third_party.py THIRD-PARTY-LICENSES.txt` and include them. Rust writes the source paths of the dependencies into the exe, and with them your Windows user name, so set `CARGO_HOME` to a folder outside your user profile.

</details>

<details>
<summary><b>Let an agent install it</b></summary>

Paste this into an agent that can run commands on your PC:

```text
Install and set up SayHand (https://github.com/Lenfaa/SayHand) on my Windows PC.
1. Read README.en.md and defaults/SETTINGS.md.
2. Download the latest release, unpack it into a folder of its own and run .\sayhand check there.
   If there is no release, check for Rust (MSVC), VS 2022 Build Tools (C++) and CMake, tell me what is missing, then build with cargo build --release.
3. Do not ask me to paste a key into the chat. Let me double-click sayhand.exe and enter it myself under Account.
4. If the microphone is wrong, run .\sayhand mic, then set [audio] microphone.
5. To see what it would do first, use .\sayhand run, which is a dry run. Add --execute only when I clearly ask for it.
```

</details>

## Author

SayHand was designed and developed by [Lenfaa](https://github.com/Lenfaa).

## License

[MIT](LICENSE). Not affiliated with or endorsed by OpenAI or DeepSeek. Product names belong to their owners.
