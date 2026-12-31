'use strict';
// The team's shared Postgres: the projects you chose to share with their status, and the releases of your apps.
// Only what report() and the release form name is ever sent. Tasks, chats, meetings, code and folders stay here.
const fs = require('fs'), path = require('path'), crypto = require('crypto'), settings = require('./settings'), P = require('./projects'), { BUSY } = require('./board');
const SAY = { ENOTFOUND: 'That server can’t be found. Check the address', ECONNREFUSED: 'The server doesn’t answer. Check the address and that it is running', '28P01': 'The name or password is wrong', 28000: 'This login may not connect', '3D000': 'There is no database with that name', '3F000': 'The team tables aren’t in this database yet. Run db/team.sql first', '42P01': 'The team tables aren’t in this database yet. Run db/team.sql first', 42704: 'The team tables aren’t in this database yet. Run db/team.sql first', 23505: 'That release is there already', 23514: 'Something in there isn’t allowed. The version needs numbers like 2.4.0 and the link starts with https://', 42501: 'Only the person who added it can do that' };
const plain = (e) => new Error(SAY[e.code] || (/certificate|self.signed|SSL/i.test(e.message) ? /certificate|self.signed/i.test(e.message) ? 'The server’s certificate isn’t known on this computer. Ask for its certificate file and add ?sslrootcert=/path/to/file to the address' : 'The server doesn’t offer an encrypted connection' : /timeout/i.test(e.message) ? 'The server takes too long to answer' : e.message).slice(0, 200));

