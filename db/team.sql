-- The team's shared database. Run it once as the administrator, and again after an update. It never removes anything:
--   psql "<administrator address>" -v ON_ERROR_STOP=1 -1 -f db/team.sql
-- Everyone gets their own login in the group tokenling_team, so Postgres itself knows who writes what.
-- shortcut: one team per server, because logins belong to the whole server. A second team needs its own group name.

do $$ begin
  if not exists (select from pg_roles where rolname = 'tokenling_team') then create role tokenling_team nologin; end if;
end $$;

create schema if not exists tokenling;
grant usage on schema tokenling to tokenling_team;

-- key is a fingerprint of the git address, so the same project on two computers is one row and the address stays private.
create table if not exists tokenling.projects (
  key text primary key check (key ~ '^[0-9a-f]{32}$'),
  name text not null check (char_length(name) between 1 and 80),
  added_by name not null default current_user,
  added timestamptz not null default now()
);

create table if not exists tokenling.status (
  project text not null references tokenling.projects,
  member name not null default current_user,
  state text not null check (state in ('idle', 'heard', 'planned', 'working', 'qa', 'waiting', 'done')),
  working int not null check (working between 0 and 999),
  waiting int not null check (waiting between 0 and 999),
  updated timestamptz not null default now(),
  primary key (project, member)
);

create table if not exists tokenling.releases (
  id bigint generated always as identity primary key,
  project text not null references tokenling.projects,
  platform text not null check (platform in ('iOS', 'Android', 'Web', 'Backend', 'Desktop')),
  version text not null check (version ~ '^[0-9A-Za-z][0-9A-Za-z.+_-]{0,29}$'),
  build text not null default '' check (char_length(build) <= 30),
  stage text not null default 'testing' check (stage in ('testing', 'review', 'live', 'stopped')),
  link text not null default '' check (link = '' or (link ~ '^https://[^[:space:]]+$' and char_length(link) <= 500)),
  notes text not null default '' check (char_length(notes) <= 1000),
  checks text[] not null default '{}' check (checks <@ array['version', 'pictures', 'privacy', 'phone', 'tests', 'screens', 'data', 'secrets', 'back', 'signed', 'notes', 'approved']),
  added_by name not null default current_user,
  changed_by name not null default current_user,
  updated timestamptz not null default now(),
  unique (project, platform, version, build)
);
create index if not exists releases_newest on tokenling.releases (updated desc);

create table if not exists tokenling.tests (
  release bigint not null references tokenling.releases on delete cascade,
  member name not null default current_user,
  device text not null check (char_length(device) between 1 and 60),
  works boolean not null,
  note text not null default '' check (char_length(note) <= 300),
  updated timestamptz not null default now(),
  primary key (release, member, device)
);

-- The server writes the time and the name of the last change, never the app.
create or replace function tokenling.stamp() returns trigger language plpgsql as $$
begin new.updated := now(); if tg_table_name = 'releases' then new.changed_by := current_user; end if; return new; end $$;
create or replace trigger stamp before update on tokenling.status for each row execute function tokenling.stamp();
create or replace trigger stamp before update on tokenling.releases for each row execute function tokenling.stamp();
create or replace trigger stamp before update on tokenling.tests for each row execute function tokenling.stamp();

-- Who may do what. A login can't name another member: that column is filled in by the server and can't be written.
revoke all on all tables in schema tokenling from tokenling_team;
grant select, delete on all tables in schema tokenling to tokenling_team;
grant insert (key, name) on tokenling.projects to tokenling_team;
grant insert (project, state, working, waiting), update (state, working, waiting) on tokenling.status to tokenling_team;
grant insert (project, platform, version, build, link, notes), update (stage, checks) on tokenling.releases to tokenling_team;
grant insert (release, device, works, note), update (works, note) on tokenling.tests to tokenling_team;

alter table tokenling.projects enable row level security;
alter table tokenling.status enable row level security;
alter table tokenling.releases enable row level security;
alter table tokenling.tests enable row level security;

do $$ declare t text; begin
  foreach t in array array['projects', 'status', 'releases', 'tests'] loop
    execute format('drop policy if exists everyone_reads on tokenling.%I', t);
    execute format('create policy everyone_reads on tokenling.%I for select to tokenling_team using (true)', t);
    execute format('drop policy if exists add_own on tokenling.%I', t);
    execute format('create policy add_own on tokenling.%I for insert to tokenling_team with check (%I = current_user)', t, case when t in ('projects', 'releases') then 'added_by' else 'member' end);
    execute format('drop policy if exists remove_own on tokenling.%I', t);
    execute format('create policy remove_own on tokenling.%I for delete to tokenling_team using (%I = current_user)', t, case when t in ('projects', 'releases') then 'added_by' else 'member' end);
  end loop;
end $$;
drop policy if exists change_own on tokenling.status;
create policy change_own on tokenling.status for update to tokenling_team using (member = current_user);
drop policy if exists change_own on tokenling.tests;
create policy change_own on tokenling.tests for update to tokenling_team using (member = current_user);
-- A release belongs to the team: anyone may tick the checklist or move it on.
drop policy if exists team_changes on tokenling.releases;
create policy team_changes on tokenling.releases for update to tokenling_team using (true);
