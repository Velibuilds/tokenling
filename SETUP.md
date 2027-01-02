# Setting up Tokening

About these steps: only the first three are needed. Everything after that is optional, and you can add it whenever you like.

| Step | What it gives you | Needed? |
|---|---|---|
| [1. Node.js and git](#1-nodejs-and-git) | What Tokening runs on | Yes |
| [2. Claude](#2-connect-claude) | The AI that does the work | Yes |
| [3. Tokening](#3-start-tokening) | The cards | Yes |
| [4. Your projects](#4-add-your-projects) | Something to work on | To build things |
| [5. Wispr Flow](#5-connect-wispr-flow) | Meetings turn into work | No |
| [6. Gmail and Google Calendar](#6-connect-gmail-and-google-calendar) | Email drafts and invites | No |
| [7. Voice calls](#7-voice-calls) | Talk instead of typing | No |
| [8. Your phone](#8-your-phone) | The cards in your pocket | No |
| [9. Documents](#9-documents) | Proposals, invoices, minutes | No |
| [10. WhatsApp](#10-whatsapp) | Messages, and chats that become work | No |
| [11. Your team](docs/team.md) | Shared project status and releases, in your own Postgres | No |

## 1. Node.js and git

**Windows**

1. Install [Node.js](https://nodejs.org) 22 or newer.
2. Install [Git for Windows](https://git-scm.com/downloads/win). The standard choices are fine.
3. Recommended: install [Rust](https://rustup.rs) and say yes to the Visual Studio build tools it asks for. Tokening then builds its small, light version. Without Rust it uses Electron, which does the same and needs about twice the memory.

**Mac**

1. Install [Node.js](https://nodejs.org) 22 or newer.
2. Open Terminal and run `xcode-select --install` to get git.

## 2. Connect Claude

You need a paid Claude plan, such as Pro or Max. The free plan doesn't include Claude Code. Tokening uses that subscription, so there is no API key to copy.

1. Install Claude Code.

   Windows, in PowerShell:

   ```powershell
   irm https://claude.ai/install.ps1 | iex
   ```

   Mac, in Terminal:

   ```bash
   curl -fsSL https://claude.ai/install.sh | bash
   ```

2. Open a new window of PowerShell or Terminal, type `claude` and press Enter. Your browser opens so you can sign in. In the Rust version you can skip this: start Tokening, click your name at the bottom left and press **Log in with Claude**.
3. Ask it something small, like "say hi". If it answers, Claude is connected. Close it with `/exit`.

If something is off, `claude doctor` tells you what.

**Using Codex instead?** Install [Codex](https://developers.openai.com/codex/cli), sign in, and pick it later under **My setup**, **The AI that does the work**. Google email drafts and calendar events still need Claude Code.

## 3. Start Tokening

1. Get the files. With git:

   ```bash
   git clone https://github.com/Velibuilds/tokening.git
   ```

   Tokening used to be called Tokenling. The old address still works, and a few folder and setting names still say so.

   Or press **Code**, **Download ZIP** on the GitHub page and unpack it.
2. Open the folder and double-click **Tokening.cmd** on Windows, or **Tokening.command** on a Mac. The first start builds or downloads what it needs, which takes a few minutes.
3. The window opens with the chat in the middle, your projects on the left and widgets on the right. Prefer separate cards on your desktop? Pick **Layout**, **Cards on the desktop** in the menu.

**Mac: "Tokening.command can't be opened"?** That happens with the ZIP, because macOS blocks downloaded scripts. Open **System Settings**, **Privacy & Security**, scroll down and press **Open Anyway**. A git clone doesn't have this.

**Where is the menu?** Right-click anywhere in Tokening. On a Mac you can also click the small orange face in the menu bar, and on Windows right-click it next to the clock. The rest of this guide calls that **the menu**.

**Try it with made-up work first:** pick **Demo work** in the menu. Pick it again to go back to your own.

Your settings, projects and work are kept in `C:\Everything Claude` on Windows and in `Everything Claude` in your home folder on a Mac. To keep them somewhere else, set the `EVERYTHING_CLAUDE` variable to that folder.

## 4. Add your projects

There are two ways:

- **They show up by themselves.** The projects you used Claude Code in last are already on the left. For another one, press **New project**: type a name to start fresh, or press **Use a folder you have**.
- **With [Orca](https://github.com/stablyai/orca) (optional, Electron version only).** Install it, open it once and add your projects there. Tokening finds it at the next start, and your agents run in Orca, where you can watch them.

A project has to be a git repository with at least one commit. If it also has a remote, such as GitHub, git must be able to push there: run `git push` in it once yourself to be sure.

**More than one GitHub account?** In the Rust version, sign in to each one with `gh auth login`. Every project then uses the account that can push to it, and you never have to switch.

**Check it:** type "what projects do you see?" to Everything.

> [!IMPORTANT]
> **Approve** puts finished work on the project's main branch. If your site goes live from main, Approve makes it live. The card says so before you press. Try it on a practice project first.

## 5. Connect Wispr Flow

[Wispr Flow](https://wisprflow.ai) writes down your meetings and calls, and Tokening turns what was agreed into tasks. There is no account to link and no key: both run on the same computer, and Tokening reads the finished notes from Wispr Flow's own folder. It never changes anything there.

1. Install Wispr Flow on this computer and sign in.
2. On a Mac, allow what it asks for: **Microphone**, and **System Audio Recording** so it can hear the other side.
3. In Tokening's menu, switch on **Take work from my meetings**. If it says **(Wispr Flow not found)**, open Wispr Flow once and look again.
4. Record a short test: in Wispr Flow open **Notetaker** and press **Start Notetaker**, or press `Win` + `Alt` + `M` on Windows, `Option` + `M` on a Mac. Say something like "I'll change the title on the web shop to Hello", using the name of one of your projects, and stop.
5. When Wispr Flow has finished the notes, Tokening reads them. Clear work starts by itself, and anything unsure becomes a question on the **Your yes** card.

Good to know:

- Only meetings that end after you switched it on are read.
- To record every call without thinking about it, turn on **Meeting detection** in Wispr Flow under Settings, Notetaker.
- Tell people you are recording, and ask if they are fine with it. The transcript goes to Claude to be read.
- **No Wispr Flow?** Put a text file with your notes or a transcript in `meetings/inbox` in the Everything Claude folder. It is read the same way.

## 6. Connect Gmail and Google Calendar

These are connected to your Claude account, not to Tokening.

1. Go to [claude.ai/customize/connectors](https://claude.ai/customize/connectors) and sign in with the same account you use in Claude Code.
2. Connect **Gmail**, **Google Calendar**, or both.
3. Open a new terminal, type `claude`, then `/mcp`. Both should be listed as connected.
4. **Calendar:** in Tokening's menu, open **My setup**, **Calendar for invites** and tick it. If it isn't there yet, close the menu and open it again after a few seconds.
5. **Gmail:** open `documents/brands/my-company.json` in the Everything Claude folder and add this line (see [step 9](#9-documents) if you don't have that folder yet):

   ```json
   "mail": "claude.ai Gmail"
   ```

Invites go out only after you press Approve. Emails become drafts in Gmail, and you press Send there yourself.

**Not listed?** Claude Code only shows these when you are signed in with your Claude subscription. If you set `ANTHROPIC_API_KEY` at some point, remove it, then run `/login` in Claude Code.

## 7. Voice calls

Press the round call button next to the message box, or `Ctrl` + `Alt` + `Space` on Windows, `Ctrl` + `Option` + `V` on a Mac. This starts Claude Code's own `/voice call`, in a terminal that stays out of sight. Press again to hang up.

1. The first time, Tokening shows a **Set up calls** button. Press it.
2. A terminal opens. Say yes when Claude asks if you trust the folder, and sign in if it asks. Then close it and press call again.
3. Allow the microphone. On a Mac it is under **System Settings**, **Privacy & Security**, **Microphone**. On Windows, look under **Settings**, **Privacy & security**, **Microphone**.

**"This Claude account doesn't have voice calls yet"?** Not every account has `/voice call`. To check, type `/voice call` in Claude Code yourself. If it says `Unknown mode`, your account doesn't have it, and only another account can help. **Set up calls** lets you sign in with one that does, just for calls.

## 8. Your phone

1. Install [Tailscale](https://tailscale.com/download) on this computer and on your phone, and sign in to the same account on both.
2. In Tokening's menu, open **Widgets**, **Phone and tablet**, and press **Switch it on**. The first time, Tailscale may open a page that asks you to allow HTTPS.
3. Scan the code with your phone and type the pairing number.

The page is only reachable from your own devices, never from the open internet. The computer has to be on and awake.

## 9. Documents

For proposals, quotes, invoices and minutes as PDFs.

1. Make sure Google Chrome is installed (on Windows, Edge works too). It makes the PDFs.
2. In the menu, open **My setup**, **My documents folder**. It makes a folder to start from and opens it.
3. Put your business name, address and email in `brands/my-company.json`.
4. For invoices, make a folder called `private` inside `documents`, and in it a file `my-company.json` with your bank details. Without them, invoices stay marked Draft and can't be approved.

   ```json
   { "pay": [["Bank", "Your bank"], ["IBAN", "Your IBAN"]] }
   ```

5. Say: "make a proposal for the bakery, 300 dollars for a new page".

Finished documents are in the `clients` folder and on the board, under **Documents**.

## 10. WhatsApp

- **Calls** you take on this computer come in through Wispr Flow (step 5).
- **Messages you send:** say "tell Omar on WhatsApp that the samples are ready". After your yes, WhatsApp opens with the words typed in, and you press Send. You need the WhatsApp app on this computer.
- **Chats that become work (Windows only):** keep WhatsApp notifications on, then tick a chat under **My setup**, **WhatsApp chats to read**. A chat shows up there after it has sent you a notification. This part is new and hasn't been tried much.

## 11. Social media (Content)

Posts go out through your own [Buffer](https://buffer.com) account, and the numbers of your posts come back the same way. Nobody's account comes with Tokening: you connect yours.

1. Make a Buffer account and connect your pages there, such as Instagram or LinkedIn.
2. Connect **Buffer** at [claude.ai/customize/connectors](https://claude.ai/customize/connectors), signed in with the same account you use in Claude Code.
3. In Tokening, open the channel **Content**. Under **Results**, press **Get the newest numbers** to see how your posts did. This only reads, and works without switching anything else on.
4. To have posts made too, add an account under **Accounts**, pick the matching Buffer account and switch it on. Nothing is posted before you press Approve.

Your accounts, numbers and posts stay in the Everything Claude folder on your computer, never in the code.

This needs the Rust version.

## Is everything connected?

| Try this | You should see |
|---|---|
| Type "hi" to Everything | An answer. If not, go to step 2 |
| "What projects do you see?" | Your projects. If not, step 4 |
| Open the menu | **Take work from my meetings** without "not found". If not, step 5 |
| Menu, My setup, Calendar for invites | Your calendar with a tick. If not, step 6 |
| Content, Results, **Get the newest numbers** | Your posts with their views. If not, step 11 |
| Click **Tasks** on the left | The board |

## What is different on a Mac

- The menu is also in the menu bar at the top. With the cards layout there is no icon in the Dock.
- The Music card shows Spotify and Apple Music. macOS may ask once whether Tokening (shown as Electron) may control them.
- With [Rust](https://rustup.rs) installed, Tokening builds and starts the Rust version. Without it, it runs on Electron. Nobody has tried the Rust version on a real Mac yet, so tell us how it goes. To go back to Electron, set the `TOKENLING_ELECTRON` variable to 1.
- WhatsApp chats can't be read, because macOS keeps notifications closed to other programs.
- The two glass looks blur your desktop on every Mac.
- `Ctrl` + `Option` + `E` shows or hides Tokening.

## If something doesn't work

| What happens | What to do |
|---|---|
| Nothing opens | Delete the `node_modules` folder and `rust/app/target`, and start again, so everything is made fresh |
| "Tokening is already open" | Quit the other one first, from its icon next to the clock. If another program uses port 4713, Tokening opens without the phone link: close that program, or set the `TOKENLING_PORT` variable to another number |
| You want the Electron version on Windows | Set the `TOKENLING_ELECTRON` variable to 1 and start Tokening |
| You are signed out of Claude | In the Rust version, click your name at the bottom left and press **Log in with Claude**. In the Electron version, type `claude` in a terminal. Tokening never sees your password |
| "Claude wasn't found on this computer" | Do step 2 again, then quit and start Tokening |
| Tokening is hidden | `Ctrl` + `Alt` + `E` on Windows, `Ctrl` + `Option` + `E` on a Mac |
| Approve says the push failed | Run `git push` in that project yourself once and sign in, then press **Try again** |
| Still stuck | [Open an issue](https://github.com/Velibuilds/tokening/issues) and say what you did and what you saw. Leave out names and private details |
