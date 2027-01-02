<p align="center"><img src="docs/banner.png" alt="Tokening. Your coding agents do the work. You say yes."></p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-d97757" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-b85c3a" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/macOS-early-b85c3a" alt="macOS, early">
  <img src="https://img.shields.io/badge/built%20with-Rust-b85c3a" alt="Built with Rust">
  <img src="https://img.shields.io/badge/status-early-6e6c64" alt="Early version">
</p>

<p align="center">
  <a href="#get-started">Get started</a> ·
  <a href="SETUP.md">Setup</a> ·
  <a href="docs/guide.md">Guide</a> ·
  <a href="#safety">Safety</a> ·
  <a href="https://github.com/Velibuilds/tokening/issues">Issues</a>
</p>

**Tokening is one window for all your work with coding agents.** Say or type what you want. Agents plan it, build it and check it on the Claude subscription you already have, and nothing goes out until you press **Approve**, on your computer or your phone.

![The Tokening window: channels, projects and running jobs on the left, the chat in the middle with a job waiting for Approve](docs/window.png)

## What it does

| | |
|---|---|
| **Many agents at once** | Every job gets its own copy and branch of the project. One agent builds it, a fresh one checks it |
| **One Approve** | See what changed, then Approve, ask for a change, or say No. Every finished job has an Undo |
| **One chat for everything** | One Claude knows all your projects and starts the work. Channels behind it keep each part of your work apart |
| **Meetings become work** | Reads the transcripts from Wispr Flow and turns what was agreed into tasks, minutes and invites |
| **Papers for clients** | Proposals, quotes, invoices, reminders and receipts as PDFs, with amounts worked out by the program, not by AI |
| **Content** | Finds topics, makes posts, carousels and reels in your design, and schedules them through your own Buffer account |
| **Learns from its jobs** | When QA found something, or you changed or refused the work, it keeps one short lesson with proof, and the next jobs in that project know it |
| **Carries on by itself** | At the limit of your plan, or after a restart, jobs wait and go on in the same chat |
| **Every agent improves** | Once a day each agent looks at what you corrected, changed or refused, and keeps at most one habit, with your words as proof. Press a chat's name, then What it learned, to read or forget them |
| **Looks things up** | Chats, calls and jobs can search the web. Chats also read GitHub and your connected mail, calendar and files, use your skills, and make pages and tables for you |
| **Keep it growing** | For one product, it looks at what others offer and at the code, again and again, and works on the best ideas |
| **Repeating jobs** | Work that comes back by itself, such as a check every Monday at 9. Each round ends at your Approve |
| **Results** | Views, reach and watch time of your pages, next to the posts that made them |
| **Your phone** | The same chat, tasks and approvals over a private link, never open to the internet |

## How a job runs

```mermaid
flowchart LR
  A[You ask] --> B[Own copy and branch] --> C[An agent builds] --> D[A fresh agent checks] --> E{Your yes}
  E -->|Approve| F[On your main branch]
  E -->|Change it| C
  E -->|No| G[Kept, not sent]
```

Agents can't push. Only your Approve does, never as a forced push, and only with the files you were shown. [More about jobs](docs/guide.md#what-happens-to-a-task)

## Get started

You need:

- Windows 10 or 11, or a Mac
- [Claude Code](https://claude.com/claude-code), signed in with your subscription
- [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22 or newer, and git

```
git clone https://github.com/Velibuilds/tokening.git
```

Open the folder and double-click `Tokening.cmd`, or `Tokening.command` on a Mac. The first start builds the app and takes a few minutes. After that, it finds the projects you used Claude Code in last.

To look around first, right-click anywhere and pick **Demo work**. The [setup guide](SETUP.md) covers the rest step by step: Wispr Flow, Gmail, Calendar, Buffer, calls and your phone.

> [!WARNING]
> This is an early version, used daily on Windows. On a Mac it builds, but it has had far less testing. Try it first on a project that is already pushed somewhere safe.

## Results for your posts

![The Results page: views, people reached, likes and posts of the last 30 days, and a chart of views by day](docs/results.png)

See what your posts and reels did, compare them by keyword, and note the messages each one brought. Tokening only reads these numbers. [More about Content](docs/guide.md#content)

## On your phone

![Three phone screens: the chat with an Approve button, the task list and the results](docs/phone.png)

Pair it once with a code. [Tailscale](https://tailscale.com) carries the page to your own devices over an encrypted link. [More about the phone](docs/guide.md#phone-and-tablet)

## Safety

- **You decide.** Nothing is pushed, posted, scheduled or sent to a client without your press on a button. It can't be done by voice.
- **Agents stay in their copy.** Committing, pushing, publishing, web browsing and connected apps are blocked for them.
- **Your accounts are yours.** Everyone connects their own Claude, GitHub and Buffer. No account or key comes with this repository.
- **Your work stays with you.** Projects, chats, papers and numbers are kept in a folder on your computer. There is no tracking. What you say, and the files that are read, go to the AI you chose.

An agent still runs your project's own code under your account, so only use projects you trust. [Read all the limits](docs/guide.md#safety)

## Make it yours

![The same card in the four looks: Pixel, Frosted glass, Liquid glass and Paper](docs/looks.png)

Four looks, one window or cards on your desktop, Claude Code or Codex. [See all choices](docs/guide.md#your-own-setup)

## Learn more

| | |
|---|---|
| [Setup guide](SETUP.md) | Step by step, and what to do when something doesn't work |
| [The guide](docs/guide.md) | Every feature in detail |
| [Team](docs/team.md) | Share the status of projects with your team |

## Built with

- `rust/engine` does the work: jobs, documents, meetings, calls, content and the phone link.
- `rust/app` is the window, made with [Tauri](https://tauri.app).
- `src` has the pages that both the window and the phone show.

An older Electron version is still included. It starts by itself when Rust isn't installed, and misses the newest features. [About the two versions](docs/guide.md#the-rust-version) · [Tests](docs/guide.md#tests)

Found a bug or have an idea? [Open an issue](https://github.com/Velibuilds/tokening/issues), and leave out names and private details.

## Thanks

The way agents hand over work was shaped by [Superpowers](https://github.com/obra/superpowers), [LLM Council](https://github.com/karpathy/llm-council), [Everything Claude Code](https://github.com/affaan-m/everything-claude-code) and [Orca](https://github.com/stablyai/orca). None of their code is included.

Fonts: Pixelify Sans and JetBrains Mono, SIL Open Font License. QR codes: [qrcode-generator](https://github.com/kazuhikoarase/qrcode-generator), MIT.

Tokening is independent and isn't made or endorsed by Anthropic. Claude is a trademark of Anthropic. It isn't connected to OpenAI, Google or WhatsApp either.

## License

[MIT](LICENSE)
