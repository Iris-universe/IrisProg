// Timetable : grille horaire par jour et par scène, glisser-déposer des artistes et des pauses (changements de plateau).
// Données : S.data.timetables = [{ id, name, edition, days:[{ id, label, date, start:'18:00', end:'03:00' }], stages:[{ id, name }],
//   setDur, changeover, slots:[{ id, dayId, stageId, start, dur, kind:'artist'|'break'|'free', artistId, label, note, auto }] }]
// start = minutes depuis minuit du jour (peut dépasser 1440 après minuit). S.data.ttActive = version affichée.
// Bloc artiste : kind 'artist' ; artistId vide = « Artiste à définir » (label = nom du bloc, ex. « Tête d'affiche »).
// On change l'artiste d'un bloc en lâchant un artiste de la liste dessus, ou depuis la fenêtre du bloc (clic).
// Pistes : slot.cands = [artistId…] = artistes envisagés pour ce créneau ; slot.artistId = celui qu'on retient (ou rien).
// Glisser un artiste de la liste sur un bloc l'ajoute aux pistes (toast « Retenir ») ; la fenêtre du bloc permet de choisir.
// Deux modes : normal (S.tt.edit faux) = emplacements FIXES, on ne déplace que les artistes (glisser un artiste sur un
// bloc = ajouté aux pistes de ce bloc, jamais d'échange ; vers la liste = bloc vidé) ; « Modifier les emplacements »
// (S.tt.edit) = poser / déplacer / redimensionner / supprimer les blocs.
// Budget (CHF) : stage.budget = budget de la scène (tous jours), slot.budget = budget d'un bloc artiste. Les deux se modifient
// d'un clic sur la timetable (en-tête de scène, pastille du bloc). Prévu d'un bloc = cachet de l'artiste retenu s'il est
// connu, sinon le budget du bloc ; prévu d'une scène = somme de ses blocs.
(function () {
  const ZOOMS = [0.9, 1.2, 1.6, 2.2, 3];
  const SNAP = 5;
  S.tt = { day: '', zoom: 1.6, src: 'prop', q: '', edit: false };

  const toMin = (t) => { const [h, m] = String(t || '0:0').split(':').map(Number); return (h || 0) * 60 + (m || 0); };
  const hm = (m) => { m = ((Math.round(m) % 1440) + 1440) % 1440; return `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`; };
  const durTxt = (d) => (d >= 60 ? `${Math.floor(d / 60)} h${d % 60 ? String(d % 60).padStart(2, '0') : ''}` : `${d} min`);
  const range = (day) => { const s = toMin(day.start); let e = toMin(day.end); if (e <= s) e += 1440; return [s, e]; };
  const snap = (m) => Math.round(m / SNAP) * SNAP;
  const all = () => (S.data.timetables = S.data.timetables || []);
  const versions = () => all().filter((t) => !t.edition || t.edition === edition());
  const ORD = ['confirme', 'negociation', 'contacte', 'shortlist', 'proposition', 'refuse'];
  const rank = (a) => (ORD.indexOf(stOf(a)) + 1) || 9;

  function defaultTT(name) {
    const st = settings(), days = [];
    if (st.dateStart) {
      const d1 = new Date((st.dateEnd || st.dateStart) + 'T12:00');
      for (let d = new Date(st.dateStart + 'T12:00'); d <= d1 && days.length < 7; d.setDate(d.getDate() + 1)) {
        const l = d.toLocaleDateString('fr-CH', { weekday: 'long', day: 'numeric', month: 'short' });
        days.push({ id: uid(), label: l[0].toUpperCase() + l.slice(1), date: d.toISOString().slice(0, 10), start: '18:00', end: '03:00' });
      }
    }
    if (!days.length) days.push({ id: uid(), label: 'Vendredi', date: '', start: '18:00', end: '03:00' }, { id: uid(), label: 'Samedi', date: '', start: '16:00', end: '04:00' });
    return { id: uid(), name: name || 'Version 1', edition: edition(), days, stages: [{ id: uid(), name: 'Scène 1' }, { id: uid(), name: 'Scène 2' }], setDur: 60, changeover: 15, slots: [], createdAt: new Date().toISOString() };
  }
  function cur() {
    let L = versions();
    if (!L.length) { const t = defaultTT(); all().push(t); S.data.ttActive = t.id; save(); L = [t]; }
    const t = L.find((x) => x.id === S.data.ttActive) || L[0];
    S.data.ttActive = t.id;
    if (!t.days.some((d) => d.id === S.tt.day)) S.tt.day = t.days[0] ? t.days[0].id : '';
    return t;
  }
  // tous les créneaux restent (un artiste supprimé de la base laisse un bloc vide)
  const live = (t) => t.slots;
  const artOf = (s) => (s.kind === 'artist' && s.artistId ? byId(s.artistId) : null);
  const EMPTY = 'Artiste à définir';
  const candsOf = (x) => (x.cands || []).map(byId).filter(Boolean);
  const pistesTxt = (n) => `${n} piste${n > 1 ? 's' : ''}`;
  function placedMap(t) { const m = {}; live(t).forEach((s) => { if (artOf(s)) (m[s.artistId] = m[s.artistId] || []).push(s); }); return m; }
  function conflicts(t, dayId) {
    const bad = new Set(), L = live(t).filter((s) => s.dayId === dayId);
    const chk = (arr) => { arr.sort((a, b) => a.start - b.start); for (let i = 0; i < arr.length; i++) for (let j = i + 1; j < arr.length && arr[j].start < arr[i].start + arr[i].dur; j++) { bad.add(arr[i].id); bad.add(arr[j].id); } };
    t.stages.forEach((st) => chk(L.filter((s) => s.stageId === st.id)));
    const byA = {}; L.filter((s) => artOf(s)).forEach((s) => (byA[s.artistId] = byA[s.artistId] || []).push(s));
    Object.values(byA).forEach((arr) => arr.length > 1 && chk(arr));
    return bad;
  }
  const dayOf = (t, id) => t.days.find((d) => d.id === id);
  // ---------- budget ----------
  // montant saisi : « 5000 », « 5'000 », « 5 000 », « 4,5k », « 5000 CHF » ; vide = 0 (aucun budget) ; illisible = null
  const parseCHF = (v) => {
    let s = String(v ?? '').trim().toLowerCase().replace(/chf|fr\.?/g, '').replace(/[\s'’_  ]/g, '');
    if (!s) return 0;
    let k = 1; if (s.endsWith('k')) { k = 1000; s = s.slice(0, -1); }
    s = /^\d{1,3}([.,]\d{3})+$/.test(s) ? s.replace(/[.,]/g, '') : s.replace(',', '.');
    const n = Number(s);
    return isFinite(n) && n >= 0 ? Math.round(n * k) : null;
  };
  const kf = (n) => (n >= 1000 ? `${nf.format(Math.round(n / 100) / 10)}k` : nf.format(Math.round(n)));
  // budget d'une scène, tous jours confondus : prévu = cachets des artistes retenus + budgets des blocs encore sans cachet
  function stageBudget(t, st) {
    const b = { used: 0, fees: 0, env: 0, alloc: 0, unknown: 0, empty: 0, budget: Number(st.budget) || 0 };
    live(t).filter((x) => x.stageId === st.id && x.kind === 'artist').forEach((x) => {
      const a = artOf(x), f = a ? feeCHF(a) : null, v = Number(x.budget) || 0;
      b.alloc += v;
      if (f != null) b.fees += f; else if (v) b.env += v; else if (a) b.unknown++; else b.empty++;
    });
    b.used = b.fees + b.env;
    return b;
  }
  const budgetHtml = (b, st) => {
    const act = `data-act="tt-bud-stage" data-stage="${st.id}"`;
    if (!b.budget && !b.used) return `<div class="tt-bud add" ${act} title="Définir le budget de cette scène (tous les jours)">${ic('money')}Budget de la scène</div>`;
    const pct = b.budget ? Math.min(100, (b.used / b.budget) * 100) : 0, over = b.budget && b.used > b.budget;
    const tip = [b.budget ? `Budget de la scène (tous les jours) : ${money(b.budget)}` : 'Pas de budget pour cette scène', `prévu ${money(b.used) || '0 CHF'} = cachets des artistes retenus ${money(b.fees) || '0 CHF'} + budgets des blocs sans cachet ${money(b.env) || '0 CHF'}`,
      b.alloc ? `budgets des blocs : ${money(b.alloc)}` : '', b.unknown ? `${b.unknown} artiste${b.unknown > 1 ? 's' : ''} sans cachet renseigné` : '', b.empty ? `${b.empty} bloc${b.empty > 1 ? 's' : ''} vide${b.empty > 1 ? 's' : ''} sans budget` : '', 'clic pour modifier le budget'].filter(Boolean).join(' · ');
    return `<div class="tt-bud ${over ? 'over' : ''}" ${act} title="${esc(tip)}">
      <span class="num"><b>${nf.format(Math.round(b.used))}</b>${b.budget ? ` / ${nf.format(b.budget)}` : ''} CHF</span>${b.budget ? `<span class="bar"><i style="width:${pct}%"></i></span><span class="num rest">${over ? `+${nf.format(Math.round(b.used - b.budget))}` : `reste ${nf.format(Math.round(b.budget - b.used))}`}</span>` : `<span class="rest">${ic('edit')}budget</span>`}${b.unknown ? `<span class="unk">${b.unknown} ?</span>` : ''}</div>`;
  };
  // pastille budget d'un bloc artiste : budget du bloc, et cachet de l'artiste retenu face à ce budget
  function budChip(x, a) {
    const v = Number(x.budget) || 0, f = a ? feeCHF(a) : null;
    if (!v) return `<span class="tt-bm add" data-act="tt-bud-slot" data-id="${x.id}" title="Définir le budget de ce bloc">${ic('money')}budget</span>`;
    const over = f != null && f > v;
    const tip = [`Budget du bloc : ${money(v)}`, a ? (f != null ? `cachet de ${a.name} : ${money(f)}${over ? ` (dépasse de ${money(f - v)})` : ''}` : `cachet de ${a.name} non renseigné`) : '', 'clic pour modifier'].filter(Boolean).join(' · ');
    return `<span class="tt-bm ${over ? 'over' : f != null ? 'ok' : ''}" data-act="tt-bud-slot" data-id="${x.id}" title="${esc(tip)}">${ic('money')}${f != null ? `${kf(f)} / ` : ''}${kf(v)}</span>`;
  }
  // petit champ posé sur l'élément cliqué : Entrée ou clic ailleurs = enregistrer, Échap = annuler, vide = aucun budget
  let BE = null;
  function budgetEdit(el, value, label, onSet) {
    if (BE) BE.end(true);
    const r = el.getBoundingClientRect(), w = document.createElement('div');
    w.className = 'tt-budin';
    w.innerHTML = `<span class="l">${esc(label)}</span><input inputmode="numeric" placeholder="aucun" value="${value ? Math.round(value) : ''}"><span>CHF</span>`;
    document.body.appendChild(w);
    // petite pastille : le champ s'aligne sur son bord droit (reste dans le bloc) ; en-tête large : sur son bord gauche
    const ww = w.offsetWidth, wh = w.offsetHeight;
    w.style.left = Math.max(8, Math.min(r.width < ww ? r.right - ww : r.left, innerWidth - ww - 8)) + 'px';
    w.style.top = Math.max(8, Math.min(r.top + r.height / 2 - wh / 2, innerHeight - wh - 8)) + 'px';
    const i = $('input', w);
    const me = {
      w,
      end(ok) {
        if (BE !== me) return;
        BE = null; w.remove();
        if (!ok) return;
        const v = parseCHF(i.value);
        if (v == null) return toast('Montant non reconnu (ex. 5000, 5’000 ou 4,5k)', { error: true });
        if (v !== (Number(value) || 0)) onSet(v);
      },
    };
    BE = me;
    i.onkeydown = (e) => { if (e.key === 'Enter') { e.preventDefault(); me.end(true); } else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); me.end(false); } };
    i.onblur = () => me.end(true);
    i.focus(); i.select();
  }
  document.addEventListener('pointerdown', (e) => { if (BE && !BE.w.contains(e.target)) BE.end(true); }, true);
  document.addEventListener('scroll', (e) => { if (BE && !BE.w.contains(e.target)) BE.end(true); }, true);
  const stageOf = (t, id) => t.stages.find((s) => s.id === id);
  const slotLabel = (s) => (artOf(s) ? artOf(s).name : s.kind === 'artist' ? s.label || EMPTY : s.label || (s.kind === 'break' ? 'Changement de plateau' : 'Bloc'));

  // ---------- vue ----------
  function view() {
    const t = cur(), day = dayOf(t, S.tt.day);
    const placed = placedMap(t);
    const conf = proposedArtists().filter((a) => stOf(a) === 'confirme');
    const confTodo = conf.filter((a) => !placed[a.id]).length;
    const nArt = Object.keys(placed).length;
    let nBad = 0; t.days.forEach((d) => (nBad += conflicts(t, d.id).size));
    const st = settings();
    const right = `<select class="sel" data-change="tt-version" title="Version de la timetable">${versions().map((v) => `<option value="${v.id}" ${v.id === t.id ? 'selected' : ''}>${esc(v.name)}</option>`).join('')}</select>
      <button class="btn" data-act="tt-dup" title="Copie de cette version pour tester une variante">${ic('copy')}Dupliquer</button>
      <button class="btn" data-act="tt-new">${ic('plus')}Nouvelle</button>
      <button class="btn" data-act="tt-config">${ic('gear')}Réglages</button>
      <button class="btn" data-act="tt-pdf">${ic('file')}PDF</button>`;
    const stats = `<div class="tt-stats">
      <span class="tag">${ic('users')}<b>${nArt}</b> artiste${nArt > 1 ? 's' : ''} placé${nArt > 1 ? 's' : ''}</span>
      ${conf.length ? `<span class="tag ${confTodo ? 'warn' : 'good'}" ${confTodo ? 'data-act="tt-src" data-src="todo" style="cursor:pointer"' : ''}>${ic(confTodo ? 'flag' : 'check')}${confTodo ? `<b>${confTodo}</b> confirmé${confTodo > 1 ? 's' : ''} pas encore placé${confTodo > 1 ? 's' : ''}` : 'Tous les confirmés sont placés'}</span>` : ''}
      ${(() => { const L = t.stages.map((sg) => stageBudget(t, sg)), used = L.reduce((x, b) => x + b.used, 0), bt = L.reduce((x, b) => x + b.budget, 0), b = bt || st.budget; return used || b ? `<span class="tag ${b && used > b ? 'bad' : ''}" title="Prévu = cachets des artistes retenus + budgets des blocs encore sans cachet${bt ? ' · budget = somme des budgets des scènes' : b ? ' · budget artistique des Paramètres' : ''}">${ic('money')}Prévu <b>${money(used) || '0 CHF'}</b>${b ? ` / ${money(b)}` : ''}${b ? ` · ${used > b ? `+${money(used - b)}` : `reste ${money(b - used)}`}` : ''}</span>` : ''; })()}
      ${nBad ? `<span class="tag bad">${ic('spam')}<b>${nBad}</b> créneau${nBad > 1 ? 'x' : ''} en conflit</span>` : ''}
    </div>`;
    const days = `<div class="seg tt-days">${t.days.map((d) => { const n = live(t).filter((s) => s.dayId === d.id && artOf(s)).length; return `<button class="${d.id === S.tt.day ? 'on' : ''}" data-act="tt-day" data-id="${d.id}">${esc(d.label)}${n ? `<span class="n">${n}</span>` : ''}</button>`; }).join('')}</div>`;
    const tools = `<div class="tt-tools"><span class="muted">${day ? `${hm(range(day)[0])} → ${hm(range(day)[1])}` : ''}</span>
      <button class="btn sm ${S.tt.edit ? 'primary' : ''}" data-act="tt-edit" title="Poser, déplacer, redimensionner ou supprimer les emplacements. Désactivé : les emplacements sont fixes, tu ne bouges que les artistes.">${ic(S.tt.edit ? 'check' : 'edit')}${S.tt.edit ? 'Terminer les emplacements' : 'Modifier les emplacements'}</button>
      ${S.tt.edit ? `<button class="btn sm" data-act="tt-pack-all" title="Recale les passages de chaque scène les uns après les autres, avec un changement de plateau de ${t.changeover} min entre deux artistes">${ic('list')}Enchaîner tout (${t.changeover} min de changement)</button>` : ''}
      <span class="seg"><button data-act="tt-zoom" data-d="-1" title="Dézoomer">${ic('minus')}</button><button data-act="tt-zoom" data-d="1" title="Zoomer">${ic('plus')}</button></span></div>`;
    trackUndo(t);
    requestAnimationFrame(balanceArts);
    return `<div class="tt-page ${S.tt.edit ? 'edit' : 'fixed'}">
      ${head('Timetable', `${esc(edition())} · ${S.tt.edit ? 'mode emplacements : pose les blocs depuis la gauche, glisse-les pour les déplacer, tire le bas pour changer la durée' : 'emplacements fixes : glisse des artistes sur un bloc pour les mettre en pistes, clique sur le bloc pour en retenir un · Ctrl+Z annule'}`, right)}
      <div class="tt-bar">${days}${stats}<span class="sp"></span>${tools}</div>
      <div class="tt-main">${side(t, placed)}${day ? grid(t, day) : `<div class="card empty">${ic('calendar')}<h3>Aucun jour</h3><p>Ajoute un jour dans les réglages.</p><button class="btn" data-act="tt-config">${ic('gear')}Réglages</button></div>`}</div>
    </div>`;
  }

  const UNDO = []; let prevTT = null;
  function trackUndo(t) {
    const j = JSON.stringify(t);
    if (prevTT && prevTT.id === t.id && prevTT.j !== j) { UNDO.push(prevTT); if (UNDO.length > 60) UNDO.shift(); }
    prevTT = { id: t.id, j };
  }
  function undoTT() {
    const u = UNDO.pop(); if (!u) return;
    const t = all().find((x) => x.id === u.id); if (!t) return;
    const o = JSON.parse(u.j); Object.keys(t).forEach((k) => delete t[k]); Object.assign(t, o);
    prevTT = { id: t.id, j: u.j }; S.data.ttActive = t.id; save(); render();
  }
  document.addEventListener('keydown', (e) => {
    if (S.view !== 'timetable' || !(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== 'z' || e.shiftKey) return;
    if ($('#modal-root').children.length || /^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName)) return;
    e.preventDefault(); undoTT();
  });
  // répartit les artistes d'un bloc en rangées équilibrées (8 → 4 + 4 plutôt que 7 + 1), selon la largeur réelle
  function balanceArts() {
    $$('.tt-arts').forEach((g) => {
      const n = g.children.length, w = g.clientWidth; if (!n || !w) return;
      const fit = Math.max(1, Math.floor((w + 3) / 65));
      const rows = Math.ceil(n / Math.min(n, fit)), cols = Math.ceil(n / rows);
      g.style.gridTemplateColumns = `repeat(${cols}, minmax(0, 1fr))`;
    });
  }
  window.addEventListener('resize', () => S.view === 'timetable' && balanceArts());

  function side(t, placed) {
    const q = norm(S.tt.q);
    let L = S.tt.src === 'all' ? artists() : S.tt.src === 'todo' ? proposedArtists().filter((a) => !placed[a.id] && stOf(a) !== 'refuse') : proposedArtists();
    if (q) L = L.filter((a) => norm([a.name, a.styles.join(' '), a.city, a.country].join(' ')).includes(q));
    L = [...L].sort((a, b) => rank(a) - rank(b) || (b.priority || 0) - (a.priority || 0) || a.name.localeCompare(b.name, 'fr'));
    const more = L.length > 250; L = L.slice(0, 250);
    const item = (a) => {
      const pl = placed[a.id] || [];
      const where = pl.map((s) => `${(dayOf(t, s.dayId) || {}).label || ''} ${hm(s.start)}`).join(' · ');
      const pi = pl.length ? [] : live(t).filter((x) => (x.cands || []).includes(a.id));
      return `<div class="tt-item ${pl.length ? 'placed' : ''} ${stOf(a) === 'refuse' ? 'off' : ''}" data-ttnew="artist" data-id="${a.id}" title="Glisse sur la grille · clic = ouvrir la fiche (écouter)">
        ${avatar(a, 'sm')}<div class="tx"><b>${esc(a.name)}</b><span>${pl.length ? `${ic('clock')}${esc(where)}` : pi.length ? `<i class="pi">piste · ${esc(pi.map((x) => `${(dayOf(t, x.dayId) || {}).label || ''} ${hm(x.start)}`).join(' · '))}</i>` : esc([a.styles.slice(0, 2).join(', '), feeText(a)].filter(Boolean).join(' · ') || '—')}</span></div>
        ${stOf(a) ? `<span class="pill st-${stOf(a)} mini" title="${esc(STATUS_L[stOf(a)])}"></span>` : ''}</div>`;
    };
    return `<aside class="tt-side">
      ${S.tt.edit ? `<div class="tt-pal"><div class="lbl">Blocs</div>
        <div class="tt-item slot" data-ttnew="artist" data-id="" data-label="" title="Réserve un passage ; tu choisis (ou changes) l'artiste plus tard">${ic('user')}<div class="tx"><b>Bloc artiste</b><span>vide, artiste à choisir · ${t.setDur} min</span></div></div>
        <div class="tt-item brk" data-ttnew="break" data-dur="${t.changeover}" data-label="Changement de plateau">${ic('refresh')}<div class="tx"><b>Changement de plateau</b><span>${t.changeover} min</span></div></div>
        <div class="tt-item brk" data-ttnew="break" data-dur="30" data-label="Pause">${ic('clock')}<div class="tx"><b>Pause</b><span>30 min</span></div></div>
        <div class="tt-item free" data-ttnew="free" data-dur="30" data-label="Bloc libre">${ic('edit')}<div class="tx"><b>Bloc libre</b><span>ouverture des portes, discours…</span></div></div>
      </div>` : ''}
      <div class="tt-src"><div class="seg">${[['prop', 'Proposés'], ['todo', 'Pas placés'], ['all', 'Toute la base']].map(([k, l]) => `<button class="${S.tt.src === k ? 'on' : ''}" data-act="tt-src" data-src="${k}">${l}</button>`).join('')}</div>
        <div class="search">${ic('search')}<input id="tt-q" placeholder="Chercher un artiste…" value="${esc(S.tt.q)}" data-input="tt-q"></div></div>
      <div class="tt-list" data-keep-scroll="tt-list">${L.map(item).join('') || `<p class="muted" style="padding:10px;margin:0">${S.tt.src === 'prop' && !proposedArtists().length ? 'Aucun artiste proposé. Passe sur « Toute la base » ou ajoute des propositions.' : 'Aucun artiste.'}</p>`}${more ? '<p class="muted" style="padding:8px;margin:0;font-size:12px">… affine la recherche pour voir les autres</p>' : ''}</div>
      <div class="tt-hint">${S.tt.edit ? 'Glisse un bloc de la grille ici pour le supprimer.' : 'Glisse un artiste de la grille ici pour vider son emplacement.'}</div>
    </aside>`;
  }

  function grid(t, day) {
    const [s, e] = range(day), ppm = S.tt.zoom, H = (e - s) * ppm;
    const bad = conflicts(t, day.id), L = live(t).filter((x) => x.dayId === day.id);
    const cols = `58px repeat(${t.stages.length}, minmax(200px, 1fr))`;
    const hours = []; for (let m = Math.ceil(s / 60) * 60; m <= e; m += 60) hours.push(`<span style="top:${(m - s) * ppm}px">${hm(m)}</span>`);
    const off = (((60 - (s % 60)) % 60) * ppm), off2 = (((30 - (s % 30)) % 30) * ppm);
    const bg = `background-size:100% ${60 * ppm}px,100% ${30 * ppm}px;background-position:0 ${off}px,0 ${off2}px`;
    const headCol = (st) => {
      const l = L.filter((x) => x.stageId === st.id).sort((a, b) => a.start - b.start);
      const n = l.filter((x) => x.kind === 'artist').length, last = l.reduce((m, x) => Math.max(m, x.start + x.dur), 0);
      return `<div class="tt-sh"><div class="tt-sh1"><b>${esc(st.name)}</b><span class="muted">${n} set${n > 1 ? 's' : ''}${last ? ` · fin ${hm(last)}` : ''}</span></div>${budgetHtml(stageBudget(t, st), st)}<span class="sp"></span>${l.length ? `<button class="btn sm ghost icon" data-act="tt-pack" data-stage="${st.id}" title="Enchaîner les passages de cette scène (changements de plateau de ${t.changeover} min)">${ic('list')}</button>` : ''}</div>`;
    };
    return `<div class="tt-scroll" data-keep-scroll="tt-grid">
      <div class="tt-head" style="grid-template-columns:${cols}"><div></div>${t.stages.map(headCol).join('')}</div>
      <div class="tt-body" style="grid-template-columns:${cols};height:${H + 24}px">
        <div class="tt-axis">${hours.join('')}</div>
        ${t.stages.map((st) => `<div class="tt-col" data-ttcol="${st.id}" style="height:${H}px;${bg}">${L.filter((x) => x.stageId === st.id).map((x) => blk(x, s, ppm, bad)).join('')}</div>`).join('')}
      </div></div>`;
  }

  function blk(x, s, ppm, bad) {
    const a = artOf(x);
    const top = (x.start - s) * ppm, h = Math.max(8, x.dur * ppm - 2);
    const time = `${hm(x.start)}–${hm(x.start + x.dur)}`;
    const size = h < 30 ? 'xs' : h < 56 ? 'sm' : '';
    const color = a ? `--c:${styleColor(a.styles[0] || a.name)}` : '';
    const title = `${slotLabel(x)} · ${time} (${durTxt(x.dur)})${x.budget ? ` · budget ${money(x.budget)}` : ''}${bad.has(x.id) ? ' · CONFLIT : chevauche un autre créneau' : ''}${x.note ? ' · ' + x.note : ''}`;
    const C = x.kind === 'artist' ? candsOf(x) : [], others = C.filter((c) => !a || c.id !== a.id);
    // plusieurs artistes (retenu + pistes) : tous affichés, chaque ligne se partage la hauteur du bloc
    if (x.kind === 'artist' && others.length) {
      const L = a ? [a, ...others] : others, n = L.length;
      const headH = h >= 44 ? 18 : 0, bv = Number(x.budget) || 0;
      const rows = L.map((c) => { const over = bv && feeCHF(c) > bv; return `<div class="tt-a ${a && c.id === a.id ? 'on' : ''} ${over ? 'over' : ''}" data-art="${c.id}" title="${esc(c.name)}${a && c.id === a.id ? ' (retenu)' : ' (piste)'} · ${esc([c.styles.slice(0, 2).join(', '), feeText(c)].filter(Boolean).join(' · '))}${over ? ` · dépasse le budget du bloc (${esc(money(bv))})` : ''}" style="--c:${styleColor(c.styles[0] || c.name)}"><span class="av" style='background:${bgOf(c)}'>${c.photo ? '' : esc(initials(c.name))}</span><span class="nm">${a && c.id === a.id ? ic('check') : ''}${esc(c.name)}</span><span class="st">${esc([c.styles[0], feeText(c)].filter(Boolean).join(' · '))}</span></div>`; }).join('');
      return `<div class="tt-blk artist multi ${a ? '' : 'has-pistes'} ${bad.has(x.id) ? 'bad' : ''}" data-slot="${x.id}" style="top:${top}px;height:${h}px" title="${esc(title)}">
        ${headH ? `<div class="tt-bh"><b>${esc(x.label || (a ? '' : EMPTY))}</b><span class="tm">${time}</span><span class="n">${a ? 'retenu + ' + pistesTxt(others.length) : pistesTxt(n)}</span>${budChip(x, a)}</div>` : ''}
        <div class="tt-arts" style="--n:${n}">${rows}</div><div class="rz"></div></div>`;
    }
    const inner = a
      ? `${size ? '' : avatar(a, 'sm')}<div class="tx"><b>${esc(a.name)}${others.length ? ` <span class="tt-np" title="${esc(others.map((c) => c.name).join(', '))}">+${pistesTxt(others.length)}</span>` : ''}</b><span class="tm">${time} · ${durTxt(x.dur)}</span>${size ? '' : `<span>${esc([a.styles.slice(0, 2).join(', '), stOf(a) ? STATUS_L[stOf(a)] : 'pas proposé'].filter(Boolean).join(' · '))}</span>`}</div>`
      : x.kind === 'artist'
        ? `<div class="tx"><b>${esc(x.label || EMPTY)}${size && C.length ? ` <span class="tt-np">${pistesTxt(C.length)}</span>` : ''}</b><span class="tm">${time} · ${durTxt(x.dur)}</span>${size ? '' : C.length ? `<span class="tt-pl" title="${esc(C.map((c) => c.name).join(', '))}">${stack(C)}${esc(C.length <= 2 ? C.map((c) => c.name).join(' · ') : pistesTxt(C.length) + ' : ' + C.map((c) => c.name).join(', '))}</span>` : `<span>glisse des artistes ici (pistes)</span>`}</div>`
        : `<div class="tx"><b>${esc(x.label || (x.kind === 'break' ? 'Changement de plateau' : 'Bloc'))}</b><span class="tm">${time} · ${durTxt(x.dur)}</span></div>`;
    return `<div class="tt-blk ${x.kind} ${x.kind === 'artist' && !a ? 'empty' : ''} ${!a && C.length ? 'has-pistes' : ''} ${size} ${bad.has(x.id) ? 'bad' : ''} ${a && stOf(a) !== 'confirme' ? 'tent' : ''}" data-slot="${x.id}" style="top:${top}px;height:${h}px;${color}" title="${esc(title)}">${inner}${x.kind === 'artist' ? budChip(x, a) : ''}<div class="rz"></div></div>`;
  }

  // ---------- glisser-déposer (souris) ----------
  let D = null;
  const cleanup = (d) => { if (!d) return; $$('.tt-blk.swap').forEach((x) => x.classList.remove('swap')); d.ghost && d.ghost.remove(); d.prev && d.prev.remove(); d.el && d.el.classList.remove('dragging'); document.body.classList.remove('tt-dragging'); $$('.tt-side.drop').forEach((x) => x.classList.remove('drop')); };
  document.addEventListener('pointerdown', (e) => {
    if (S.view !== 'timetable' || e.button !== 0) return;
    if (e.target.closest('.tt-blk [data-act]')) return; // pastille budget : simple clic
    const rz =e.target.closest('.tt-blk .rz'), b = e.target.closest('.tt-blk'), n = e.target.closest('[data-ttnew]');
    if (!b && !n) return;
    const t = cur();
    if (b) {
      const sl = t.slots.find((x) => x.id === b.dataset.slot); if (!sl) return;
      const ta = e.target.closest('.tt-a'), aid = ta ? ta.dataset.art : sl.artistId;
      if (!S.tt.edit) D = aid && byId(aid) ? { mode: 'artist', sl, el: ta || b, aid } : { mode: 'click', sl, el: b };
      else D = rz ? { mode: 'resize', sl, el: b, dur: sl.dur } : { mode: 'move', sl, el: b, dur: sl.dur, grab: (e.clientY - b.getBoundingClientRect().top) / S.tt.zoom };
    } else {
      if (!S.tt.edit && n.dataset.ttnew !== 'artist') return;
      const kind = n.dataset.ttnew, dur = kind === 'artist' ? t.setDur : Number(n.dataset.dur) || t.changeover;
      D = { mode: 'new', kind, id: n.dataset.id, label: n.dataset.label || '', dur, grab: Math.min(10, dur / 3), el: n };
    }
    Object.assign(D, { t, x0: e.clientX, y0: e.clientY, moved: false });
    e.preventDefault();
  });
  document.addEventListener('pointermove', (e) => {
    if (!D) return;
    const d = D, t = d.t, day = dayOf(t, S.tt.day); if (!day) return;
    if (!d.moved) {
      if (Math.hypot(e.clientX - d.x0, e.clientY - d.y0) < 4) return;
      if (d.mode === 'click') return;
      d.moved = true; document.body.classList.add('tt-dragging');
      if (d.mode !== 'resize') {
        d.ghost = document.createElement('div'); d.ghost.className = 'tt-ghost';
        d.ghost.textContent = d.mode === 'artist' ? (byId(d.aid) || {}).name : d.mode === 'move' ? slotLabel(d.sl) : d.kind === 'artist' ? (d.id ? (byId(d.id) || {}).name : EMPTY) : d.label;
        document.body.appendChild(d.ghost);
        if (d.mode === 'move' || d.mode === 'artist') d.el.classList.add('dragging');
        d.prev = document.createElement('div'); d.prev.className = 'tt-prev';
      }
    }
    const [s, e2] = range(day), ppm = S.tt.zoom;
    const sc = $('.tt-scroll');
    if (sc) { const r = sc.getBoundingClientRect(); if (e.clientY > r.bottom - 40) sc.scrollTop += 14; else if (e.clientY < r.top + 60 && e.clientY > r.top - 30) sc.scrollTop -= 14; }
    if (d.mode === 'resize') {
      const r = d.el.parentElement.getBoundingClientRect();
      const end = Math.min(e2, snap(s + (e.clientY - r.top) / ppm));
      d.dur = Math.max(SNAP, end - d.sl.start);
      d.el.style.height = Math.max(8, d.dur * ppm - 2) + 'px';
      const tm = $('.tm', d.el); if (tm) tm.textContent = `${hm(d.sl.start)}–${hm(d.sl.start + d.dur)} · ${durTxt(d.dur)}`;
      return;
    }
    d.ghost.style.left = e.clientX + 14 + 'px'; d.ghost.style.top = e.clientY + 10 + 'px';
    const under = document.elementFromPoint(e.clientX, e.clientY);
    const col = under && under.closest('.tt-col');
    const onSide = (d.mode === 'move' || d.mode === 'artist') && under && under.closest('.tt-side');
    $$('.tt-side').forEach((x) => x.classList.toggle('drop', !!onSide));
    d.ghost.classList.toggle('del', !!onSide);
    $$('.tt-blk.swap').forEach((x) => x.classList.remove('swap'));
    d.swap = null;
    const ob = ((d.mode === 'new' && d.kind === 'artist' && d.id) || d.mode === 'artist') && under && under.closest('.tt-blk.artist');
    if (ob && !(d.sl && ob.dataset.slot === d.sl.id)) { ob.classList.add('swap'); d.swap = ob.dataset.slot; d.target = null; d.prev.remove(); return; }
    if (!col || !S.tt.edit || d.mode === 'artist') { d.target = null; d.prev.remove(); return; }
    const r = col.getBoundingClientRect();
    const raw = s + (e.clientY - r.top) / ppm - d.grab;
    let m = snap(raw);
    // aimant : colle au bloc voisin (fin du précédent ou début du suivant)
    const others = t.slots.filter((x) => x.dayId === day.id && x.stageId === col.dataset.ttcol && (!d.sl || x.id !== d.sl.id));
    let best = 8;
    others.forEach((x) => [x.start + x.dur, x.start - d.dur].forEach((c) => { if (Math.abs(raw - c) < best) { best = Math.abs(raw - c); m = c; } }));
    m = Math.max(s, Math.min(e2 - SNAP, m));
    d.target = { stageId: col.dataset.ttcol, start: m };
    if (d.prev.parentElement !== col) col.appendChild(d.prev);
    d.prev.style.top = (m - s) * ppm + 'px'; d.prev.style.height = Math.max(8, d.dur * ppm - 2) + 'px';
    d.prev.textContent = `${hm(m)} – ${hm(m + d.dur)}`;
  });
  const endDrag = (e, cancel) => {
    if (!D) return;
    const d = D; D = null; cleanup(d);
    if (cancel) return render();
    const t = d.t;
    if (!d.moved) {
      if (d.mode === 'move' || d.mode === 'artist' || d.mode === 'click') editSlot(d.sl.id);
      else if (d.mode === 'new' && d.kind === 'artist' && d.id) openArtist(d.id);
      return;
    }
    if (d.mode === 'resize') { d.sl.dur = d.dur; save(); return render(); }
    const under = document.elementFromPoint(e.clientX, e.clientY);
    if (d.mode === 'artist') {
      const to = d.swap && t.slots.find((x) => x.id === d.swap);
      if (to) return addPiste(t, to, d.aid); // plus d'échange : l'artiste devient une piste du bloc visé
      if (under && under.closest('.tt-side')) return dropFromSlot(t, d.sl, d.aid);
      return render();
    }
    if (d.swap) { const sl = t.slots.find((x) => x.id === d.swap); if (sl) return addPiste(t, sl, d.id); }
    if (!d.target) {
      if (d.mode === 'move' && under && under.closest('.tt-side')) removeSlot(t, d.sl);
      else render();
      return;
    }
    if (d.mode === 'move') { Object.assign(d.sl, { stageId: d.target.stageId, start: d.target.start, dayId: S.tt.day }); delete d.sl.auto; }
    else {
      t.slots.push({ id: uid(), dayId: S.tt.day, stageId: d.target.stageId, start: d.target.start, dur: d.dur, kind: d.kind, artistId: d.kind === 'artist' ? d.id || undefined : undefined, label: d.kind === 'artist' ? '' : d.label });
    }
    save(); render();
  };
  document.addEventListener('pointerup', (e) => endDrag(e, false));
  document.addEventListener('pointercancel', (e) => endDrag(e, true));

  // retire un artiste d'un bloc (retenu ou piste), l'emplacement reste
  function dropFromSlot(t, sl, id) {
    const snap = JSON.stringify({ a: sl.artistId, c: sl.cands });
    if (sl.artistId === id) delete sl.artistId;
    sl.cands = (sl.cands || []).filter((x) => x !== id); if (!sl.cands.length) delete sl.cands;
    save(); render();
  }
  // ajoute un artiste aux pistes d'un bloc (toast : le retenir tout de suite)
  function addPiste(t, sl, id) {
    const a = byId(id); if (!a) return render();
    sl.cands = sl.cands || [];
    if (sl.artistId === id || sl.cands.includes(id)) { render(); return; }
    sl.cands.push(id); save(); render();
    const n = candsOf(sl).length;
  }
  // change (ou vide) l'artiste d'un bloc, le bloc garde sa place
  function setArtist(t, sl, id) {
    const old = sl.artistId;
    if ((old || '') === (id || '')) return render();
    if (id) sl.artistId = id; else delete sl.artistId;
    save(); render();
    const a = id ? byId(id) : null, pl = id ? placedMap(t)[id] || [] : [];
  }

  // artiste glissé d'un bloc à un autre : échange (ou déplacement si le bloc d'arrivée est vide)
  function swapArtists(t, from, to) {
    const a = from.artistId, b = to.artistId;
    if (b) from.artistId = b; else delete from.artistId;
    to.artistId = a;
    save(); render();
    const na = (byId(a) || {}).name, nb = b ? (byId(b) || {}).name : '';
  }

  function removeSlot(t, sl) {
    const i = t.slots.indexOf(sl); if (i < 0) return;
    t.slots.splice(i, 1); save(); render();
  }

  // recale les passages d'une scène les uns après les autres, avec un changement de plateau entre deux artistes
  function pack(t, dayId, stageId) {
    const L = t.slots.filter((x) => x.dayId === dayId && x.stageId === stageId && !x.auto).sort((a, b) => a.start - b.start);
    t.slots = t.slots.filter((x) => !(x.dayId === dayId && x.stageId === stageId && x.auto));
    if (!L.length) return;
    let m = L[0].start;
    L.forEach((x, i) => {
      x.start = m; m += x.dur;
      const nx = L[i + 1];
      if (x.kind === 'artist' && nx && nx.kind === 'artist' && t.changeover) { t.slots.push({ id: uid(), dayId, stageId, start: m, dur: t.changeover, kind: 'break', label: 'Changement de plateau', auto: true }); m += t.changeover; }
    });
  }
  function withUndo(t, label, fn) {
    const snap0 = JSON.stringify(t.slots);
    fn(); save(); render();
  }

  // ---------- modifier un créneau ----------
  function editSlot(id) {
    const t = cur(), sl = t.slots.find((x) => x.id === id); if (!sl) return;
    const isA = sl.kind === 'artist';
    let a = artOf(sl), pick = a ? a.id : '', cands = (sl.cands || []).filter((id) => byId(id));
    const cand = (q) => {
      const nq = norm(q), placed = placedMap(t);
      let L = nq ? artists().filter((x) => norm([x.name, x.styles.join(' '), x.city, x.country].join(' ')).includes(nq)) : proposedArtists();
      L = [...L].sort((x, y) => rank(x) - rank(y) || (y.priority || 0) - (x.priority || 0) || x.name.localeCompare(y.name, 'fr')).slice(0, 40);
      return L.map((x) => `<div class="it ${x.id === pick ? 'on' : ''}">${avatar(x, 'sm')}<div class="tx"><b>${esc(x.name)}</b><span>${esc([x.styles.slice(0, 2).join(', '), feeText(x), placed[x.id] && x.id !== sl.artistId ? 'déjà placé' : ''].filter(Boolean).join(' · '))}</span></div>${pill(stOf(x)) || ''}
        ${cands.includes(x.id) ? '<span class="muted" style="font-size:12px">en piste</span>' : `<button class="btn sm" data-ts-add="${x.id}">${ic('plus')}Piste</button>`}<button class="btn sm ${x.id === pick ? 'primary' : ''}" data-ts-pick="${x.id}">${x.id === pick ? 'Retenu' : 'Retenir'}</button></div>`).join('') || '<p class="muted" style="margin:6px">Aucun artiste.</p>';
    };
    const pistes = () => {
      const L = cands.map(byId).filter(Boolean);
      if (!L.length) return `<p class="muted" style="margin:4px 0 0;font-size:13px">Aucune piste. Ajoute des artistes envisagés pour ce créneau (bouton « Piste » ci-dessous, ou glisse-les sur le bloc), tu retiendras le bon plus tard.</p>`;
      return L.map((x) => `<div class="it ${x.id === pick ? 'on' : ''}">${avatar(x, 'sm')}<div class="tx"><b>${esc(x.name)}</b><span>${esc([x.styles.slice(0, 2).join(', '), origin(x), feeText(x)].filter(Boolean).join(' · '))}</span></div>${pill(stOf(x)) || ''}
        <button class="btn sm ghost icon" data-ts-listen="${x.id}" title="Ouvrir la fiche (écouter)">${ic('play')}</button><button class="btn sm ${x.id === pick ? 'primary' : ''}" data-ts-pick="${x.id}">${x.id === pick ? 'Retenu' : 'Retenir'}</button><button class="btn sm ghost icon" data-ts-rm="${x.id}" title="Retirer des pistes">${ic('x')}</button></div>`).join('');
    };
    const cardA = () => { const x = pick ? byId(pick) : null; return x ? `<div class="it" data-ts-open style="cursor:pointer">${avatar(x)}<div class="tx"><b>${esc(x.name)}</b><span>${esc([x.styles.join(', '), origin(x), feeText(x)].filter(Boolean).join(' · '))}</span></div>${pill(stOf(x)) || '<span class="muted" style="font-size:12px">pas proposé</span>'}<button class="btn sm" data-ts-clear title="Garder le bloc sans artiste">${ic('x')}Vider</button></div>` : `<div class="it"><div class="av empty">${ic('user')}</div><div class="tx"><b>${EMPTY}</b><span>choisis un artiste ci-dessous</span></div></div>`; };
    modal({
      title: isA ? `${esc(sl.label || 'Bloc artiste')} · ${(dayOf(t, sl.dayId) || {}).label || ''} ${hm(sl.start)}` : 'Bloc',
      body: `${isA ? `<div class="ts-h">Retenu</div><div class="mini-list" id="ts-cur" style="margin-bottom:6px">${cardA()}</div>
        <div class="ts-h">Pistes pour ce créneau <span class="muted" id="ts-pn">${cands.length || ''}</span></div><div class="mini-list" id="ts-pistes" style="margin-bottom:10px">${pistes()}</div>
        <div class="search" style="margin-bottom:6px">${ic('search')}<input id="ts-q" style="width:100%" placeholder="Chercher dans la base (vide = artistes proposés)"></div>
        <div class="mini-list" id="ts-list" style="max-height:30vh;overflow:auto">${cand('')}</div>
        <div style="display:flex;gap:12px;margin-top:10px"><div class="field" style="flex:2;min-width:0"><label>Nom du bloc (affiché tant qu'il n'y a pas d'artiste)</label><input id="ts-label" value="${esc(sl.label || '')}" placeholder="ex. Tête d'affiche, DJ local, B2B surprise…"></div>
          <div class="field" style="flex:1;min-width:0"><label>Budget du bloc (CHF)</label><input id="ts-bud" inputmode="numeric" value="${sl.budget ? Math.round(sl.budget) : ''}" placeholder="aucun (ex. 4,5k)"></div></div>`
        : `<div class="field"><label>Texte du bloc</label><input id="ts-label" value="${esc(sl.label || '')}"></div>`}
        <div class="form" style="padding:12px 0 0">
          <div class="field half"><label>Jour</label><select id="ts-day">${t.days.map((d) => `<option value="${d.id}" ${d.id === sl.dayId ? 'selected' : ''}>${esc(d.label)}</option>`).join('')}</select></div>
          <div class="field half"><label>Scène</label><select id="ts-stage">${t.stages.map((x) => `<option value="${x.id}" ${x.id === sl.stageId ? 'selected' : ''}>${esc(x.name)}</option>`).join('')}</select></div>
          <div class="field third"><label>Début</label><input type="time" id="ts-start" value="${hm(sl.start)}"></div>
          <div class="field third"><label>Durée (min)</label><input type="number" id="ts-dur" min="5" step="5" value="${sl.dur}"></div>
          <div class="field third"><label>Fin</label><input type="time" id="ts-end" value="${hm(sl.start + sl.dur)}"></div>
          <div class="field full"><label>Note</label><input id="ts-note" value="${esc(sl.note || '')}" placeholder="ex. line check 20 min avant, B2B, set spécial…"></div>
        </div>`,
      foot: `<button class="btn danger" id="ts-del">${ic('trash')}Retirer</button><span class="sp"></span><button class="btn" id="ts-x">Annuler</button><button class="btn primary" id="ts-ok">${ic('check')}Enregistrer</button>`,
      onMount: (w, close) => {
        const st = $('#ts-start', w), du = $('#ts-dur', w), en = $('#ts-end', w);
        du.oninput = () => { en.value = hm(toMin(st.value) + (Number(du.value) || 0)); };
        st.oninput = du.oninput;
        en.oninput = () => { let d = toMin(en.value) - toMin(st.value); if (d <= 0) d += 1440; du.value = d; };
        $('#ts-x', w).onclick = close;
        if (isA) {
          const redraw = () => { $('#ts-cur', w).innerHTML = cardA(); $('#ts-pistes', w).innerHTML = pistes(); $('#ts-pn', w).textContent = cands.length || ''; $('#ts-list', w).innerHTML = cand($('#ts-q', w).value); };
          $('#ts-q', w).oninput = redraw;
          const onPick = (e) => {
            const p = e.target.closest('[data-ts-pick]'), ad = e.target.closest('[data-ts-add]'), rm = e.target.closest('[data-ts-rm]'), li = e.target.closest('[data-ts-listen]');
            if (li) { close(); return openArtist(li.dataset.tsListen); }
            if (p) pick = pick === p.dataset.tsPick ? '' : p.dataset.tsPick;
            else if (ad) { if (!cands.includes(ad.dataset.tsAdd)) cands.push(ad.dataset.tsAdd); }
            else if (rm) { cands = cands.filter((x) => x !== rm.dataset.tsRm); if (pick === rm.dataset.tsRm) pick = ''; }
            else return;
            redraw();
          };
          $('#ts-list', w).onclick = onPick; $('#ts-pistes', w).onclick = onPick;
          $('#ts-cur', w).onclick = (e) => {
            if (e.target.closest('[data-ts-clear]')) { pick = ''; return redraw(); }
            if (e.target.closest('[data-ts-open]') && pick) { close(); openArtist(pick); }
          };
        }
        $('#ts-del', w).onclick = () => { close(); removeSlot(t, sl); };
        $('#ts-ok', w).onclick = () => {
          const day = dayOf(t, $('#ts-day', w).value), [s] = range(day);
          let m = toMin(st.value); if (m < s) m += 1440;
          Object.assign(sl, { dayId: day.id, stageId: $('#ts-stage', w).value, start: m, dur: Math.max(SNAP, Number(du.value) || sl.dur), note: $('#ts-note', w).value.trim() });
          if (!isA || !a || $('#ts-label', w)) sl.label = $('#ts-label', w).value.trim();
          if (isA) {
            if (pick) sl.artistId = pick; else delete sl.artistId; if (cands.length) sl.cands = cands; else delete sl.cands;
            const bv = parseCHF($('#ts-bud', w).value); if (bv) sl.budget = bv; else if (bv === 0) delete sl.budget;
          }
          delete sl.auto;
          if (day.id !== S.tt.day) S.tt.day = day.id;
          close(); save(); render();
        };
      },
    });
  }

  // ---------- réglages (jours, horaires, scènes) ----------
  function config(t, isNew) {
    const dr = JSON.parse(JSON.stringify({ name: t.name, setDur: t.setDur, changeover: t.changeover, days: t.days, stages: t.stages }));
    const body = () => `<div class="form" style="padding:0">
        <div class="field full"><label>Nom de la version</label><input data-k="name" value="${esc(dr.name)}" placeholder="ex. Version A, Test tête d'affiche samedi…"></div>
        <div class="field half"><label>Durée d'un set par défaut (min)</label><input type="number" min="5" step="5" data-k="setDur" value="${dr.setDur}"></div>
        <div class="field half"><label>Changement de plateau (min)</label><input type="number" min="0" step="5" data-k="changeover" value="${dr.changeover}"></div>
        <h4>Scènes</h4>
        <div class="full tt-cfg">${dr.stages.map((s, i) => `<div class="r"><input data-st="${i}" value="${esc(s.name)}" placeholder="Nom de la scène" style="flex:2"><span class="muted">budget</span><input type="number" min="0" step="100" data-sb="${i}" value="${s.budget || ''}" placeholder="CHF" style="width:110px">${dr.stages.length > 1 ? `<button type="button" class="btn sm ghost icon" data-delst="${i}" title="Supprimer">${ic('x')}</button>` : ''}</div>`).join('')}
          <button type="button" class="btn sm" data-addst>${ic('plus')}Ajouter une scène</button></div>
        <h4>Jours et horaires</h4>
        <div class="full tt-cfg">${dr.days.map((d, i) => `<div class="r"><input data-dl="${i}" value="${esc(d.label)}" placeholder="Nom (ex. Vendredi)" style="flex:1.4"><input type="date" data-dd="${i}" value="${esc(d.date || '')}"><span class="muted">de</span><input type="time" data-ds="${i}" value="${esc(d.start)}"><span class="muted">à</span><input type="time" data-de="${i}" value="${esc(d.end)}">${dr.days.length > 1 ? `<button type="button" class="btn sm ghost icon" data-delday="${i}" title="Supprimer">${ic('x')}</button>` : ''}</div>`).join('')}
          <button type="button" class="btn sm" data-addday>${ic('plus')}Ajouter un jour</button>
          <div class="hint">Une heure de fin plus petite que le début = le lendemain (ex. 18:00 → 03:00).</div></div>
      </div>`;
    const read = (w) => {
      $$('[data-k]', w).forEach((i) => (dr[i.dataset.k] = i.type === 'number' ? Math.max(0, Number(i.value) || 0) : i.value.trim()));
      $$('[data-st]', w).forEach((i) => (dr.stages[+i.dataset.st].name = i.value.trim()));
      $$('[data-sb]', w).forEach((i) => (dr.stages[+i.dataset.sb].budget = Number(i.value) || 0));
      [['dl', 'label'], ['dd', 'date'], ['ds', 'start'], ['de', 'end']].forEach(([k, f]) => $$(`[data-${k}]`, w).forEach((i) => (dr.days[+i.dataset[k]][f] = i.value.trim())));
    };
    modal({
      title: isNew ? 'Nouvelle timetable' : 'Réglages de la timetable', wide: true,
      body: `<div id="tt-cfg">${body()}</div>`,
      foot: `${isNew ? '' : `<button class="btn danger" id="cf-del">${ic('trash')}Supprimer cette version</button>`}<span class="sp"></span><button class="btn" id="cf-x">Annuler</button><button class="btn primary" id="cf-ok">${ic('check')}${isNew ? 'Créer' : 'Enregistrer'}</button>`,
      onMount: (w, close) => {
        const box = $('#tt-cfg', w);
        box.onclick = (e) => {
          const b = e.target.closest('button'); if (!b) return;
          read(w);
          if (b.hasAttribute('data-addst')) dr.stages.push({ id: uid(), name: `Scène ${dr.stages.length + 1}` });
          else if (b.dataset.delst) dr.stages.splice(+b.dataset.delst, 1);
          else if (b.hasAttribute('data-addday')) { const p = dr.days[dr.days.length - 1]; let date = ''; if (p && p.date) { const x = new Date(p.date + 'T12:00'); x.setDate(x.getDate() + 1); date = x.toISOString().slice(0, 10); } dr.days.push({ id: uid(), label: `Jour ${dr.days.length + 1}`, date, start: p ? p.start : '18:00', end: p ? p.end : '03:00' }); }
          else if (b.dataset.delday) dr.days.splice(+b.dataset.delday, 1);
          box.innerHTML = body();
        };
        $('#cf-x', w).onclick = close;
        if (!isNew) $('#cf-del', w).onclick = async () => {
          if (!(await confirmBox(`Supprimer la version « ${esc(t.name)} » et ses ${live(t).length} créneaux ?`, 'Supprimer'))) return;
          S.data.timetables = all().filter((x) => x !== t); S.data.ttActive = ''; save(); close(); render();
        };
        $('#cf-ok', w).onclick = async () => {
          read(w);
          dr.days.forEach((d) => { d.start = d.start || '18:00'; d.end = d.end || '03:00'; d.label = d.label || 'Jour'; });
          dr.stages.forEach((s, i) => (s.name = s.name || `Scène ${i + 1}`));
          const dayIds = new Set(dr.days.map((d) => d.id)), stIds = new Set(dr.stages.map((s) => s.id));
          const lost = t.slots.filter((x) => !dayIds.has(x.dayId) || !stIds.has(x.stageId));
          if (lost.length && !(await confirmBox(`${lost.length} créneau${lost.length > 1 ? 'x' : ''} sur un jour ou une scène supprimés ${lost.length > 1 ? 'seront retirés' : 'sera retiré'}. Continuer ?`, 'Continuer'))) return;
          Object.assign(t, { name: dr.name || 'Sans nom', setDur: dr.setDur || 60, changeover: dr.changeover, days: dr.days, stages: dr.stages });
          t.slots = t.slots.filter((x) => dayIds.has(x.dayId) && stIds.has(x.stageId));
          if (isNew) all().push(t);
          S.data.ttActive = t.id; save(); close(); render();
        };
      },
    });
  }

  // ---------- PDF ----------
  function pdfHtml(t) {
    const st = settings();
    const pages = t.days.map((day) => {
      const L = live(t).filter((x) => x.dayId === day.id);
      return `<div class="pg"><div class="k">${esc(st.edition)} · ${esc(t.name)}</div><h1>${esc(day.label)}${day.date ? ` <small>${fmtDate(day.date, { day: 'numeric', month: 'long', year: 'numeric' })}</small>` : ''}</h1>
        <div class="cols">${t.stages.map((sg) => `<div class="c"><h2>${esc(sg.name)}</h2>${L.filter((x) => x.stageId === sg.id).sort((a, b) => a.start - b.start).map((x) => {
          const a = artOf(x);
          const C = candsOf(x);
          if (!a && x.kind === 'artist') return `<div class="r"><span class="t">${hm(x.start)}–${hm(x.start + x.dur)}</span><div><b class="tbd">${esc(x.label || 'À définir')}</b>${x.label ? ' <span class="tent">À définir</span>' : ''}${C.length ? `<div class="m">Pistes : ${esc(C.map((c) => c.name).join(', '))}</div>` : ''}${x.note ? `<div class="m">${esc(x.note)}</div>` : ''}</div></div>`;
          return a ? `<div class="r"><span class="t">${hm(x.start)}–${hm(x.start + x.dur)}</span><div><b>${esc(a.name)}</b>${stOf(a) && stOf(a) !== 'confirme' ? ` <span class="tent">${esc(STATUS_L[stOf(a)])}</span>` : ''}<div class="m">${esc([a.styles.join(', '), origin(a)].filter(Boolean).join(' · '))}${x.note ? ' · ' + esc(x.note) : ''}</div></div></div>`
            : `<div class="r b"><span class="t">${hm(x.start)}–${hm(x.start + x.dur)}</span><div>${esc(x.label || 'Pause')}</div></div>`;
        }).join('') || '<p class="m">—</p>'}</div>`).join('')}</div></div>`;
    }).join('');
    return `<!doctype html><html lang="fr"><head><meta charset="utf-8"><style>
      @page { size: A4 landscape; margin: 0; } * { box-sizing: border-box; } body { margin: 0; font-family: "Segoe UI", system-ui, sans-serif; color: #0f1a2e; font-size: 10pt; }
      .pg { padding: 12mm 14mm; page-break-after: always; } .pg:last-child { page-break-after: auto; }
      .k { color: #1463f3; font-size: 8.5pt; letter-spacing: 1.5px; text-transform: uppercase; font-weight: 700; }
      h1 { font-size: 22pt; margin: 2px 0 6mm; } h1 small { font-size: 12pt; color: #7a8699; font-weight: 500; }
      .cols { display: flex; gap: 6mm; } .c { flex: 1; min-width: 0; } h2 { font-size: 12pt; margin: 0 0 3mm; padding-bottom: 2mm; border-bottom: 2px solid #0f1a2e; }
      .r { display: flex; gap: 4mm; padding: 2.4mm 0; border-bottom: 1px solid #e2e6ee; page-break-inside: avoid; } .t { font-variant-numeric: tabular-nums; font-weight: 700; white-space: nowrap; width: 25mm; flex: none; }
      .r b { font-size: 11pt; } .m { color: #6b778c; font-size: 8.5pt; margin-top: 1px; } .r.b { color: #7a8699; font-style: italic; font-size: 9pt; padding: 1.4mm 0; }
      .tbd { color: #7a8699; font-style: italic; } .tent { font-size: 7.5pt; background: #fff2db; color: #a15c00; padding: 1px 6px; border-radius: 8px; font-weight: 700; }
    </style></head><body>${pages}</body></html>`;
  }

  // ---------- actions ----------
  Object.assign(ACT, {
    'tt-edit': () => { S.tt.edit = !S.tt.edit; render(); },
    'tt-day': (el) => { S.tt.day = el.dataset.id; render(); },
    'tt-src': (el) => { S.tt.src = el.dataset.src; render(); },
    'tt-zoom': (el) => { const i = ZOOMS.indexOf(S.tt.zoom); S.tt.zoom = ZOOMS[Math.max(0, Math.min(ZOOMS.length - 1, (i < 0 ? 2 : i) + Number(el.dataset.d)))]; render(); },
    'tt-config': () => config(cur(), false),
    'tt-new': () => { const c = cur(), t = defaultTT(`Version ${versions().length + 1}`); t.days = JSON.parse(JSON.stringify(c.days)); t.stages = JSON.parse(JSON.stringify(c.stages)); t.setDur = c.setDur; t.changeover = c.changeover; config(t, true); },
    'tt-dup': () => {
      const c = cur(), t = JSON.parse(JSON.stringify(c));
      t.id = uid(); t.name = `${c.name} (variante)`; t.createdAt = new Date().toISOString(); t.slots.forEach((x) => (x.id = uid()));
      all().push(t); S.data.ttActive = t.id; save(); render();
    },
    'tt-bud-stage': (el) => {
      const st = stageOf(cur(), el.dataset.stage); if (!st) return;
      budgetEdit(el, st.budget, `Budget ${st.name}`, (v) => { st.budget = v; save(); render(); });
    },
    'tt-bud-slot': (el) => {
      const x = cur().slots.find((y) => y.id === el.dataset.id); if (!x) return;
      budgetEdit(el, x.budget, `Budget ${slotLabel(x)}`, (v) => { if (v) x.budget = v; else delete x.budget; save(); render(); });
    },
    'tt-pack': (el) => { const t = cur(); withUndo(t, `${(stageOf(t, el.dataset.stage) || {}).name} : passages enchaînés`, () => pack(t, S.tt.day, el.dataset.stage)); },
    'tt-pack-all': () => { const t = cur(); withUndo(t, 'Passages enchaînés sur toutes les scènes', () => t.stages.forEach((s) => pack(t, S.tt.day, s.id))); },
    'tt-pdf': async () => {
      const t = cur();
      const r = await window.bv.exportPdf(pdfHtml(t), `${(settings().edition || 'Festival').replace(/[^\w -]/g, '')} - Timetable ${t.name.replace(/[^\w -]/g, '')}.pdf`);
      if (r && r.error) toast(r.error, { error: true });
    },
  });


  // ---------- pilotage par Orbiz (chaque action s'annule depuis le toast) ----------
  const toMinIn = (t, day, hhmm) => { const [s0] = range(day); let m = toMin(hhmm); if (m < s0) m += 1440; return m; };
  const findIn = (L, v, key = 'name') => { if (!v) return null; const n = norm(v); return L.find((x) => x.id === v) || L.find((x) => norm(x[key]) === n) || L.find((x) => norm(x[key]).includes(n)); };
  const artistOf = (v) => (v ? byId(v) || artists().find((a) => norm(a.name) === norm(v)) || artists().find((a) => norm(a.name).includes(norm(v))) : null);
  function agentDo(label, fn) {
    const t = cur(), snap = JSON.stringify(t);
    let r;
    try { r = fn(t); } catch (e) { return { error: String(e.message || e) }; }
    if (r && r.error) return r;
    if (prevTT && prevTT.id === t.id) { UNDO.push({ id: t.id, j: snap }); prevTT = { id: t.id, j: JSON.stringify(t) }; }
    save(); if (S.view === 'timetable') render();
    return { ok: true, ...(r || {}) };
  }
  const slotOf = (t, id) => { const x = t.slots.find((y) => y.id === id); if (!x) throw new Error(`Bloc ${id} introuvable : utilise get_timetable pour avoir les slot_id.`); return x; };
  const where = (t, x) => `${(dayOf(t, x.dayId) || {}).label} ${hm(x.start)} · ${(stageOf(t, x.stageId) || {}).name}`;
  const agent = {
    place_artist({ slot_id, artist }) {
      const a = artistOf(artist); if (!a) return { error: `Artiste « ${artist} » introuvable dans la base.` };
      return agentDo(`${a.name} placé`, (t) => { const x = slotOf(t, slot_id); if (x.kind !== 'artist') throw new Error('Ce bloc n’est pas un bloc artiste (pause ou bloc libre).'); const old = artOf(x); x.artistId = a.id; return { bloc: where(t, x), remplace: old ? old.name : undefined }; });
    },
    swap_artists({ slot_a, slot_b }) {
      return agentDo('artistes échangés', (t) => { const x = slotOf(t, slot_a), y = slotOf(t, slot_b); const a = x.artistId, b = y.artistId; if (b) x.artistId = b; else delete x.artistId; if (a) y.artistId = a; else delete y.artistId; return {}; });
    },
    add_candidates({ slot_id, artists: L = [] }) {
      const A = (Array.isArray(L) ? L : [L]).map((v) => [v, artistOf(v)]);
      const miss = A.filter(([, a]) => !a).map(([v]) => v);
      if (miss.length === A.length) return { error: `Artiste(s) introuvable(s) : ${miss.join(', ')}` };
      return agentDo('pistes ajoutées', (t) => { const x = slotOf(t, slot_id); if (x.kind !== 'artist') throw new Error('Ce bloc n’est pas un bloc artiste.'); x.cands = x.cands || []; A.forEach(([, a]) => a && !x.cands.includes(a.id) && x.cands.push(a.id)); return { bloc: where(t, x), pistes: candsOf(x).map((c) => c.name), introuvables: miss.length ? miss : undefined }; });
    },
    remove_candidate({ slot_id, artist }) {
      const a = artistOf(artist); if (!a) return { error: `Artiste « ${artist} » introuvable.` };
      return agentDo(`${a.name} retiré des pistes`, (t) => { const x = slotOf(t, slot_id); x.cands = (x.cands || []).filter((id) => id !== a.id); if (!x.cands.length) delete x.cands; });
    },
    clear_slot({ slot_id }) { return agentDo('bloc vidé', (t) => { const x = slotOf(t, slot_id); delete x.artistId; return { bloc: where(t, x) }; }); },
    rename_slot({ slot_id, label }) { return agentDo('bloc renommé', (t) => { slotOf(t, slot_id).label = String(label || '').trim(); }); },
    set_budget({ stage, slot_id, budget_chf }) {
      const v = parseCHF(budget_chf); if (v == null) return { error: `Montant « ${budget_chf} » illisible.` };
      if (slot_id) return agentDo('budget du bloc modifié', (t) => { const x = slotOf(t, slot_id); if (x.kind !== 'artist') throw new Error('Ce bloc n’est pas un bloc artiste.'); if (v) x.budget = v; else delete x.budget; return { bloc: where(t, x), budget_chf: v || undefined }; });
      if (stage) return agentDo('budget de la scène modifié', (t) => { const st = findIn(t.stages, stage); if (!st) throw new Error(`Scène « ${stage} » introuvable.`); st.budget = v; return { scene: st.name, budget_chf: v || undefined, prevu_chf: Math.round(stageBudget(t, st).used) }; });
      return { error: 'Donne slot_id (budget d’un bloc) ou stage (budget d’une scène).' };
    },
    add_slot({ day, stage, start, duration_min, kind = 'artist', artist, label = '', note = '', budget_chf }) {
      return agentDo('bloc ajouté', (t) => {
        const d = findIn(t.days, day, 'label'), st = findIn(t.stages, stage); if (!d) throw new Error(`Jour « ${day} » introuvable.`); if (!st) throw new Error(`Scène « ${stage} » introuvable.`);
        const a = artist ? artistOf(artist) : null; if (artist && !a) throw new Error(`Artiste « ${artist} » introuvable.`);
        const k = ['artist', 'break', 'free'].includes(kind) ? kind : 'artist';
        const x = { id: uid(), dayId: d.id, stageId: st.id, start: toMinIn(t, d, start), dur: Math.max(5, Number(duration_min) || (k === 'artist' ? t.setDur : t.changeover)), kind: k, label: label || (k === 'break' ? 'Changement de plateau' : ''), note };
        if (a && k === 'artist') x.artistId = a.id;
        if (k === 'artist' && parseCHF(budget_chf)) x.budget = parseCHF(budget_chf);
        t.slots.push(x); return { slot_id: x.id, bloc: where(t, x) };
      });
    },
    update_slot({ slot_id, day, stage, start, duration_min, note, kind, budget_chf }) {
      return agentDo('bloc modifié', (t) => {
        const x = slotOf(t, slot_id);
        if (day) { const d = findIn(t.days, day, 'label'); if (!d) throw new Error(`Jour « ${day} » introuvable.`); x.dayId = d.id; }
        if (stage) { const st = findIn(t.stages, stage); if (!st) throw new Error(`Scène « ${stage} » introuvable.`); x.stageId = st.id; }
        if (start) x.start = toMinIn(t, dayOf(t, x.dayId), start);
        if (duration_min) x.dur = Math.max(5, Number(duration_min));
        if (note !== undefined) x.note = note;
        if (kind && ['artist', 'break', 'free'].includes(kind)) { x.kind = kind; if (kind !== 'artist') { delete x.artistId; delete x.budget; } }
        if (budget_chf != null && x.kind === 'artist') { const v = parseCHF(budget_chf); if (v == null) throw new Error(`Montant « ${budget_chf} » illisible.`); if (v) x.budget = v; else delete x.budget; }
        delete x.auto; return { bloc: where(t, x) };
      });
    },
    remove_slot({ slot_id }) { return agentDo('bloc supprimé', (t) => { const x = slotOf(t, slot_id); t.slots = t.slots.filter((y) => y !== x); }); },
    pack_stage({ day, stage }) {
      return agentDo('passages enchaînés', (t) => { const d = findIn(t.days, day, 'label') || dayOf(t, S.tt.day); const L = stage ? [findIn(t.stages, stage)] : t.stages; if (!d || L.includes(undefined)) throw new Error('Jour ou scène introuvable.'); L.forEach((st) => pack(t, d.id, st.id)); });
    },
    // réglages : scènes (nom, budget), jours (nom, date, horaires), durées par défaut. Les listes données remplacent les actuelles ;
    // garder l'id d'une scène / d'un jour existant conserve ses blocs, sinon ses blocs sont supprimés.
    configure_timetable({ name, set_duration_min, changeover_min, stages, days }) {
      return agentDo('réglages de la timetable modifiés', (t) => {
        if (name) t.name = name;
        if (set_duration_min) t.setDur = Number(set_duration_min);
        if (changeover_min != null) t.changeover = Number(changeover_min);
        if (Array.isArray(stages)) t.stages = stages.map((x) => { const o = t.stages.find((y) => y.id === x.id) || findIn(t.stages, x.name) || { id: uid() }; return { ...o, name: x.name || o.name || 'Scène', budget: x.budget != null ? Number(x.budget) || 0 : o.budget || 0 }; });
        if (Array.isArray(days)) t.days = days.map((x) => { const o = t.days.find((y) => y.id === x.id) || findIn(t.days, x.label, 'label') || { id: uid() }; return { ...o, label: x.label || o.label || 'Jour', date: x.date ?? o.date ?? '', start: x.start || o.start || '18:00', end: x.end || o.end || '03:00' }; });
        const ds = new Set(t.days.map((d) => d.id)), ss = new Set(t.stages.map((x) => x.id)), n0 = t.slots.length;
        t.slots = t.slots.filter((x) => ds.has(x.dayId) && ss.has(x.stageId));
        if (!t.days.some((d) => d.id === S.tt.day)) S.tt.day = (t.days[0] || {}).id || '';
        return { blocs_supprimes: n0 - t.slots.length || undefined };
      });
    },
    timetable_version({ action = 'select', version, name }) {
      const t0 = cur();
      if (action === 'select') { const v = findIn(versions(), version); if (!v) return { error: 'Version introuvable.' }; S.data.ttActive = v.id; S.tt.day = ''; save(); render(); return { ok: true, version: v.name }; }
      if (action === 'duplicate' || action === 'new') {
        const t = action === 'duplicate' ? JSON.parse(JSON.stringify(t0)) : defaultTT();
        if (action === 'duplicate') t.slots.forEach((x) => (x.id = uid())); else { t.days = JSON.parse(JSON.stringify(t0.days)); t.stages = JSON.parse(JSON.stringify(t0.stages)); }
        t.id = uid(); t.name = name || `${t0.name} (variante)`; t.createdAt = new Date().toISOString();
        all().push(t); S.data.ttActive = t.id; save(); render(); return { ok: true, version: t.name, version_id: t.id };
      }
      return { error: 'action = select | duplicate | new' };
    },
    show_timetable({ day } = {}) { const t = cur(); const d = findIn(t.days, day, 'label'); if (d) S.tt.day = d.id; go('timetable'); return { ok: true }; },
  };

  window.TT = {
    agent,
    view,
    onInput(el) { if (el.dataset.input !== 'tt-q') return false; S.tt.q = el.value; render(); return true; },
    onChange(el) { if (el.dataset.change !== 'tt-version') return false; S.data.ttActive = el.value; S.tt.day = ''; save(); render(); return true; },
    // « Ven. 22:00–23:00 · Scène 1 » pour la fiche artiste
    placesText(a) {
      if (!versions().length) return '';
      const t = cur(), L = (placedMap(t)[a.id] || []).sort((x, y) => t.days.indexOf(dayOf(t, x.dayId)) - t.days.indexOf(dayOf(t, y.dayId)) || x.start - y.start);
      if (!L.length) return '';
      return L.map((x) => `${esc((dayOf(t, x.dayId) || {}).label || '')} ${hm(x.start)}–${hm(x.start + x.dur)} · ${esc((stageOf(t, x.stageId) || {}).name || '')}`).join('<br>') + `<div class="muted" style="font-size:11.5px;font-weight:400">version « ${esc(t.name)} »</div>`;
    },
    // pour Orbiz
    summary(allVersions) {
      const one = (t) => {
        const placed = placedMap(t);
        return {
          version: t.name, version_id: t.id, active: t.id === S.data.ttActive, duree_set_defaut_min: t.setDur, changement_plateau_min: t.changeover,
          jours: t.days.map((d) => { const bad = conflicts(t, d.id); return {
            jour: d.label, day_id: d.id, date: d.date || undefined, horaires: `${d.start} → ${d.end}`,
            scenes: t.stages.map((sg) => { const bg = stageBudget(t, sg); return { scene: sg.name, stage_id: sg.id, budget_chf: bg.budget || undefined, prevu_chf: Math.round(bg.used), cachets_places_chf: Math.round(bg.fees), budgets_blocs_chf: bg.alloc || undefined, passages: live(t).filter((x) => x.dayId === d.id && x.stageId === sg.id).sort((a, b) => a.start - b.start).map((x) => ({
              slot_id: x.id, debut: hm(x.start), fin: hm(x.start + x.dur), duree_min: x.dur, type: x.kind === 'artist' ? 'artiste' : x.kind === 'break' ? 'pause' : 'bloc', budget_chf: Number(x.budget) || undefined,
              nom: slotLabel(x), nom_du_bloc: x.label || undefined, artist_id: artOf(x) ? x.artistId : undefined, pistes: candsOf(x).length ? candsOf(x).map((c) => ({ id: c.id, nom: c.name, cachet: feeText(c) || undefined })) : undefined, statut: artOf(x) ? STATUS_L[stOf(artOf(x))] || 'non proposé' : x.kind === 'artist' ? 'artiste à définir' : undefined, conflit: bad.has(x.id) || undefined, note: x.note || undefined })) }; }),
          }; }),
          confirmes_pas_places: proposedArtists().filter((a) => stOf(a) === 'confirme' && !placed[a.id]).map((a) => ({ id: a.id, nom: a.name })),
        };
      };
      if (!versions().length) return { info: 'Aucune timetable pour l’instant.' };
      cur();
      return allVersions ? versions().map(one) : one(cur());
    },
  };
})();
