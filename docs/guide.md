# The Tokening guide

Everything Tokening does, in detail. New here? Start with the [README](../README.md) and the [setup guide](../SETUP.md).

- [Pick a look](#pick-a-look)
- [Pick a layout](#pick-a-layout)
- [Your own setup](#your-own-setup)
- [What happens to a task](#what-happens-to-a-task)
- [The board](#the-board)
- [One Claude, and channels behind it](#one-claude-and-channels-behind-it)
- [In the chat](#in-the-chat)
- [Suggestions](#suggestions)
- [Calls](#calls)
- [Meetings become work](#meetings-become-work)
- [WhatsApp](#whatsapp)
- [Calendar invites](#calendar-invites)
- [Documents wait for your yes](#documents-wait-for-your-yes)
- [One step follows the other](#one-step-follows-the-other)
- [Content](#content)
- [Two agents that keep going](#two-agents-that-keep-going)
- [New projects](#new-projects)
- [History and unfinished work](#history-and-unfinished-work)
- [Your team](#your-team)
- [With or without Orca](#with-or-without-orca)
- [The cards](#the-cards)
- [Meet Tokening](#meet-tokening)
- [Safety](#safety)
- [Phone and tablet](#phone-and-tablet)
- [The Rust version](#the-rust-version)
- [Tests](#tests)

## Pick a look

![The same card in the four looks: Pixel, Frosted glass, Liquid glass and Paper](looks.png)

Pick one in the right-click menu, under **My setup**, **Look**. The main window, the cards, the board and the phone page all follow right away. In the one window you can also click your name at the bottom left and press **Change the look**. On the phone, press your initials at the top.

The two glass looks blur the desktop behind the cards on a Mac and on Windows 11 (22H2 or newer). On older versions of Windows the cards are see-through without the blur. The colors and shapes of each look are in `src/looks.css`, if you want to make your own.

## Pick a layout

![The one-window layout: channels and projects on the left, the chat with Everything in the middle, widgets on the right](window.png)

- **One window** is the one it starts with. It puts it all in one place: the chat with Everything, your channels, projects and sessions in the sidebar, and the same widgets on the right. **Tasks** is the board, **Meetings** has the transcripts from Wispr Flow, with who said what, a search, and the work that came out of each one, and **Documents** is everything made for your clients. **Team** shows who works on which shared project and where each release stands. Click a project and write what you want done, and an agent takes it. Closing the window only puts it away: open it again from the icon by the clock, or the Dock on a Mac. If jobs are still running, Quit asks first.
- **Cards on the desktop** shows each widget as a card of its own, behind your other windows.

Switch any time in the right-click menu, under **Layout**. Both show the same work and the same chat.

`Ctrl` + `Alt` + `E` shows or hides the cards. Right-click any card to open others, choose screens, start with your computer, or quit. On a Mac, `Alt` is the `Option` key, calls start with `Ctrl` + `Option` + `V`, and the menu is in the menu bar too.

Add projects with **New project** on the left, or **Add a project folder** in the right-click menu. In the Electron version, projects from Orca show up too when it is installed.

## Your own setup

Right-click the card and open **My setup**. Your choices, projects and work are kept in your own folder, `C:\Everything Claude`, or `Everything Claude` in your home folder on a Mac (or the one in the `EVERYTHING_CLAUDE` variable), and never in this repository.

| Choice | What you can pick |
|---|---|
| The AI that does the work | Claude Code, or Codex if you prefer it. It uses the subscription you are signed in with, not an API key |
| Look | Pixel, Frosted glass, Liquid glass or Paper |
| Calendar for invites | The Google Calendars connected to your Claude. Without one, invites open in your own calendar app |
| WhatsApp chats to read | Only the chats you tick. None to begin with |
| My documents folder | Makes a plain starter folder for proposals, quotes, invoices, letters and minutes, for you to restyle |

`settings.json` in that folder holds the same choices, and a few more:

```json
{
  "agent": "codex",
  "calendars": { "Home": "claude.ai Google Calendar", "Work": "claude.ai Google Calendar 2" },
  "whatsapp": ["Name of a chat"]
}
```

`"agent": {"id": "claude", "model": "..."}` picks a model. Any other AI with a command works too, if it reads a question from standard input and prints the answer: `"agent": {"name": "My model", "command": ["ollama", "run", "some-model"]}`. It can talk, read meetings and write documents, but not change projects.

What each one can do:

| | Claude Code | Codex | Your own command |
|---|---|---|---|
| Talk, meetings, documents, invites, WhatsApp | Yes | Yes | Yes |
| Build and check projects | Yes, in Orca or without it | Yes, without Orca | No |
| Put events and email drafts in connected Google apps | Yes | Needs Claude Code as well | Needs Claude Code as well |
| Tried for real | Yes | Yes | Only with a stand-in |

## What happens to a task

Many jobs run at the same time: one agent for every two processors your computer has, at least four. Right-click, **Agents at the same time**, for another number or no limit. The rest wait their turn. More agents use up your Claude plan faster.

1. **A separate copy.** Tokening, or Orca if you use it, makes a copy of the project on its own branch. Your folder isn't touched, and unsaved changes aren't included.
2. **Build.** An agent reads the project's rules, makes a short plan and does the work.
3. **QA.** A fresh agent checks it against what you asked, then for quality. There is one round of fixes.
4. **Your yes.** Approve commits the work and puts it on your main branch online, so where a push to main goes live, this goes live. The card says so before you press. Change it sends your note back. No pushes nothing and keeps the work. In the Rust version you can add a short reason after a No to a job or an idea, and it is only kept and shown.
   - If main moved on in the meantime, the work is put on top of the newest version and checked again. If that changed the work, or the check finds something, you are asked again. If both changed the same place, an agent joins them first.
   - In the Rust version your one Approve still counts after an agent joined them, so the work goes out without asking twice. You are asked again only if the check finds a problem, if files you didn't approve changed, or if you asked for something else in the meantime.
   - It is never a forced push. If a project only takes pull requests, the work goes up on its own branch and you get the link.
   - Your own folder follows only when it is on main with no unsaved changes to its files.
   - If the commit or push fails, the job comes back here with the reason, and nothing is sent until you press **Try again**.
   - The Rust version picks the GitHub account by itself. Sign in to each one with `gh auth login`, and every project uses the one that can push to it. The account the rest of your computer uses doesn't change, and Git's credential manager isn't used.
   - In the Rust version, if the same work reaches the main version another way while the card waits, Tokening notices within a few minutes, closes the card and puts the job under Done.
   - In the Rust version, **Ask me again** on a job you said no to brings the same card back. Nothing is sent until you approve it.
5. **Afterwards.** With GitHub's `gh` signed in, Tokening follows the online build. If it fails, you get a card with **Undo**, which takes only this work back out. In the Rust version every finished job has **Undo**, also after a restart.

## The board

**Board** on the Everything card, "open the board", or the right-click menu opens a window with everything in columns. It keeps its size and place.

- **Work** goes from To do to Working, Checking, Your yes and Done. Type your own tasks into To do and drag them into order. Drop one on Working and an agent starts. Drop it back and the agent stops, with the words kept. Tasks that are yours alone can be ticked off by dropping them on Done.
- **Clients** goes from New to Offer sent, Accepted, Live and Paid. Drop a client where they are now and the next papers are prepared.
- **Documents** shows everything in your client folders, newest first: search, pick a client or a kind, and click to open the PDF, its email or its folder. Drafts that need your yes are on top, and files you add yourself show up too. A client's card lists their documents as well.
- Dropping never approves anything. A job dropped on Done opens with its details, and Approve is a button there.
- Every move is also a button on the card itself, for the keyboard. With channels, the row on top shows one part of the work only.

Your own list is `todo.json` in the Tokening folder.

## One Claude, and channels behind it

You talk to one Claude, by typing, by calling and on your phone. It is one chat that goes on after a restart. What you say while it is busy waits its turn.

Behind it are channels, one for each part of your work. "Make a channel for the web shop" makes one. Each has its own chat, notes and projects. The main Claude passes things on and tells you when a channel answers, so you can keep talking in the meantime. A channel can only read and start work, like the main one.

They live in `channels\<name>` in the Tokening folder: `channel.json` (`name`, `folders` for its projects, `brands` for the businesses it writes documents for), `memory.md` with its notes, and a `reference` folder for anything it should be able to look up.

## In the chat

- **Send more while it works.** Claude reads it after the step it is on and answers it all together. `Esc` or the stop button stops the answer. A message that is still waiting can be taken back.
- **What needs your yes** shows up in the chat too, with the same buttons as the widget. When Tokening isn't the window you are looking at, you get a notification. Switch those off in the right-click menu.
- **Files and pictures.** Drop them on the window, paste a picture, or use the plus. They are copied to the chat's own folder.
- **Speak instead of typing** with the microphone button, if you have [Wispr Flow](https://wisprflow.ai).
- **Keys.** `Ctrl` + `/` lists them (`Cmd` on a Mac): search, new chat, tasks, hide the sidebar. The up arrow brings your last message back.
- Point at a project or a channel to pin it to the top.

## Suggestions

After an answer, the empty message box shows in grey what you may want to say next. `Tab` puts it in the box, `Enter` sends it, and `Esc` takes it away.

## Calls

**Call**, or `Ctrl` + `Alt` + `Space`, starts Claude Code's own `/voice call`: Claude's real voice, in a terminal that stays out of sight. Press it again to hang up.

It knows your projects, jobs, documents and channels, and starts work the same way as in the chat. What it starts shows up in Tokening within a few seconds. What you both said shows in the chat during the call and stays there. Approving is still a button.

The first time, a **Set up calls** button shows up if something is missing. It opens a terminal where you trust the call folder, or sign in. Not every Claude account has `/voice call` yet. If yours doesn't, Tokening says so, and you can sign in there with one that does. That sign-in is for calls only, and your agents keep using the other one.

## Meetings become work

Right-click the card and switch on **Take work from my meetings**. It is off until you do, and only meetings that end after that are read. When [Wispr Flow](https://wisprflow.ai) finishes a meeting, or a call it recorded on this computer, such as a WhatsApp call, Claude reads the transcript and picks out the work agreed for your projects.

- Clear work goes down the pipeline by itself, with the words it came from.
- Anything unsure becomes a question on Your yes. So does everything that comes from a summary only, or whose words aren't in the transcript.
- A next meeting that was agreed with a day and a time becomes an invite on Your yes.
- When a client asks for a price for something new, a proposal is drafted.
- Calls, emails, invoices and other things a person has to do are left out.
- The Claude that reads the meeting has no tools at all. Nothing said in a meeting can commit or push: that still takes your Approve.

The transcript and the list of tasks are kept in `meetings` in the Tokening folder. Text files you put in `meetings\inbox`, such as notes or an exported WhatsApp chat, are read the same way. Transcripts are sent to Claude to be read, so tell the people you meet.

## WhatsApp

- **Calls** taken on this computer come in through Wispr Flow, like any meeting.
- **Messages to people.** "Tell Omar on WhatsApp that the samples are ready." The message waits on Your yes. **Open WhatsApp** opens the chat on your computer with the words typed in, and you press Send there. The number needs its country code the first time. After that the name is enough. A file can't be added this way.
- **Messages to you (Windows only).** With **Take work from my meetings** on, the chats you tick in My setup are read from the notifications Windows shows. When a chat has been quiet for five minutes, Claude looks for work in it. It only sees the other person's side, so it always asks you and never starts anything by itself. A chat that is muted, or open in front of you, sends no notification and isn't read. This part is new and has only been tried with made-up notifications.

Tokening doesn't sign in to WhatsApp or use an unofficial bot, because those can get your number banned.

## Calendar invites

"Set up a call with Lena tomorrow at three, lena@example.com." The invite waits on Your yes with the day, the time and every guest. Approve puts it in your Google Calendar and Google emails the guests. An address counts only if you said it or approved it before. If the connection drops, Tokening asks you to look first instead of sending it twice.

## Documents wait for your yes

With a `documents` folder in the Tokening folder, a finished meeting also gets its minutes drafted, and you can ask for the rest: "make a proposal for the bakery, 3,400 for the site". The PDF waits on Your yes, where you can read it, change it in your own words, approve it or drop it.

- The Claude that writes it has no tools. Quotes, document numbers, tax, email addresses and bank details are dropped if they aren't in the words it was given, and amounts that aren't there are pointed out.
- If something is missing, the PDF is marked Draft and can't be approved until you add it.
- Approve gives it its number and files the finished PDF, with a copy of its email next to it. Every draft and version stays in `papers\<id>`. Nothing is sent to anyone.
- **Folders.** `clients\<business>\<client>\<project>\Invoices`, and the same for minutes, proposals, quotes, agreements, changes, receipts, reminders, reports, handovers and letters. What belongs to no project goes in `General`. A new client gets a folder with the first document you approve. When a name is close to one you already have, the card asks which one it is. "Open Omar's invoices" opens the folder.
- **Numbers.** Counted on your own computer, for each business and year: `INV-2027-001`, `QUO-`, `PRO-`, `AGR-`, `CHG-` and `REC-`. A number is taken on Approve and never twice. If you keep numbers in a panel of your own, `"panel": "name"` in the sender's brand file takes them from there instead; see `src/panel.js`.
- **Email.** With `"mail": "claude.ai Gmail"` (the name of a Gmail connected to your Claude), Approve also puts an email to the client, with the PDF attached, in your Gmail drafts and opens it. If your folder has a `mail.js`, it dresses that email in the look of the document: it is run as `mail.js <document.json> --words <email.json> --out <folder>` and writes `<name>-mail.json` (`html`, `images`) and `<name>-mail.html`, which See email opens. Without it the email is plain text. You read the address and the words before you approve, and you press Send in Gmail yourself. The Claude run that does this may use one Gmail action: making a draft.

The folder is yours and isn't part of this repository. **My documents folder** in My setup makes a plain one to start from: put your name in `brands` and your bank details in `private`. It needs `make.js`, which is run as `make.js <document.json> --out <folder>`, writes a PDF with the same name, and prints `DRAFT, still needs: a, b` when something is missing. It also needs one example of each kind in `samples` (JSON with a `kind`) and a file per sender in `brands` (JSON with a `name`). Without the folder, all of this stays off.

## One step follows the other

These are fixed rules, not an AI deciding. Each step is prepared once and waits on Your yes.

| When this happens | This is prepared |
|---|---|
| A meeting ends | Minutes, the agreed work, the next invite, and a proposal if a client asked for one |
| "They accepted" | The agreement, the first invoice if part is due before the start, and a question for each part of the work |
| They accept a change | The extra work, and its price goes on the final invoice |
| All agreed work is live | The handover and the final invoice |
| An invoice is past its date | A reminder. In the Rust version another one a week later, four at most, and none after you say no |
| "They said no" (Rust version) | Nothing more is prepared. You can take it back |
| "They paid" | The receipt. No on the receipt takes the payment back off the record |

Invoices, receipts and reminders are worked out by the program, to the cent. No AI touches those amounts. Different currencies are never added together. Tokening can't see your bank or your inbox, so you tell it when a client accepts or pays.

## Content

The Rust version can keep your own social media going, in the channel **Content**. It is off until you switch it on there and add an account: how it speaks, what it posts about, its languages, days and time.

- **Topics.** Every two days, or as often as you choose, Claude looks on the web for what people in your field talk about. It can only search and read there. A topic stays only when its source really came up, and topics you had before are left out.
- **Posts.** For the next days it writes one post or carousel a day for each account, in that account's own voice, with the languages in turn. The notes in `memory.md` of the channel win over everything else. It is checked for invented percentages, long dashes and links that aren't yours, and then drawn in your design kit. When a week of posts waits for you, it stops making new ones.
- **Every language together.** An account can take one topic a day in all its languages, an hour apart. Each is written by itself, not translated, and has its own yes.
- **Your yes.** Every post waits on Your yes with all its pictures, the whole caption, the account and the time. **Approve** schedules it, **Change it** makes it again and asks again, **No** keeps it away.
- **Buffer.** After Approve it is scheduled through the [Buffer](https://buffer.com) app connected to your Claude. Pick the matching Buffer account once. Pictures are sent to Buffer's own upload address and nowhere else. A LinkedIn carousel goes out as one PDF made from the pictures you saw. Buffer's free plan holds ten scheduled posts at a time, so Tokening stops planning at ten. You can change that number, and pick the day it starts.
- **Stories.** An Instagram account can get a story with every post. When a post is scheduled, one story about the same topic is made for half an hour later. It waits on Your yes like everything else, and a No is the end of it.
- **Reels and videos.** Put clips in `footage\<name>`, or pick another folder for your clips, such as one that Google Drive keeps on this computer. Tokening only reads there. Every folder in it is one thing to cut, and it cuts three trial reels. The one you pick goes the same way as a post. Or all three go out as trial reels, a day apart: Instagram shows those to people who don't follow you first. A video with AI starts with a storyboard. Filming it in Google Flow uses your credits there, so that waits for your yes too, and the finished video is asked for again. After your yes it first reads the price and your balance in Flow. Set the most credits one video may use in **Accounts**, under **How it works**: up to there it films, and above it, without a limit, or when the price isn't clear, it stops and asks. The card says what was used. Every shot is started only once, and a character from your kit has to be in your Flow project, under its name, before a shot with it is made. What Claude can't film, you can make yourself: put the files in the folder on the card, and it puts the video together.
- **Results.** Views, people reached, watch time and likes of your pages, read from your own Buffer account at most once a day by itself, or when you press the button. You see which posts did well, compare reels, and note the DMs each one brought. It only reads there, and it works with the rest switched off. It starts when you open Results for the first time, and what it has read stays on your computer, so you can look back further than Buffer does.
- **Leads.** Keep who came from a post, and how far you are with them. "Add a lead", "make a post about ..." and "look up new topics" work in the chat as well.

Nothing is posted, scheduled, sent or paid without your press on Approve, and what goes out is compared with what you saw. If the text, a picture, the account or the time changed after that, nothing goes out and you are asked again. When the answer from Buffer gets lost, the post may be there already: it says so and never tries again by itself. A time that is over gets a new one, and needs a new yes. It never asks for a password or a key.

Everything is in `channels\content\pipeline` in the Tokening folder. What you take off the list moves to `removed` there.

## Two agents that keep going

Both are off until you switch them on under **Agents that keep going** in the right-click menu. Each looks once a day, when nothing else is running, and also when you ask: "check the web shop now", "what should we improve?"

- **The Improver** makes Tokening itself better. It reads which jobs failed, what the check agent found, what you changed or refused, and errors. Then it suggests at most three improvements.
- **The Caretaker** looks after your projects, one a day, starting with the one you used last. It leaves out a project that **Keep it growing** already looks after. It checks for work that isn't saved or pushed, old branches, the last online build and a missing README. Then it builds and opens the project out of sight at phone and desktop size, looks at the pictures, and suggests at most two improvements to the order, the steps or the look. It keeps to each project's own design.

They only read and suggest. An idea waits on Your yes with the reason and how it will be checked. **Start it** sends it down the same pipeline as any other task, so you are asked again before anything is pushed. What you refuse isn't suggested again, and with four ideas waiting they stop looking.

In `settings.json`, `"leave": ["D:\\Backup"]` lists folders the Caretaker must stay out of, and `"sites": {"Web shop": "https://example.com"}` gives it a page to open when a project can't start by itself.

## Keep it growing

For a channel with a code project, such as a web shop, Tokening can keep looking for the next useful thing by itself. Open the channel, press **Keep it growing** at the top, and switch it on. It is off until you do, and each channel has its own switch. Or just say it: "keep the web shop growing", "stop growing the bus app", "look at the web shop's market now".

It looks at most once a day, when nothing else is running. Two looks take turns:

- **The market.** What similar products offer that this one may not have yet. This look sees the web and nothing of yours: only a short description of the product, its web page and the similar products you named. Tokening writes the description itself, without names or numbers, and shows it on the page, where you can write your own. Every find needs a page that really came up. A second look, which sees the code and not the web, checks what is there already and makes the smallest first version out of it.
- **The code.** Slow pages, heavy downloads, repeated queries, code and packages nobody uses, old packages and missing tests. This look only reads the project and can't go online.

Each look brings at most two ideas, with the reason, the size and how it will be checked. What you refused or what is done already isn't suggested again, and with four ideas waiting it stops looking. Choose how work starts:

- **Ask me first.** Every idea waits on Your yes. This is how it begins.
- **Start small ones itself.** A small or medium idea starts as a normal job, one at a time. The next one waits until that job is over, so also until you have answered it. Big ones always ask first.

Either way the work ends at your **Approve**, like any other job. Nothing is pushed, published or paid without it. On your phone you can see it all, switch it on or off and press **Look now**. The other choices are made on the computer.

Looking at the market needs Claude Code. With Codex it looks at the code only. The choices are in the channel's `channel.json` under `"grow"`: `on`, `project`, `site`, `rivals`, `about` and `start` (`"ask"` or `"self"`). Folders under `"leave"` stay closed here too. What it found is in `agents\grow`.

## Repeating jobs

Some work has to come back: check the order form every Monday at 9, look for broken links every day. Open the channel of the project, press **Repeats** at the top and then **New one**. Or just say it in the chat: "check the order form every Monday at 9", "stop that check", "what repeats?". Once there is one, Everything has the tab too and shows all of them.

- **When.** Every few hours, every day at a time, or on the days you pick. The times are those of this computer's clock. A new one ends after three months, unless you choose another day, a number of rounds, or never.
- **Each round is a normal job**, with a plan, a builder and QA, and nothing is pushed without your **Approve**. When nothing needs changing it just ends, and the page shows what it found.
- **One at a time.** While a round is still going or waits for your yes, the next one is left out, and the page says so.
- **Tokening has to be open.** Of the rounds it missed, at most the newest one still runs, and only when that is less than 12 hours old.
- **It pauses itself** after three rounds in a row that stopped or got a No, and says why.

You can have 20. On your phone you see them, switch one on or off and press **Run now**. They are made and changed on the computer, or by asking in the chat. Nothing in a meeting, a WhatsApp message or a web page can make one. They are kept in `repeats.json`.

## New projects

"Make a new project for a candle shop and build a one-page site." Everything makes the folder next to your other projects, gives it git and a first version, and the work starts. Say where if you want it somewhere else. **New project** in the sidebar makes an empty one.

## History and unfinished work

- **History** has your old Claude Code chats from this computer, and what Claude remembered about each project. Search in all of them, open one, and press **Carry on from this**. To add chats from the Claude app, export your data there under Settings, Privacy, and pick the zip files with **Add chats from the Claude app**. Everything and the agents can look things up there too.
- **Unfinished work** lists unsaved files and copies with commits that never reached the main version, for each project. **Finish this** gives one to an agent. It works on a copy, so what you had stays as it is, and it ends at your **Approve** like any other job.

Claude Code's own files are only read. What was said is copied to `history` in the Tokening folder, with keys and passwords it recognizes taken out.

## Your team

This is optional. Everyone keeps their own Tokening, and the team shares one Postgres database, which someone has to set up first. The **Team** page is in the one window, on the computer only.

Nothing is shared until you press **Share with team** on a project. Then the team sees the project's name, your login name, its stage and how many jobs are under way or waiting. It also sees the releases people add, with their test results.

Your tasks, chats, meetings, documents, clients, approvals and code stay on your computer. Nobody can start, change or approve work on your computer from there.

The [team guide](team.md) has the setup.

## With or without Orca

The Rust version runs everything itself and doesn't use Orca.

Tokening runs the agents itself: each task gets its own copy and branch, one agent builds it, a fresh one checks it, and then it waits for your **Approve**. No terminal opens. In the one window, every job is a session you can open, add to or stop.

In the Electron version, with Claude Code and [Orca](https://github.com/stablyai/orca) installed, projects and agents come from Orca. Say the name of any project in Orca to work on it. A task gets its own copy and branch in Orca, one agent builds it, a fresh one checks it, and then it waits for your **Approve**. See [Safety](#safety) for what agents can and can't do.

To stop using Orca, untick **Run agents in Orca** in the right-click menu. Your Orca projects move into Tokening's own list, and jobs that were under way there go on in the same copy.

## The cards

Everything is the only card that is always there. It is the main Claude, and it sees all your work and channels. Press `Ctrl` + `Alt` + `Space` and say what you want, or type it: "fix the header on the web shop, and add a contact page to the bus app". It says back what it understood and the work starts. If another program has that shortcut, Tokening takes `Ctrl` + `Alt` + `T`; the card shows which one.

| Card | When | What it does |
|---|---|---|
| Everything | Always | Talk or type. Starts, changes and stops work, answers questions, opens the other cards |
| The pipeline | While anything moves | Every job is a bot that walks from Heard to Done. Click one to see its project or stop it. Work that was cut off by closing Tokening stays for a day with **Carry on** |
| Your yes | When something needs you | One approval at a time: Approve, Change it, No. Agents in Orca that asked you something show up here too |
| Board | When you ask | All work and clients in columns, to drag around |
| Channels | When you ask | A Claude for each part of your work. Read what was said there, or talk to it yourself |
| Clients | When you ask | Everyone you work for: how far each project is, what comes next and what is still to be paid |
| Usage | When you ask | Tokens, projects, activity, models, a focus timer and dice |
| Music | When you ask | Whatever Windows is playing. On a Mac, Spotify or Apple Music |
| Decisions | When you ask | What was decided, and whether jobs ran |
| Phone and tablet | When you ask | Pairs your own devices |

Approving is always a button. It can't be done by voice, because speech gets misheard and Approve sends work out. `Ctrl` + `Alt` + `E` brings everything to the front or hides it, and right-click opens a card without asking.

## Meet Tokening

It lives on the usage card. It sleeps until you use Claude Code, then grows through the day.

![Tokening from asleep to full](stages.png)

## Safety

- Agents can't push. Only your press on Approve does, and it goes to your main branch.
- Before an agent starts, Tokening puts rules in its copy that block committing, pushing, the usual publish commands, web browsing and connected apps such as email.
- To check work, agents can run a project's own build and tests. In the Rust version that includes `cargo build`, `cargo check`, `cargo test` and `cargo clippy`. It is the project's code running under your account.
- With Orca, everything else follows your Orca settings. Orca may start Claude Code with permission prompts off, and then an agent can run any other command your user account can. Only use projects you trust.
- Those rules are for Claude Code. Codex runs behind its own limits instead. It can only write in its copy, and git can't reach the internet from there, but on Windows other programs it runs can.
- In the Rust version every agent that works on a web project gets its own hidden Chrome or Edge, with an empty profile. It opens the project in the agent's own copy, at phone and desktop size, and closes with the agent. It only opens that project: pages elsewhere and your accounts stay out of reach. Fonts, styles, scripts and pictures can still load from the internet. It stays closed when the copy holds an `.env` file with real settings.
- The Caretaker runs a project's own build and start commands in a throwaway copy, without `.env` files and without your other environment variables. It is still that project's code running under your account, with internet. Leave out projects you don't trust.
- Agents you start in Orca yourself don't get these rules.
- Agents are blocked from reading `.env` and password files with their file tools, and a push is refused if it contains one, or if files changed after you were asked.
- Work taken from a meeting starts from what other people said. The agent gets a rewritten task and the quote, in the same separate copy and with the same rules.
- What you say, and the meetings, chats and files that are read, go to the AI you chose. Nothing is sent to the authors. There is no tracking. If you connect to a team, the status of projects you share and the releases you add go to your team's own database.

## Phone and tablet

![The page on a phone](phone.png)

The page only listens on your own computer. [Tailscale](https://tailscale.com) carries it to your other devices over a private, encrypted link, and it is never opened to the public internet. Each device is paired once with a code, and can be removed on the card.

The page shows what is going on now: talking to Claude, what needs your yes, the agents that are working, and every task on a board. Cards with nothing to say stay away.

In the Rust version the phone has its own layout, light or dark like the phone itself. The tabs at the bottom are your chat, your tasks and **Make**, where you start something in a project. Tap a task to open it as a card, and swipe to the next one. The button at the top left opens your channels, projects and sessions, and the laptop button shows the widgets. You can add files and answer what needs your yes. Meetings, documents, old chats and unfinished work stay on the computer. The Electron version shows the cards instead.

Talk to Claude is the same chat as the card on your computer, by typing or by calling. It starts, changes and stops work in any project. Approving is still a button. A call uses your phone's own voice typing, which may send audio to Google or Apple.

## The Rust version

On Windows, `Tokening.cmd` starts the Rust version when [Rust](https://rustup.rs) is installed. It does everything the Electron one does on the same folder, except for Orca, and takes about half the memory. New things are made for this version only, such as the hidden browser for every agent, logging in with Claude from the window, and renaming or removing projects and channels.

- `rust/engine` does the work: tasks, documents, meetings, calls, the phone link.
- `rust/app` is the window, made with Tauri. It shows the same pages from `src/`.

Your widgets, paired phones and meeting choice come along the first time. Only one of the two can be open at a time.

`Tokening.command` does the same on a Mac: with Rust installed it builds and starts the Rust version, and otherwise the Electron one. The Rust version passes the compiler for a Mac, but nobody has run it on one yet. If it gives you trouble, set the `TOKENLING_ELECTRON` variable to 1 and start Tokening again.

## Tests

`npm test` runs the folder rules and the whole task flow against real git, with a stand-in for Claude Code. One of the parts needs Linux or macOS. The scripts in `rust/test` run the same steps on the Rust engine and the Electron one and compare every answer and file. `rust/test/grow.js` and `rust/test/repeat.js` check Keep it growing and the repeating jobs with the real engine, the real pages and a stand-in for Claude Code. `rust/test/window.js` opens the real Rust window on made-up work and goes through every page at three sizes (Windows only). `node test/mac.app.js` starts the real app on a Mac and takes pictures.
