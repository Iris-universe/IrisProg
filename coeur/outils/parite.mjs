// Fabrique coeur/tests/parite.json : des cas tirés au sort, avec la réponse des VRAIES fonctions de
// ui/timetable.js (conflicts, pack, stageBudget, parseCHF, toMin, hm, durTxt, range). Le test Rust
// tests/parite.rs vérifie que le cœur donne la même chose. À relancer si timetable.js change ces règles :
//   node coeur/outils/parite.mjs
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ici = dirname(fileURLToPath(import.meta.url));
const src = readFileSync(join(ici, '../../ui/timetable.js'), 'utf8').split('\n');

// prend une définition entière (de sa première ligne jusqu'à ce que les accolades se referment)
function prendre(debut) {
  const i = src.findIndex((l) => l.startsWith(debut));
  if (i < 0) throw new Error('introuvable dans timetable.js : ' + debut);
  let n = 0, out = [];
  for (let k = i; k < src.length; k++) {
    out.push(src[k]);
    for (const c of src[k].replace(/'[^']*'|`[^`]*`|\/[^/\n]+\/[gimsuy]*/g, '')) { if (c === '{') n++; else if (c === '}') n--; }
    if (n === 0 && /[;}]\s*$/.test(src[k])) break;
  }
  return out.join('\n');
}
const code = ['  const toMin =', '  const hm =', '  const durTxt =', '  const range =', '  const parseCHF =', '  function conflicts(', '  function pack(', '  function stageBudget(']
  .map(prendre).join('\n');

let ctx;   // les données du cas en cours
let nid = 0;
const fabrique = new Function('env', `
  const { byId, feeCHF, uid } = env;
  const live = (t) => t.slots;
  const artOf = (s) => (s.kind === 'artist' && s.artistId ? byId(s.artistId) : null);
  ${code}
  return { toMin, hm, durTxt, range, parseCHF, conflicts, pack, stageBudget };`);
const F = fabrique({
  byId: (id) => ctx.artists.find((a) => a.id === id),
  feeCHF: (a) => (a.fee.amount == null || a.fee.amount === '' ? null : Number(a.fee.amount) * (ctx.rates[a.fee.currency || 'CHF'] || 1)),
  uid: () => 'auto' + (++nid),
});

// hasard reproductible
let graine = 20261209;
const alea = () => { graine = (graine * 1103515245 + 12345) & 0x7fffffff; return graine / 0x7fffffff; };
const de = (n) => Math.floor(alea() * n);
const parmi = (l) => l[de(l.length)];

const cas = [];
for (let n = 0; n < 120; n++) {
  const rates = { CHF: 1, EUR: 0.93, USD: 0.8, GBP: 1.06 };
  const artists = Array.from({ length: 6 }, (_, i) => ({ id: 'a' + i, name: 'Artiste ' + i, fee: { amount: de(4) === 0 ? null : de(80) * 100, currency: parmi(['CHF', 'CHF', 'EUR', 'GBP', 'USD']), type: 'fixe' } }));
  const t = {
    id: 't', days: [{ id: 'j1', label: 'J1', start: '18:00', end: '03:00' }, { id: 'j2', label: 'J2', start: '14:00', end: '23:00' }],
    stages: [{ id: 's1', name: 'S1', budget: de(3) ? de(20) * 1000 : 0 }, { id: 's2', name: 'S2' }],
    setDur: 60, changeover: parmi([0, 10, 15, 30]), slots: [],
  };
  const k = de(14);
  for (let i = 0; i < k; i++) {
    const kind = parmi(['artist', 'artist', 'artist', 'break', 'free']);
    const s = { id: 'b' + i, dayId: parmi(['j1', 'j1', 'j2']), stageId: parmi(['s1', 's1', 's2', 's9']), start: 1080 + de(60) * 5, dur: 5 + de(24) * 5, kind };
    if (kind === 'artist' && de(5)) s.artistId = parmi(['a0', 'a1', 'a2', 'a3', 'a4', 'a5', 'zz']);
    if (kind === 'artist' && de(2)) s.budget = de(60) * 100;
    if (kind === 'break' && de(3) === 0) s.auto = true;
    t.slots.push(s);
  }
  ctx = { artists, rates };
  const entree = JSON.parse(JSON.stringify({ settings: { edition: 'E', rates }, artists, timetables: [t] }));
  const conflits = {};
  for (const d of t.days) { const bad = F.conflicts(t, d.id); conflits[d.id] = t.slots.filter((s) => s.dayId === d.id && bad.has(s.id)).map((s) => s.id); }
  const budgets = t.stages.map((st) => { const b = F.stageBudget(t, st); return [b.budget, b.used, b.fees, b.env, b.alloc, b.unknown, b.empty]; });
  const jour = parmi(['j1', 'j2']), scene = parmi(['s1', 's2']);
  const t2 = JSON.parse(JSON.stringify(t));
  F.pack(t2, jour, scene);
  const apres = t2.slots.map((s) => [s.auto ? '' : s.id, s.dayId, s.stageId, s.start, s.dur, s.kind, !!s.auto]).sort((a, b) => JSON.stringify(a) < JSON.stringify(b) ? -1 : 1);
  cas.push({ entree, conflits, budgets, enchainer: { jour, scene, apres } });
}
const montants = ['5000', "5'000", '5’000 CHF', '5 000', '4,5k', '4.5 K', '5.000', '12,500', '1.5', 'Fr. 800', '800 fr', '', '   ', 'beaucoup', '-50', '1.2.3', 'k', '0', '0,5', '2,5 k', '1’234’567', '12.50', '3k', '1,234.5', '99999', '.5', '7.', '1_000', '10 000 chf', 'chf', '4,50', '1.000.000', '12,34', '5,0000'];
const sortie = {
  cas,
  montants: montants.map((m) => [m, F.parseCHF(m)]),
  heures: [0, 5, 59, 60, 1080, 1439, 1440, 1530, 2000, 2880, -30].map((m) => [m, F.hm(m)]),
  durees: [5, 45, 59, 60, 61, 90, 120, 125, 600].map((d) => [d, F.durTxt(d)]),
  minutes: ['18:00', '03:00', '00:00', '23:59', '7:05', '', '12'].map((h) => [h, F.toMin(h)]),
  plages: [['18:00', '03:00'], ['10:00', '22:00'], ['18:00', '18:00'], ['00:00', '00:00'], ['23:00', '01:30']].map(([a, b]) => [a, b, F.range({ start: a, end: b })]),
};
writeFileSync(join(ici, '../tests/parite.json'), JSON.stringify(sortie));
console.log(`${cas.length} cas, ${montants.length} montants → coeur/tests/parite.json`);
