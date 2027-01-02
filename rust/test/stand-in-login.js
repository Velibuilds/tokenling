'use strict';
// Plays Claude Code's own login for the tests. Nothing opens and nobody is signed in: who is in stands in the file "login.json".
const fs = require('fs'), path = require('path'), d = process.env.TOKENLING_RPC || '.', f = path.join(d, 'login.json'), what = process.argv[3], read = () => { try { return JSON.parse(fs.readFileSync(f, 'utf8')); } catch { return { loggedIn: true, email: 'practice@example.com', subscriptionType: 'max' }; } };
fs.appendFileSync(path.join(d, 'login-asked.txt'), process.argv.slice(3).join(' ') + ' key:' + !!process.env.ANTHROPIC_API_KEY + '\n');
if (what === 'status') console.log(JSON.stringify(read(), null, 2));
else if (what === 'logout') fs.writeFileSync(f, JSON.stringify({ loggedIn: false }));
else if (what === 'login') {
  console.log('Opening browser to sign in…\nIf the browser didn’t open, visit: https://claude.ai/oauth/authorize?code=true&client_id=practice');
  setInterval(() => { const go = path.join(d, 'login-go'); if (!fs.existsSync(go)) return; const how = fs.readFileSync(go, 'utf8'); fs.unlinkSync(go); if (how === 'fail') { console.error('Login failed: no answer from the browser'); process.exit(1); } fs.writeFileSync(f, JSON.stringify({ loggedIn: true, email: 'second@example.com', subscriptionType: 'pro' })); process.exit(0); }, 60);
}
