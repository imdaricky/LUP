# Lup and Mr. Lup

*[En español](LEEME.md)*

A place of your own to work with many AIs at once, instead of VS Code. It's a Windows program written in Rust.

There are two editions of the same program: **Lup**, for working, and **Mr. Lup**, for learning cybersecurity. Inside they are the same, with the same AIs and the same chats; what changes is the look and where each one keeps its things, so that one never touches the other's. Mr. Lup also has the class and the lab: they're [further down](#mr-lup-for-learning).

**To open it:** `Lup.exe`, in this folder. If you installed it from PowerShell, `lup .` opens it in the folder you're in.

## What it does
- **Chats.** Each conversation with an AI is a chat. You can have several open, side by side, and send the same thing to several AIs at once.
- **Panels arrange themselves,** as on an Arch desktop: the first takes up everything, the second goes next to it and the following ones split the space. `Alt` and the arrows take you from one to another, adding `Shift` moves them, and `Alt F` enlarges the one in front of you. There are **three desktops**, at the top, “1 2 3”: `Alt 1`, `Alt 2` and `Alt 3`; on one you aren't looking at, a blue line says whether someone is working or waiting for you. What's on each one is still there when you open Lup again.
- **Always night in the background.** A dune in the moonlight, with clouds, stars and the sand the wind carries off. Lup doesn't cover it with boxes: what you read goes on top. It stops if the window is behind another one, or if animations are off in Windows. With the “White” theme the background is plain.
- **Each AI in its own copy of the project.** If you start with several in a folder that uses git, each one works in a copy of its own, made from how your folder is at that moment: it changes its files, not yours or anyone else's. “Compare”, at the top of its chat, shows them together, and “Keep this one” brings its changes to your folder without saving them in git. You can undo it or swap it for another, and whatever was done in your folder afterwards stays. If something clashes with what you did in the meantime, nothing is touched and it tells you which files they are. If a file can't be read because another program has it, it tells you which and goes on with the rest. Copies stay until you remove them, and it tells you first what would be lost. You can also ask for one with a single AI, and turn it off with several: it's the switch under the box.
  - **With whatever it needs to run.** Git doesn't track the project's keys (`.env`), so the copy comes without them. Under that switch there's another, “With your keys”, remembered for each project and off by default. And if the project has a `.worktreeinclude` list, written like a `.gitignore`, whatever it says goes too. What the AI changes in those files stays in its copy.
  - **And its own port.** Each copy has one, always the same, in `LUP_PORT` and `PORT`: that way two AIs try out their website at once without getting in each other's way.
- **The wolf takes you back to the start.** Press it, at the top left, and the screen for starting a chat comes up over whatever you have. Everything underneath carries on, including what's running: `Esc` takes you back.
- **It lets you know.** If an AI needs permission or finishes, it says so next to its chat, “is waiting for you” shows at the top and, if you're in another program, Windows notifies you. `Ctrl J` takes you to the one that's waiting.
- **It shows the agents Claude launches.** In a wide chat they appear on the right: a thread comes down from the AI to each one, and it becomes the crest of a dune that moves forward while it works and flattens out when it's done. Below it, its task, what it's doing right now, with which model and for how long. In a narrow chat it's one row each, above the box. Press one to open everything it has done, and you can stop that one and not the others. Commands left running in the background show up the same way. With many, the ones that have finished are gathered into one line. If one asks for permission it turns blue, and the request says whose it is. The chat doesn't say it has finished while any of them is still working.
- **A diagram of who sends whom, live.** It's in the chat itself: at the top, “Chat” and “Diagram”. Right at the top, the AI in charge, with its logo, its model and how hard it thinks; an arrow goes from it to each agent, grouped by what they do: research, plan, code, test, review. A light runs along the arrow of the one that's working, and the one asking you for permission turns blue. Press one to see what it has done, and meanwhile you can keep writing below. With only a few they come in one column, without categories.
- **The chat reads like a conversation.** What the AI does between one answer and the next goes in a single line, “Read 3 files and ran a command”, which opens when you press it: changes in color, with what was removed and added; commands, with what they answered and whether they failed; web searches, with their pages; and images, shown. The images you send appear in your message.
- **The wolf helps you, if you want it to.** In Settings or with `Ctrl K`. What uses your plan without you pressing anything comes turned off, except the next message; it runs on the model you choose from your Claude account and tells you what it uses. What the model is told in each case can be read and changed, and anything that looks like a key is covered before it's sent.
  - **Clear titles:** gives each chat a name that makes sense, from what was said: Claude's or all of them, including the ones you already had. One you set yourself is never touched.
  - **Catching you up:** if you go back to a chat that has done a lot, or that you left hours ago, a button appears. Press it and it tells you what you asked for, what's done, what's left and what's your turn.
  - **Tidying up what you write:** from twenty words on, “Tidy up” appears under the box, and `Ctrl E` works too. It makes it clearer right there, without sending it or adding anything, and “Back to mine” brings yours back. If a file, a number or a link gets lost, it leaves yours alone and tells you which. If it thinks another model would do better, it offers it next to it: that holds for this chat, and the next one starts with yours.
  - **The next message:** when it finishes, Claude leaves in grey what it thinks you'll ask next. `Tab` puts it in, `Esc` removes it, and it's never sent by itself. It uses a little of your plan on each message, and you can turn it off right there. With a pay-as-you-go key it doesn't appear.
  - **List of steps:** Claude keeps its own, and it shows as “3 of 7”.

  Each thing is offered once, when it would come in handy; if you say no, it doesn't come back.
- **It says how full each chat is.** The line you write on fills up, and the percentage is below it: what the AI reads again with every message. From 40% it turns blue and says it's better to start over. Press it to see the numbers, start over right there or ask it to summarize and continue, and choose when it warns you. A line is left where it started over. It only shows with the AIs that say it.
- **Going back.** When you hover over one of your messages, “Go back here” shows which files would go back to how they were and what can't be undone, and touches nothing until you choose. It works with every AI, and also covers what console commands changed. You can go back with a note: what was tried, what failed and what to avoid. What you changed yourself isn't overwritten without telling you, and it can be undone until you send something. “Continue from here in another chat” tries another way next to it, without touching the first. What was said before a summary or before starting over can always be read, in a fainter color, because the AI no longer remembers it.
- **Close the window and they carry on.** If any of them is working, Lup asks: carry on without the window, or close everything. The wolf stays next to the Windows clock, with how many are working and who needs you; press it and the window comes back as it was, and “Quit” says what would stop. You choose it in Settings, “When you are away”.
  - **`/away` and a goal:** you leave and the AI carries on alone until it's done. First, how the folder is gets saved. When it says it has finished, it's made to check again. At most, fifteen rounds or four hours. It changes files in its folder and runs simple commands; publishing things, deleting branches, throwing work away, leaving the folder or opening keys gets a no, and it's noted down. When you come back you read what it did, and you can leave everything as it was. How far that goes with each AI is said before you leave.
  - **When your plan runs out** it can wait for the reset, if it's less than six hours away, and carry on by itself. **If Lup or Windows closes suddenly,** the chat offers “Continue”. Doing it without asking is chosen in the same place, and is off by default.
  - **Idle chats go to sleep:** they free the memory and wake up when you write to them.
- **Long chats carry on with a clean context.** From half of what fits, the AI writes a note with what matters and continues in another conversation that starts with it. In Settings you choose whether that happens by itself, asking first or never. “See the note” shows it and “Go back” brings back the earlier conversation, which is kept whole. It doesn't clean up while something is still running in the background. Next to the percentage, “Cache 93%” says how much of what it read was already stored, with the AIs that say it: that way each message uses much less.
- **Each project's memory.** Short notes that hold for all its chats and copies, whichever the AI: “tests are run with…”, “this isn't to be touched”. You write them, or the AI suggests one and you say yes. Each chat starts with six at most, and they can all be seen, changed and deleted with `/memoria`. Anything that looks like a key isn't saved.
- **“Do you trust this folder?”** It comes up before opening one that brings things that start on their own, like hooks, connections or git commands, and says which. Until you answer, no AI opens in it.
- **Keeping a chat inside one folder.** With `/encierra src`, whatever it wants to change outside is denied by itself, and it's told why. For console commands it always asks, because there's no knowing where they write: it's a warning, not a barrier. `/suelta` removes it.
- **Images are shown.** The ones you send, the ones the AI makes or reads and the ones it mentions from the project appear small in the chat. Press one and it fills the window: the wheel zooms, dragging moves it, the arrows go to another, and you can copy or save it. An answer never downloads images from the internet on its own.
- **Just the chat.** `/foco` or `Alt C` take away everything around it and leave it in the middle of the night. Once more, or `Esc`, and it all comes back.
- **You can see what's going on.** A step longer than five seconds says how long it's been, and what you write meanwhile says when it will be read. At the end there's a one-line receipt, with what it changed, read and ran, which opens with the names. The time of each message shows when you hover over it.
- **Where you left off.** When you choose a project you've already started, four lines come up: continue the last chat, what isn't saved in git, what was left halfway or start afresh.
- **Lup on your phone.** In Settings or with `Ctrl K`. Turn it on, a code appears, point your camera at it and carry on with your chats in the phone's browser, with any AI and no accounts. You can read, write, stop, start a chat and give permission by pressing and holding; anything delicate or that touches a `.env` is still decided on the computer. It's off every time Lup opens, it only answers on your home network, each phone has its own key and it's turned off with one tap at the top. The first time, Windows asks whether it may use the network: private networks only.
  - **Away from home, with Claude.** In its chats, the phone button, next to send, turns on what Claude calls “Remote Control”: a code appears, you point your camera at it and carry on with the same chat in the Claude app, with your account. What you write there shows up here. The work is done on this computer, which doesn't go to sleep while you follow it; closing Lup turns it off.
- **Your system.** In Settings or with `Ctrl K`: what your AIs read before starting, in one window, for everything or just for one project.
  - **Instructions:** the `CLAUDE.md`, the `AGENTS.md` or whichever each one uses, to open it, create it or have them all read the same. Before writing to several files it shows you how they'll look.
  - **Variables:** the ones in the `.env`, covered. It warns you if git is saving it, and fixes it.
  - **Permissions** you've already given Claude, in plain sentences, so you can remove the ones you don't want.
  - **Connections (MCP)** of each AI: add, turn off, remove and see which one fails.
  - **What they know how to do:** skills, commands, agents, hooks and scripts. If you're missing one, describe it in a sentence and it leaves the request ready for the AI you choose; it isn't sent by itself.
- **Write to it while it works.** With `Enter` the message goes out at once: Claude and Codex read it without stopping, when they finish the step they're on, and it enters the conversation right there. With `Ctrl Enter` they drop what they're doing and answer now; with nothing written, it hurries the one that's waiting. With Claude, while it hasn't read it, you can take it back with the cross. The others only read when they finish, and Lup says so; with them, `Ctrl Enter` stops them and they answer. A command, like `/compact`, always waits until the end.
- **Permissions with what will change in front of you.** `Ctrl Enter` allows, `Esc` says no. The ones Claude marks as delicate, like touching your programs' settings, ask you to hold the button, so they don't slip through with a key press.
- **Review what it changed.** When it finishes, the chat says how many files it touched and takes you to them: just its last turn, or everything. You can leave a comment on one line or several, and they're all sent together. A piece can be removed or staged on its own, and removing it can be undone. You can also commit from there and push the branch to GitHub: it says first where it's going, and never overwrites what's there. Comments you haven't sent are still there when you open Lup again.
- **“Never asks” means just that.** Whether you choose it at the start or halfway through a chat, no permission comes up again, and the one on screen is answered by itself. It only stops if a command is about to wipe a disk or your whole user folder, or if the AI gives you several things to choose from.
- **`/` and `@` bring up a list where you're writing.** `/`, at the beginning, brings everything: the AI, the model and how much freedom you give it, another chat, a terminal or the changes, and then the project's commands, that AI's and yours. Names work too: `/opus` changes the model, `/plan` the mode and `/codex` continues with Codex in another chat. `@`, anywhere, mentions an agent, a folder or a file; when starting a chat, also which AI. Move with the arrows or the mouse, choose with `Enter` or `Tab` and dismiss it with `Esc`. The file you mention stays as a single piece, with its icon: press it to open it, and `Backspace` removes it whole.
- **What you already wrote isn't written twice.** If you start the same way as in another message of that project, how it went on appears in grey: `Tab` puts it all in and `Ctrl →`, one word. With the box empty, the arrows bring back your earlier messages. No AI reads it, and nothing that looks like a key comes up.
- **Find what was said.** `Ctrl K` also searches inside conversations, the ones here and the ones you had with Claude in your folders. Type two letters or more: below the chats and files you get each message that says it, whose it is and when. Accents don't matter, and with several words they all have to be in the same message. Choose one and the conversation opens right there, with the message lit for a moment.
- **Everything can be copied.** Drag the mouse over any text, even from one message to another, and `Ctrl C`; the right button copies a message or the whole conversation. In a terminal, if the program takes over the mouse, drag while holding `Shift`.
- **Search and replace in all files.** With `Ctrl Shift F`, in the bar on the left, and what was found is still there when you come back. It doesn't look at what git doesn't track. Before changing anything it says how many there are and in which files, each with what's removed and what's added, and you can take out the ones you don't want. It doesn't touch what you have open and unsaved or what has changed since you searched, and tells you which they are. “Undo” leaves each file as it was, if nobody has touched it afterwards.
- **The editor has VS Code's keys,** and next to each line number you can see what changed since the last git save: a blue bar on what's new, dots on what changed and a notch where something is missing.
- **Ask about a piece of code.** Select it and press `Ctrl Shift L`, or the right button: it's mentioned in the box of that folder's last chat, with its lines, and you write the rest. And the other way round: if an AI mentions `theme.rs:42`, pressing it opens the file at that line.
- **Files, search, editor, terminal and git changes,** in the same window.
- **Files are created, renamed and deleted from their list,** with the right button or the two buttons at the top. The name is typed in place, and `web/styles/base.css` works: it creates the folders that are missing. If it can't be done, it says so as you type. Deleting always goes to the Windows Recycle Bin, and it asks first; where there's no Recycle Bin, it doesn't delete. What git doesn't track, like `.env` or `node_modules`, is dimmed and goes last.
- **Several files in the same panel, with tabs.** One click opens the file in passing, with its name in italics, and the next one takes its place. With a double click, or as soon as you type in it, it stays. `Ctrl` and click opens it alongside.
- **It remembers everything:** when you open it, the same chats are in the same place, conversations go on where they were and what you had written without sending is still in its box. The ones you already had with Claude in VS Code show up too: to continue one here, close it there first, since two programs at once would overwrite each other.
- **It can show on Discord,** if you have it open: which AI you're with, how many chats are running, since when, and a button to get Lup, which only others see. Never which folder or what it's about. It's off until you turn it on in Settings, “Show it on Discord”.
- **In English or Spanish.** In Settings, “Language”. It starts in the language Windows has.

## With which AI
Claude, Codex, Copilot, OpenCode, Grok, Gemini and Antigravity. They all talk in Lup's chats: none of them opens in a terminal.

**Connecting them.** In “Your AIs”, from Settings or `Ctrl K`, each one has a single button: it's installed, your browser opens so you can sign in with your account and it's ready, and a drawn path says how far along it is. If a chat still needs you to sign in, the same thing shows up there, and what you had written is sent by itself at the end. Your passwords don't go through Lup.

**With your own key.** In “Keys and providers”, from Settings or `Ctrl K`, you add the one from OpenRouter, Anthropic, OpenAI or any other, including one running on your computer, and its models show up when choosing. Windows keeps it, encrypted, in its Credential Manager: there's none in Lup's files, and only its last four characters are shown. Your subscription is always the usual choice. A key is pay-per-use, so it's only used if you choose it, and while it's used the chat says “Pay-per-use”; the next chat goes back to your account.

**Which model and how hard it thinks.** When you start, each AI you choose has its model next to it: press it and the list comes up. In a chat it's the button below, “Claude, Opus 5.6”, and from there you can also continue with another AI in another chat alongside. What you choose when starting is remembered for next time; what you change in a chat is only for that chat. Below the models is the slider, from Low to Max: drag it, press it or move it with the arrows, and the harder it thinks, the more strands it has.

Each AI says which models show up. If one has just come out and isn't there, its program almost always needs updating: Lup checks whether there's a new version and offers it in that same list. With Antigravity, Google decides.

**What you've used.** At the bottom left, for each AI, the tightest limit of your plan, how long until it resets and whether it will last at this pace: “Enough”, “Just enough” or “Not enough”. Press it to see all the limits, with the day and time they go back to zero and where you'd end up; if it won't last, what time it runs out. It's worked out from what you've used since the last reset, so at the start of each period it waits a little before saying so. Only with the ones that say it.

## Mr. Lup, for learning
Everything above, and also the class, with `Ctrl Shift A`, `/clase` or `Ctrl K`:

- **Where you are.** It asks the first time and you change it at the top: your own machine, TryHackMe, Hack The Box, a CTF or an exam. Each one allows some things and not others, and Mr. Lup turns off what doesn't belong. In an exam no AI answers, not even one on your computer, and nothing is noted down. The rules are set by each place: always check them.
- **“Only explains”.** A chat with Claude that opens without tools, without automatic commands and without connections: it can't touch your computer even if it wanted to. It's only possible with Claude, because we don't know how to take them away from the others.
- **The teacher.** It first asks what you've tried, gives three hints, from less to more, and the solution only if you ask. It's noted down how many you asked for.
- **Explain a command or an error.** Paste it and it comes out in pieces: what each thing is and what it does. Without AI and without running it.
- **Your notes.** Each command you run in the terminal is noted down by itself, with its time and its result, and with the keys covered. Mark the ones that matter and you get the class notes, in a file that opens with anything. You can stop it whenever you like.
- **Review.** The commands you marked come back after 1, 3, 7, 14 and 30 days, to see whether you remember them.
- **The Linux cheat sheet,** with what the first classes cover, and **twenty minutes offline:** no AI answers until they're up.
- **The lab.** Write down your virtual machine: its IP, the user, what you may touch and who gives you permission. With one click, the terminal goes into it over SSH. `ssh` asks for the password and you type it: Mr. Lup doesn't keep it. It doesn't attack or scan anything by itself.

It's for machines that are yours or that you have written permission to use.

## Keys
| Key | What it does |
|---|---|
| `Ctrl K` | Search for a chat, a file or something that was said, or do something |
| `Ctrl P` | Search for a file; `theme.rs:42` opens it at that line |
| `Ctrl Shift F` | Search in all files |
| `Enter`, `Ctrl Enter` | In a chat, send; and, if it's working, make it drop that and answer now |
| `Esc` | Close whatever is open. If nothing is, twice in a row stops the AI or says no to what it asks |
| `Ctrl E` | Tidy up what you've written |
| `Ctrl N` | New chat |
| `Alt Home` | Back to the start, like pressing the wolf |
| `Ctrl 1` to `Ctrl 9` | When starting, add or remove each AI |
| `Alt 1`, `Alt 2`, `Alt 3` | Go to that desktop; with `Shift`, send the panel there |
| `Alt` and arrow | Go to the panel on that side; with `Shift`, move it |
| `Alt F`, `F11` | Enlarge the panel, or see them all again |
| `Alt Enter`, `Alt Q` | New chat alongside, and close the panel |
| `Ctrl J` | Go to whoever is waiting for you |
| `Ctrl Shift T` | New terminal |
| `Ctrl Shift G` | See the changes; with the message written, `Ctrl Enter` commits them |
| `Ctrl 1` to `Ctrl 9`, `Ctrl Tab` | Go to another panel |
| `Ctrl Alt` and arrow | Move the panel |
| `Ctrl PgDn`, `Ctrl PgUp` | Go to another tab in the panel |
| `Ctrl W` | Close the tab or, if there are no more, the panel (the chat stays in the list) |
| `F2`, `Delete` | In the file list, rename and delete. The arrows move through it and `Enter` opens |
| `Ctrl B` | Show or hide the list |
| `Ctrl +`, `Ctrl -` | Text size |

Inside a terminal, the `Ctrl` ones belong to the terminal: add Shift.

And in a file:

| Key | What it does |
|---|---|
| `Ctrl S` | Save |
| `Ctrl F`, `Ctrl H` | Search in the file, and replace |
| `Ctrl G` | Go to a line |
| `Ctrl Ç` or `Ctrl Shift 7` | Comment, or uncomment |
| `Alt` and arrow | Move the line up or down; with Shift, duplicate it |
| `Ctrl L`, `Ctrl Shift K` | Select the line, and delete it |
| `Ctrl D` | Also select the next one that's the same |
| `Ctrl Alt` and up or down arrow | Another cursor |
| `Ctrl Shift L` | Ask about the selection |

## Where it keeps things
In `%APPDATA%\Lup`: the list of chats, where each one was, what you have written without sending, your preferences and the commands each AI has in each folder. Claude still keeps its own conversations where it always has: to search them quickly, Lup only notes in `lo-dicho.json` where in the file each message is, not what it says. Anyone who used it when it was called Llop will find everything the same: the first time it opens, it copies what was in `%APPDATA%\Llop` and deletes nothing.

Project copies go in `%LOCALAPPDATA%\Lup\copias`, each on its own git branch, `lup/…`, and the list of them in `copias.json`, next to the rest. They don't include what git doesn't track, like `node_modules`; keys, only if you ask. What was in your folder before you kept one is saved in the project's `.git/lup` until you remove it. If Lup closed halfway through taking something, what was set aside then is never removed by itself.
