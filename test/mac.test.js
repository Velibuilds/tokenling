'use strict';
const assert = require('assert'), fs = require('fs'), os = require('os'), path = require('path'), cp = require('child_process'), mac = require('../src/mac');
const f = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'mac-')), 'a', 'tokenling.plist');
assert.equal(mac.atLogin(f), false); mac.setLogin(true, '/Apps/Electron', '/me/R&D <x>', f); assert.equal(mac.atLogin(f), true); assert.match(fs.readFileSync(f, 'utf8'), /<string>\/me\/R&amp;D &lt;x&gt;<\/string>/);
if (mac.MAC) cp.execFileSync('plutil', ['-lint', f]); mac.setLogin(false, '', '', f); assert.equal(mac.atLogin(f), false);
const l = mac.join('/a:/b', '/b:relative:/c').split(':'); assert.deepEqual(l.slice(0, 3), ['/a', '/b', '/c']); assert(l.includes('/opt/homebrew/bin') && !l.includes('relative'));
if (mac.MAC) { process.env.PATH = '/usr/bin:/bin'; mac.programs(); assert(process.env.PATH.includes('/opt/homebrew/bin')); assert(mac.name().length); }
fs.rmSync(path.dirname(path.dirname(f)), { recursive: true, force: true }); console.log('Mac checks passed');