// The address holds the password. Away from this computer it only travels encrypted, to a server that proves who it is.
function address(text) {
  let u; try { u = new URL(String(text).trim()); } catch { u = null; }
  if (!u || !/^postgres(ql)?:$/.test(u.protocol) || !u.hostname || !u.username) throw new Error('That isn’t a database address. It looks like postgres://sara:password@server.example:5432/team');
  const host = u.hostname.replace(/^\[|\]$/g, ''), local = ['localhost', '127.0.0.1', '::1'].includes(host), ca = u.searchParams.get('sslrootcert');
  if (!local && ['disable', 'allow', 'prefer', 'no-verify'].includes(u.searchParams.get('sslmode'))) throw new Error('This server is reached over the internet, so the connection has to be encrypted. Leave sslmode out');
  try { return { host, port: +u.port || 5432, user: decodeURIComponent(u.username), password: decodeURIComponent(u.password), database: decodeURIComponent(u.pathname.slice(1)) || 'postgres', ssl: local ? false : { rejectUnauthorized: true, ...(ca && ca !== 'system' ? { ca: fs.readFileSync(ca, 'utf8') } : {}) } }; }
  catch (e) { throw new Error(e.code === 'ENOENT' ? 'The certificate file isn’t there: ' + ca : 'Write % in the password as %25'); }
}
// github.com/shop/app, however it was cloned. Only a fingerprint of it leaves this computer.
const same = (url) => String(url).trim().replace(/^[a-z+]+:\/\//i, '').replace(/^[^@/]*@/, '').replace(/^([^/:]+):(?:\d+\/)?/, '$1/').replace(/\.git\/?$|\/$/, '').toLowerCase();
const print = (s) => crypto.createHash('sha256').update(s).digest('hex').slice(0, 32);
// What the team sees of one project: a word and two numbers.
function report(s, p) {
  const mine = s.tasks.filter((t) => t.project === p.name || t.project === p.id), busy = mine.filter((t) => BUSY.includes(t.stage)), chats = s.chats.filter((c) => c.state === 'working' && c.project === p.name).length, waiting = mine.filter((t) => t.stage === 'waiting').length;
  const state = chats ? 'working' : ['working', 'qa', 'planned', 'heard'].find((x) => busy.some((t) => t.stage === x)) || (waiting ? 'waiting' : mine[0] && mine[0].stage === 'done' ? 'done' : 'idle');
  return { state, working: Math.min(999, busy.length + chats), waiting: Math.min(999, waiting) };
}

class Team {
  // lock keeps the address unreadable for others on this computer: Electron's safeStorage.
  constructor({ root, file, lock, list, state }) { Object.assign(this, { root, file, lock, list, state, sent: '', error: '', line: Promise.resolve() }); }
  start() { try { this.open(address(this.lock.decryptString(fs.readFileSync(this.file)))); } catch (e) { if (e.code !== 'ENOENT') this.error = /npm install/.test(e.message) ? e.message : 'The saved address can’t be read. Connect again'; } this.timer = setInterval(() => this.tick(), 20000); this.tick(); }
  // pg is only needed here, so Tokenling still starts after an update without npm install.
  open(a) { let Pool; try { ({ Pool } = require('pg')); } catch { throw new Error('Run npm install in the Tokenling folder first, then start it again'); } this.pool = new Pool({ ...a, max: 1, idleTimeoutMillis: 5000, connectionTimeoutMillis: 8000, query_timeout: 10000, application_name: 'tokenling' }); this.pool.on('error', () => {}); this.host = a.host; this.member = a.user; this.sent = ''; this.error = ''; }
  stop() { clearInterval(this.timer); if (this.pool) this.pool.end().catch(() => {}); this.pool = null; }
  shared() { const t = settings.read(this.root).team; return t && typeof t === 'object' ? t : {}; }
  // One thing at a time, so a report that is under way can't bring back what you just stopped sharing.
  one(f) { const r = this.line.then(f); this.line = r.catch(() => {}); return r; }
  async ask(sql, values) { if (!this.pool) throw new Error('Connect to the team first'); try { return (await this.pool.query(sql, values)).rows; } catch (e) { throw Object.assign(plain(e), { code: e.code }); } }
  tick() { return this.pool ? this.one(() => this.send()).then(() => { this.error = ''; }, (e) => { this.error = e.message; }) : null; }
  async send() {
    const s = this.state(), shared = this.shared(); if (s.demo || !this.pool) return;
    const l = this.list().filter((p) => shared[p.id]).map((p) => ({ key: shared[p.id], ...report(s, p) })).filter((x, i, a) => a.findIndex((y) => y.key === x.key) === i), k = JSON.stringify(l); if (k === this.sent) return;
    if (l.length) await this.ask('insert into tokenling.status (project, state, working, waiting) select * from unnest($1::text[], $2::text[], $3::int[], $4::int[]) on conflict (project, member) do update set state = excluded.state, working = excluded.working, waiting = excluded.waiting', [l.map((x) => x.key), l.map((x) => x.state), l.map((x) => x.working), l.map((x) => x.waiting)]);
    this.sent = k;
  }
  // The address is only kept after it worked, for a login that the rules in the database apply to.
  connect(text) {
    return this.one(async () => {
      if (!this.lock.isEncryptionAvailable()) throw new Error('This computer can’t keep the password safely, so it isn’t saved'); if (this.pool) throw new Error('Disconnect first'); this.open(address(text));
      try {
        const [r] = await this.ask("select rolsuper or rolbypassrls or pg_has_role(current_user, (select nspowner from pg_namespace where nspname = 'tokenling'), 'member') as boss, pg_has_role(current_user, 'tokenling_team', 'member') as ok from pg_roles where rolname = current_user");
        if (r.boss) throw new Error('This is the administrator’s login. Make one for yourself, so the team’s rules count for you too'); if (!r.ok) throw new Error('This login isn’t on the team yet. The administrator adds it'); await this.ask('select from tokenling.projects limit 1');
        fs.writeFileSync(this.file, this.lock.encryptString(String(text).trim()), { mode: 0o600 });
      } catch (e) { const p = this.pool; this.pool = null; p.end().catch(() => {}); throw e; }
    });
  }
  // Leaving takes your status along. Without a connection it can't, and then you are told.
  leave() { return this.one(async () => { let left = !this.pool; try { await this.ask('delete from tokenling.status where member = current_user'); } catch { left = true; } settings.write(this.root, { team: undefined }); fs.rmSync(this.file, { force: true }); const p = this.pool; this.pool = null; this.error = ''; if (p) p.end().catch(() => {}); return { left }; }); }
  async key(p) { const dir = p.folders.find((d) => fs.existsSync(path.join(d, '.git'))), url = dir && await P.git(dir, ['remote', 'get-url', 'origin']).catch(() => ''); return print(url && url.trim() ? same(url) : 'name/' + p.name.trim().toLowerCase()); }
  share(id, on) {
    return this.one(async () => {
      const p = this.list().find((x) => x.id === id), shared = this.shared(), key = on ? p && await this.key(p) : shared[id]; if (!key) throw new Error('No such project');
      if (on) await this.ask('insert into tokenling.projects (key, name) values ($1, $2) on conflict do nothing', [key, p.name.slice(0, 80)]);
      else { await this.ask('delete from tokenling.status where project = $1 and member = current_user', [key]); await this.ask('delete from tokenling.projects p where key = $1 and added_by = current_user and not exists (select from tokenling.status where project = p.key) and not exists (select from tokenling.releases where project = p.key)', [key]).catch((e) => { if (e.code !== '23503') throw e; }); }
      const { [id]: _was, ...rest } = shared; settings.write(this.root, { team: on ? { ...rest, [id]: key } : rest }); this.sent = ''; if (on) await this.send();
    });
  }
  async view() {
    const shared = this.shared(), base = { ok: true, on: !!this.pool, host: this.host, me: this.member, error: this.error, mine: this.list().map((p) => ({ id: p.id, name: p.name, shared: !!shared[p.id] })) }; if (!this.pool) return base;
    try {
      const [projects, status, releases] = [await this.ask('select key, name from tokenling.projects order by lower(name)'), await this.ask('select project, member, state, working, waiting, updated from tokenling.status order by updated desc'), await this.ask('select id, project, platform, version, build, stage, link, notes, checks, added_by, changed_by, updated from tokenling.releases order by updated desc limit 100')];
      return { ...base, projects, status, releases, tests: releases.length ? await this.ask('select release, member, device, works, note, updated from tokenling.tests where release = any($1::bigint[]) order by updated desc', [releases.map((r) => r.id)]) : [] };
    } catch (e) { return { ...base, error: e.message }; }
  }
  // What the page may ask for. Values travel apart from the SQL, and the database checks them again.
  async act(o) {
    const t = (x, n) => String(x ?? '').trim().slice(0, n), id = t(o.id, 100);
    if (o.do === 'connect') await this.connect(o.address); else if (o.do === 'leave') return { ok: true, ...(await this.leave()) }; else if (o.do === 'share') await this.share(id, !!o.on);
    else if (o.do === 'release') await this.ask('insert into tokenling.releases (project, platform, version, build, link, notes) values ($1, $2, $3, $4, $5, $6)', [t(o.project, 40), t(o.platform, 10), t(o.version, 31), t(o.build, 30), t(o.link, 501), t(o.notes, 1000)]);
    else if (o.do === 'stage') await this.ask('update tokenling.releases set stage = $2 where id = $1::bigint', [id, t(o.stage, 10)]);
    else if (o.do === 'check') await this.ask('update tokenling.releases set checks = case when $3 then array_append(array_remove(checks, $2), $2) else array_remove(checks, $2) end where id = $1::bigint', [id, t(o.check, 20), !!o.on]);
    else if (o.do === 'test') { if (!t(o.device, 60)) throw new Error('Write what you tested it on'); await this.ask('insert into tokenling.tests (release, device, works, note) values ($1::bigint, $2, $3, $4) on conflict (release, member, device) do update set works = excluded.works, note = excluded.note', [id, t(o.device, 60), !!o.works, t(o.note, 300)]); }
    else if (o.do === 'remove') { if (!(await this.ask('delete from tokenling.releases where id = $1::bigint returning id', [id])).length) throw new Error('Only the person who added it can do that'); }
    else if (o.do !== 'see') throw new Error('Not here');
    return this.view();
  }
}
module.exports = { Team, address, same, print, report };
