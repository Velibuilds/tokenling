# A shared database for your team

Everyone keeps their own Tokenling. One Postgres server holds what the team shares, and the **Team** page shows it: who works on which project, and where each release stands: iOS, Android, web, backend or desktop.

| The team sees | It stays on your computer |
|---|---|
| The names of projects you share | Projects you don't share |
| Your login name, the project's stage, and how many jobs are under way or waiting | Tasks, chats, meetings, documents, clients and approvals |
| Releases someone adds: version, build, link, checklist and what it was tested on | Code, folder names and git addresses (only a fingerprint of the address is sent) |

Nothing is shared until you press **Share with team** on a project. Nobody can start, change or approve work on your computer from here.

## Set up the server, once

You need Postgres 14 or newer that everyone can reach over an encrypted connection: a hosted one, or your own server with a certificate. Create an empty database called `team`, then run this in the Tokenling folder with the administrator's address:

```bash
psql "postgres://admin@server.example:5432/team" -v ON_ERROR_STOP=1 -1 -f db/team.sql
```

Run it again after an update of Tokenling. It adds what is new and removes nothing.

## Add a teammate

Open the database with `psql` as the administrator. `\password` asks for the password, so it isn't left in your history:

```sql
create role sara login in role tokenling_team connection limit 5;
\password sara
```

Send Sara the address in a password manager, not in a chat: `postgres://sara:PASSWORD@server.example:5432/team`. She opens **Team**, pastes it and presses **Connect**. In the password, write `%` as `%25`, `@` as `%40`, `/` as `%2F`, `#` as `%23` and `?` as `%3F`.

Everyone needs their own login. Postgres uses it to decide who may change what, and Tokenling refuses the administrator's.

To take someone off the team, use `alter role sara nologin;`. To clear their status as well: `delete from tokenling.status where member = 'sara';`

## Who may do what

| | Everyone on the team | Only the person who added it |
|---|---|---|
| Project status | See it | Change or remove it |
| Releases | See, add, tick the checklist, change the stage | Remove it |
| Tests | See, add | Change it |

These rules are in the database, so they also hold for someone who connects without Tokenling.

## Good to know

- Status goes out within 20 seconds of a change, and only when something changed. Without internet your work goes on, and the latest status follows later.
- Two people see one project when their copies have the same `origin` address. A fork has another address, so it shows up as another project. A project without an `origin` is matched by its name.
- If your server uses its own certificate, add the certificate file to the address: `?sslrootcert=/path/to/server-ca.crt`
- Each open Tokenling uses one connection for a few seconds at a time. For a large team, check the connection limit of your server.
- Turn on backups at your host. Tokenling doesn't make them.
- One server holds one team, because Postgres logins belong to the whole server.
- **Disconnect** removes your status from the team and forgets the address.
