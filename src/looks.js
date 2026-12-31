'use strict';
// How Tokenling looks. Pixel is the one it was made with; the others sit on top of it in looks.css.
// Kept as "look" in settings.json, so it is yours and not the repository's.
const os = require('os'), settings = require('./settings');
const LOOKS = { pixel: ['Pixel', 'Clay, chunky and a bit silly'], glass: ['Frosted glass', 'Dark glass, your desktop blurred behind it'], liquid: ['Liquid glass', 'Bright, round and see-through'], paper: ['Paper', 'Black ink on cream, with a sticker or two'] };
const chosen = (root) => { const l = settings.read(root).look; return typeof l === 'string' && Object.hasOwn(LOOKS, l) ? l : 'pixel'; };
const picked = (root) => settings.read(root).look !== undefined;
// Real blur of what is behind a window: every Mac has it, and Windows 11 since 22H2. Without it the glass is simply less see-through.
const frost = (l, sys = process.platform, rel = os.release()) => (l === 'glass' || l === 'liquid') && (sys === 'darwin' || (sys === 'win32' && Number(rel.split('.')[2]) >= 22621));
// The window options for it.
const glass = (sys = process.platform) => ({ backgroundColor: '#00000000', ...(sys === 'darwin' ? { vibrancy: 'under-window', visualEffectState: 'active' } : { backgroundMaterial: 'acrylic' }) });
// What goes on the <html> of a page the phone asks for.
const mark = (html, l) => (l === 'pixel' ? html : html.replace('<html lang="en"', `<html lang="en" data-look="${l}" class="smooth"`));
module.exports = { LOOKS, chosen, picked, frost, glass, mark };
