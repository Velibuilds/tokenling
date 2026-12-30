<p align="center"><img src="docs/banner.png" alt="Tokenling. Your coding agents do the work. You say yes."></p>

<p align="center">
  <a href="https://github.com/velibuilds/tokenling/actions/workflows/check.yml"><img src="https://github.com/velibuilds/tokenling/actions/workflows/check.yml/badge.svg" alt="Check and build"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-d97757" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-b85c3a" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/status-early-6e6c64" alt="Early version">
</p>

<p align="center">
  <a href="#start">Start</a> ·
  <a href="#the-cards">The cards</a> ·
  <a href="#what-happens-to-a-task">How a task works</a> ·
  <a href="#safety">Safety</a> ·
  <a href="#phone-and-tablet">Phone</a> ·
  <a href="#the-rust-version">Rust</a>
</p>

Tokenling puts pixel cards on your Windows desktop. Type a task on a project card and Claude Code agents plan it, build it and check it. Nothing is committed or pushed until you press **Approve**, on your PC or your phone.

![The cards on a desktop](docs/desktop.png)

## Meet Tokenling

It lives on the usage card. It sleeps until you use Claude Code, then grows through the day.

![Tokenling from asleep to full](docs/stages.png)

> [!WARNING]
> This is an early version. It has been tested on Linux with practice projects, and not yet thoroughly on Windows. Try it first on a project that is already pushed somewhere safe.

## Start

You need Windows 10 or 11, [Node.js](https://nodejs.org) 22 or newer, git, and [Claude Code](https://claude.com/claude-code) signed in.

1. Download or clone this repository.
2. Double-click `Tokenling.cmd`. The first start downloads Electron.
3. Press **See demo** to see it with made-up work.

`Ctrl` + `Alt` + `E` shows or hides the cards. Right-click any card to choose cards and screens, start with Windows, or quit.

## The cards

| Card | What it does |
|---|---|
| Claude | Ask Claude Code or hand it work and watch each step on the card, pick a project, start a voice call in the Claude app |
| Music | Whatever Windows is playing |
| The work | Agents and Claude Code chats that are busy now |
| Your yes | One approval at a time: Approve, Change it, No |
| Decisions | What was decided, and whether jobs ran |
| Usage | Tokens, projects, activity, models, a focus timer and dice |
| Four projects | Git state, open chats, and a box to give an agent a task |
| Orca | Team jobs from [Orca](https://github.com/stablyai/orca), if you use it |
| Phone and tablet | Pairs your own devices |

![Project, Orca and phone cards](docs/projects.png)

On first start it picks the four git projects you used Claude Code in most recently. Change them in `projects\projects.json` inside the Tokenling folder, `C:\Everything Claude` unless you set `EVERYTHING_CLAUDE`:

```json
[{ "id": "shop", "name": "Web shop", "icon": "pack", "folders": ["C:\\Code\\shop", "C:\\Code\\shop-admin"] }]
```

Icons are `pack`, `bus`, `shoe` and `nut`.

## What happens to a task

1. **A separate copy.** The project is copied at its last commit, on its own branch. Your folder isn't touched, and unsaved changes aren't included.
2. **Plan.** One agent reads the project and writes a plan. If there is a costly either-or choice, three advisors answer separately and a fourth decides.
3. **Build.** A second agent does the work.
4. **QA.** A fresh agent checks it against the plan, then for quality. There is one round of fixes.
5. **Your yes.** Approve commits and pushes that branch only, never your main branch. Change it sends your note back. No pushes nothing and keeps the work.

## Safety

- Agents run through Claude Code with a short list of allowed commands. They can't commit, push, browse the web or use your connected apps.
- They are told not to read `.env` and password files, and a push is refused if it contains one, or if files changed after you were asked.
- Agents can run your project's own install, build and test commands. Those can do anything your user account can, so only use projects you trust.
- Nothing is sent to the authors. There is no tracking.

## Phone and tablet

![The page on a phone](docs/phone.png)

The page only listens on your own computer. [Tailscale](https://tailscale.com) carries it to your other devices over a private, encrypted link, and it is never opened to the public internet. Each device is paired once with a code, and can be removed on the card.

The Talk card uses your phone's own voice typing, which may send audio to Google or Apple. Claude Code on your computer answers. It can read a project and suggest a task, but not change anything.

## The Rust version

`rust/` holds a much smaller version of the app, built with Tauri on the same card pages. It has the Claude, Music, work, approval, decision and project cards. Giving tasks, usage, Orca and phone access are still to come.

```
node rust/ui.js
cd rust/app
cargo build --release --features tauri/custom-protocol
```

## Tests

`npm test` runs the folder rules and the whole task flow against real git, with a stand-in for Claude Code. It needs Linux or macOS.

## Thanks

The way agents hand over work was shaped by [Superpowers](https://github.com/obra/superpowers), [LLM Council](https://github.com/karpathy/llm-council), [Everything Claude Code](https://github.com/affaan-m/everything-claude-code) and [Orca](https://github.com/stablyai/orca). None of their code is included.

Fonts: Pixelify Sans and JetBrains Mono, SIL Open Font License. QR codes: [qrcode-generator](https://github.com/kazuhikoarase/qrcode-generator), MIT.

Tokenling is independent and isn't made or endorsed by Anthropic. Claude is a trademark of Anthropic.

MIT License.
