<p align="center"><img src="lobo.png" width="96" alt=""></p>
<h1 align="center">Lup</h1>
<p align="center">One place to work with many AIs at once.</p>
<p align="center"><a href="https://github.com/imdaricky/lup/raw/main/Lup.zip"><b>Download Lup for Windows</b></a> · <a href="https://github.com/imdaricky/lup/raw/main/Mr-Lup.zip"><b>Download Mr. Lup</b></a> · <a href="README.es.md">En español</a></p>

> **Look, don't take.** The code is public so that you can check it is safe. You may not modify it, copy it or publish it, under this name or any other. [What you can and cannot do](PERMISSIONS.md)

![Lup running: a night dune in the wind, sand drifting and letters turning to dust when a request is sent](noche-viento.webp)

![Lup with several chats at once, each in its own panel](noche-mosaico.png)

**Many AIs, one window**
- **Claude, Codex, Copilot, Gemini, OpenCode, Grok and Antigravity,** with your own account in each one, with your key for OpenRouter, Anthropic, OpenAI and many more, or with a model on your computer. All the models are in one list, and each says how it's paid for.
- **Many chats at once, like on Arch.** Panels arrange themselves and you move between them with the keyboard, across three desktops. Always behind them, a night dune in the wind: it blows harder the more your AIs are working, and your mouse stirs the sand.
- **A chat that reads like a conversation:** what the AI does in between goes in one line, and you open it if you want to see it. Images show in the chat, and fill the window when you press them.
- **Your agents, live, next to the chat:** what each one is doing right now, with which model, and which one needs you. And a diagram of who sent whom.
- **Each AI in its own copy of the project.** They work at the same time, each on its own files and its own port; you compare what they did and keep the one you like best.

**When you're not there**
- **Close the window and they carry on.** The wolf next to the clock says how many are working and who needs you.
- **`/away`:** leave it a goal and go. It works on its own until it's done, within limits that Lup sets, and when you come back you can leave everything as it was.
- **It picks up where it left off** when your plan resets or after an unexpected shutdown, if you want it to.
- **Carry on from your phone,** with any AI and no accounts: point at a code and read, answer and give permission from the sofa, on your home network.

**Without losing anything**
- **Go back** to any of your messages, files included and with any AI, or continue from there in another chat.
- **Long chats carry on with a clean context:** the AI leaves itself a note and starts fresh with it, and you can go back.
- **Each project has a memory:** short notes that every chat starts with, whichever the AI. You write them, or say yes to the ones it suggests.
- **Find what was said** in any conversation, and go straight to that message.
- **It says whether what's left of your plan will last** at the pace you're going, and when it resets.

**You're in charge**
- **Review what an AI changed:** comment on the lines, send the comments together, remove what you don't want and push it.
- **Do you trust this folder?** It asks before opening one that brings things that start on their own. And a chat can be kept inside one folder.
- **Your system in one place:** each AI's instructions, the `.env`, permissions, MCP connections and skills, for everything or per project.

**And the rest, in the same window**
- **Code editor** with VS Code's shortcuts, tabs, and what changed in the margin. Select a piece and ask about it.
- **Search and replace in all files,** and if you change your mind, undo it all at once.
- **Terminal and git changes.**
- **In English and Spanish.** And fast: it's written in Rust and has no browser inside.

![The editor, with search results on one side and a question about some lines](noche-editor.png)

![What each AI changed in its copy, side by side](noche-comparar.png)

## How to open it
Download the zip, take the folder out wherever you like and open `Lup.exe`. Or from PowerShell, which also updates it:

```powershell
irm https://raw.githubusercontent.com/imdaricky/lup/main/instalar.ps1 | iex
```

After that, `lup .` opens it in the folder you're in. [What that script does](instalar.ps1), line by line.

The first time, Windows may say it doesn't recognize the program, because it has no paid signature: “More info” and “Run anyway”. Then choose a folder and an AI; the ones you don't have can be installed from Lup itself.

You need Windows 11. Everything it does, step by step, is in [the guide](GUIDE.md).

## Mr. Lup
The second edition: the same program, with another look, for learning cybersecurity with an AI that explains and leaves the doing to you.

![Mr. Lup when it starts: an ember-colored dune and an eclipse](brasa-inicio.png)

- **A chat that only explains:** it has no tools, so it can't touch anything on your computer.
- **It knows where you are:** your own machine, TryHackMe, Hack The Box, a CTF or an exam. Each place has its rules, and Mr. Lup turns off what isn't allowed there. In an exam, no AI answers.
- **A teacher that asks first,** gives you three hints, and the solution only if you ask for it.
- **Explain a command or an error, piece by piece,** without AI and without running it. And a Linux cheat sheet.
- **Your notes, taken by themselves:** what you run in the terminal, with the keys covered, ready for your class notes and to review after 1, 3, 7, 14 and 30 days.
- **Your lab, one click away:** it goes into your virtual machine over SSH. It doesn't attack or scan anything by itself.

It's for machines that are yours or that you have permission to use. To install it from PowerShell:

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/imdaricky/lup/main/instalar.ps1))) -MrLup
```

## What it keeps
Your chats and your preferences, on your computer. If you add a key, Windows keeps it, encrypted, and Lup doesn't. Showing on your Discord profile that you're using Lup is off: if you turn it on in Settings, it says which AI and how many chats; never which folder or what it's about.

## The code, in plain sight
You can read all of it, so that anyone can check what it does with their accounts and files. It's written in Rust. To build it unchanged and check it yourself you need Windows 11, [Rust](https://rustup.rs) and Visual Studio's C++ tools:

```sh
./compilar.sh run     # open it
./compilar.sh test    # the tests
```

Ideas and bugs, in Issues. Code from outside isn't accepted.

## License
[PolyForm Strict 1.0.0](LICENSE), with the permissions in [PERMISSIONS.md](PERMISSIONS.md): anyone can use the program, at work too. The [effects adapted from React Bits](src/efectos/LICENCIA-REACT-BITS.md), the fonts and other people's pieces keep their own: see [NOTICE](NOTICE).
