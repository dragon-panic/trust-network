// Both readers consume the same lists. Try reversing the subtraction for oldest first.
function newestFirst(a, b) {
  return works[b].date - works[a].date;
}

function readFeed(settings, reader, seen, compare = newestFirst, story = {}) {
  const picks = new Map();
  for (const key of settings.sources) {
    const source = series[key];
    const items = key === 'jazz' ? fridayJazz(settings, story).playlist.items : playlists[source.playlist];
    for (const item of items) {
      const pinned = key === 'jazz' && settings.pin;
      const id = item === 'bridge' && story.corrected && !pinned ? 'bridge2' : item;
      if (settings.hide && seen.has(id)) continue;
      if (!picks.has(id)) picks.set(id, []);
      picks.get(id).push(source.name);
      if (reader === 'sampler') break;
    }
  }
  const ids = [...picks.keys()];
  if (reader === 'morning') ids.sort(compare);
  if (settings.explore && !(settings.hide && seen.has('newVoice'))) {
    ids.splice(1, 0, 'newVoice');
    picks.set('newVoice', ['Your open discovery slot']);
  }
  return ids.map(id => ({ id, reasons: picks.get(id) }));
}

// Only accept this demonstration’s two file shapes. Validate the whole file
// before changing the reader. Credits come from the local catalog.
function parseExample(text) {
  const value = JSON.parse(text);
  const shape = (obj, keys) => obj && typeof obj === 'object' &&
    Object.keys(obj).length === keys.length && keys.every(key => Object.hasOwn(obj, key));
  const unique = values => new Set(values).size === values.length;
  const fields = ['kind', 'title', 'note', 'items'];
  const edition = shape(value, [...fields, 'address', 'revision']) &&
    value.address === 'you/movie-night' && Number.isSafeInteger(value.revision) && value.revision > 0;
  if (value?.kind === 'playlist' && (edition || shape(value, fields)) &&
      typeof value.title === 'string' && value.title.trim() && value.title.length <= 60 &&
      typeof value.note === 'string' && value.note.length <= 240 &&
      Array.isArray(value.items) && value.items.length && value.items.every(item =>
        shape(item, ['id', 'creator', 'title']) && typeof item.id === 'string' &&
        Object.hasOwn(works, item.id) && item.title === works[item.id].title &&
        item.creator === works[item.id].creator) && unique(value.items.map(item => item.id))) return value;

  const flags = ['pin', 'hide', 'explore'];
  if (value?.kind === 'subscriptions' && shape(value, ['kind', 'sources', 'week', ...flags]) &&
      [0, 1].includes(value.week) && flags.every(key => typeof value[key] === 'boolean') &&
      Array.isArray(value.sources) && unique(value.sources) &&
      value.sources.every(key => typeof key === 'string' && Object.hasOwn(series, key))) return value;
  throw new Error('Unrecognized sample file');
}

function setupFeed() {
  const get = id => document.getElementById(id);
  const element = (tag, text) => {
    const node = document.createElement(tag);
    if (text !== undefined) node.textContent = text;
    return node;
  };
  function action(text, description, handler) {
    const button = element('button', text);
    button.className = 'text-link';
    button.setAttribute('aria-label', description);
    button.addEventListener('click', handler);
    return button;
  }
  const json = value => JSON.stringify(value, null, 2);
  const defaults = () => ({
    kind: 'subscriptions', sources: ['jazz', 'film', 'garden'], week: 0,
    pin: false, hide: false, explore: false
  });
  let settings = defaults();
  let reader = 'morning';
  const seen = new Set();
  let draft = [];
  const start = () => ({
    jo: { host: 'Club', corrected: false, withdrawn: false },
    author: { host: 'Club', editions: [], entries: [] },
    friend: { host: 'Club', checked: null, seen: new Set(), message: '' }
  });
  let { jo, author, friend } = start();
  let visiting = false;
  const latest = () => author.editions.at(-1);
  const move = publication => { publication.host = 'Library'; };

  for (const [key, source] of Object.entries(series)) {
    const label = element('label');
    const input = element('input');
    input.type = 'checkbox';
    input.value = key;
    input.addEventListener('change', () => {
      settings.sources = [...get('sources-list').querySelectorAll('input:checked')].map(box => box.value);
      renderFeed();
    });
    label.append(input, source.name);
    get('sources-list').append(label);
  }
  for (const [id, key] of [['pin', 'pin'], ['hide-seen', 'hide'], ['explore', 'explore']]) {
    get(id).onchange = event => {
      settings[key] = event.target.checked;
      renderFeed();
    };
  }
  get('week').onclick = () => {
    settings.week = 1 - settings.week;
    renderFeed();
  };
  for (const button of document.querySelectorAll('[data-reader]')) {
    button.onclick = () => {
      reader = button.dataset.reader;
      renderFeed();
    };
  }

  get('correct').onclick = () => {
    jo.corrected = true;
    renderFeed();
    get('changes').querySelector('summary').focus();
  };
  get('withdraw').onclick = () => {
    jo.withdrawn = true;
    renderFeed();
    get('week').focus();
  };
  get('move-jo').onclick = () => {
    move(jo);
    renderFeed();
    get('week').focus();
  };

  function appendMedia(container, work) {
    if (work.audio) {
      const player = element('audio');
      player.controls = true;
      player.preload = 'metadata';
      player.src = work.audio;
      player.setAttribute('aria-label', work.title + ' · instrumental excerpt');
      container.append(player);
    }
    if (work.link) {
      const link = element('a', 'Read the story');
      link.href = work.link;
      container.append(link);
    }
  }

  function renderFeed() {
    for (const input of get('sources-list').querySelectorAll('input')) {
      input.checked = settings.sources.includes(input.value);
    }
    get('pin').checked = settings.pin;
    get('hide-seen').checked = settings.hide;
    get('explore').checked = settings.explore;
    get('week').textContent = settings.week ? '← First Friday' : 'Next Friday →';
    get('date').textContent = settings.week ? 'Friday · 19 June' : 'Friday · 12 June';
    const { feed: journal, playlist: selection } = fridayJazz(settings, jo);
    get('edition').textContent = settings.sources.includes('jazz')
      ? (settings.pin ? 'Pinned' : 'Following') + ' · ' + (selection.address === 'jo/friday1' ? '12 June' : '19 June') + ' · ' + jo.host
      : 'Friday Jazz is off.';
    get('inside').textContent = json({ host: jo.host, feed: journal, playlist: selection,
      recording: { address: 'trio/bridge', current: jo.corrected ? 'bridge2' : 'bridge' },
      reviewed: { jo: reviews.jo.cut, ana: reviews.ana.cut } });
    get('correct').disabled = jo.corrected;
    get('withdraw').disabled = jo.withdrawn;
    get('move-jo').disabled = jo.host === 'Library';
    get('changes-status').textContent = journal.address + ' · ' + jo.host + '. ' +
      (jo.corrected ? 'Corrected cut. No extra Friday entry. ' : 'Original cut. ') +
      (jo.withdrawn ? 'Jo dropped the track from June 12. A pin keeps his original list.' :
        'Follow the trio directly, then let Jo drop the track from June 12.');
    for (const button of document.querySelectorAll('[data-reader]')) {
      button.setAttribute('aria-pressed', button.dataset.reader === reader);
    }
    const sampler = reader === 'sampler';
    get('reader-name').textContent = sampler ? 'Sampler' : 'Morning';
    get('rule').textContent = sampler
      ? 'One pick per list, in subscription order. Same sources, pins, history and draft.'
      : 'Newest first across all your lists. Switching readers keeps your sources, pins, history and draft.';
    get('private-json').textContent = json(settings);
    const items = readFeed(settings, reader, seen, newestFirst, jo);
    const feed = get('feed-items');
    feed.classList.toggle('sampler', sampler);
    feed.replaceChildren();
    get('count').textContent = items.length + ' items. ' + get('edition').textContent;
    if (!items.length) feed.append(element('p', 'Nothing in this view. Follow a list or show seen items.'));
    const first = items[0]?.id;
    get('offer').textContent = 'Brass Press would pay the reader developer to put Copper Street first. ' +
      (first && first !== 'record' ? 'That would push down “' + works[first].title + '”. ' : '') +
      'This reader ignores bids. The label can appear by your invitation, under the same rules as everyone else.';
    for (const { id, reasons } of items) {
      const work = works[id];
      const card = element('article');
      card.dataset.id = id;
      const type = element('p', work.type + ' · ' + work.date + ' June');
      type.className = 'category';
      const bridge = id === 'bridge' || id === 'bridge2';
      const viaJo = reasons.includes(series.jazz.name);
      card.append(type, element('h4', work.title), element('strong', work.creator),
        element('p', work.note));
      if (bridge && viaJo) card.append(element('p', reviews.jo.text + ' · original cut'));
      appendMedia(card, work);
      const why = element('details');
      why.append(element('summary', 'Why here? · ' + reasons.join(' and ')));
      const rule = id === 'newVoice' ? 'You reserved room for an unfamiliar artist.'
        : sampler ? 'First eligible work on this list.' : 'Sorted by release date.';
      why.append(element('p', rule));
      if (bridge) {
        if (viaJo) why.append(element('p', 'The jazz club and film society both quote Jo. Two links, one review.'));
        why.append(element('p', 'Ana reviewed the original independently. ' + reviews.ana.text));
        if (id === 'bridge2') {
          const pin = element('details');
          pin.append(element('summary', 'Open original · ' + reviews.ana.cut), element('p', works.bridge.note));
          appendMedia(pin, works.bridge);
          why.append(pin);
        }
        const label = settings.sources.includes('trio') ? 'Unfollow River Trio' : 'Follow River Trio directly';
        const follow = action(label, label, () => {
          const input = get('sources-list').querySelector('[value=trio]');
          input.click();
          const summary = feed.querySelector('[data-id="' + id + '"] summary');
          if (summary) summary.parentElement.open = true;
          (summary || input).focus();
        });
        const changes = action('Change the cut or host', 'Change the cut or host', () => {
          get('changes').open = true;
          get('changes').querySelector('summary').focus();
        });
        why.append(follow, changes);
      }
      const controls = element('div');
      controls.className = 'item-actions';
      const add = action('', 'Add ' + work.title, () => {
        if (draft.includes(id)) draft.splice(draft.indexOf(id), 1);
        else draft.push(id);
        visiting = false;
        renderDraft();
      });
      add.dataset.pick = id;
      const mark = action(seen.has(id) ? 'Mark unseen' : 'Mark seen', 'Toggle seen for ' + work.title, () => {
        if (seen.has(id)) seen.delete(id);
        else seen.add(id);
        if (settings.hide) {
          renderFeed();
          get('hide-seen').focus({ preventScroll: true });
        } else {
          mark.textContent = seen.has(id) ? 'Mark unseen' : 'Mark seen';
          mark.setAttribute('aria-pressed', seen.has(id));
        }
      });
      mark.setAttribute('aria-pressed', seen.has(id));
      controls.append(add, mark);
      card.append(why, controls);
      feed.append(card);
    }
    syncPicks();
  }

  function syncPicks() {
    for (const button of document.querySelectorAll('[data-pick]')) {
      const selected = draft.includes(button.dataset.pick);
      button.textContent = selected ? '✓ In playlist' : '+ Add to playlist';
      button.setAttribute('aria-pressed', selected);
      button.setAttribute('aria-label', button.textContent + ' · ' + works[button.dataset.pick].title);
    }
    get('collection').textContent = draft.length ? 'Edit playlist (' + draft.length + ') ↓' : 'Make a playlist ↓';
  }

  function draftEdition() {
    const candidate = {
      kind: 'playlist', address: 'you/movie-night', revision: author.editions.length + 1,
      title: get('list-title').value.trim() || 'Untitled',
      note: get('list-note').value,
      items: draft.map(id => ({ id, title: works[id].title, creator: works[id].creator }))
    };
    const last = latest();
    if (last && last.title === candidate.title && last.note === candidate.note &&
        last.items.length === draft.length && last.items.every((item, i) => item.id === draft[i])) return last;
    return candidate;
  }

  function displayedList() {
    if (!visiting) return draftEdition();
    return get('original').checked ? author.editions[0] : friend.checked;
  }

  function preview() {
    const list = displayedList();
    get('owner').hidden = !latest();
    get('owner').textContent = visiting ? 'Back to draft' : 'Friend’s view';
    get('personal-file').hidden = visiting;
    get('friend').hidden = !visiting;
    get('publisher').hidden = !latest();
    const edition = get('original').checked ? 'Pinned edition ' : 'Edition ';
    get('preview-title').textContent = visiting ? 'Friend’s view · ' + edition + list.revision : 'Public preview';
    get('public-json').textContent = json(list);
    get('save-public').disabled = !list.items.length;
    get('post').textContent = latest() ? 'Publish revision' : 'Share the first list';
    get('post').disabled = !draft.length || draftEdition() === latest();
    if (latest()) {
      get('journal').textContent = json({ address: 'you/home', revision: author.entries.length, entries: author.entries });
      get('move-list').disabled = author.host === 'Library';
      get('announce').disabled = author.entries.length > 1;
      get('publication-status').textContent = 'you/movie-night · Edition ' + latest().revision +
        ' · ' + author.host + '. ' + (author.entries.length > 1 ? 'Saturday’s pick is out.' :
          'Edits leave Friday’s announcement alone. On Saturday, announce the list again with a new listening tip.');
      get('check').disabled = !get('follow').checked;
      get('friend-status').textContent = friend.host + ' · ' + friend.message;
      get('checkpoint').textContent = json({ address: 'you/home', host: friend.host,
        playlist: friend.checked.address, revision: friend.checked.revision, seen: [...friend.seen] });
    }
    const box = get('preview');
    box.replaceChildren();
    if (!list.items.length) {
      box.append(element('p', 'Choose a work above. Your public file includes credits, order and your note. It leaves out your history, subscriptions and pledges.'));
      return;
    }
    box.append(element('strong', list.title), element('p', list.note));
    const entries = element('ol');
    for (const item of list.items) {
      const line = element('li', item.title + ' · ' + item.creator);
      const work = works[item.id];
      if (work.audio || work.link) appendMedia(line, work);
      else line.append(element('small', work.note));
      entries.append(line);
    }
    box.append(entries);
  }

  function renderDraft() {
    get('draft').replaceChildren();
    draft.forEach((id, index) => {
      const row = element('li');
      const title = works[id].title;
      row.append(element('span', title));
      if (index) row.append(action('↑', 'Move up ' + title, () => {
        draft.splice(index, 1);
        draft.splice(index - 1, 0, id);
        visiting = false;
        renderDraft();
        get('draft').children[index - 1].querySelector('button').focus();
      }));
      row.append(action('Remove', 'Remove ' + title, () => {
        draft.splice(index, 1);
        visiting = false;
        renderDraft();
        get('list-title').focus({ preventScroll: true });
      }));
      get('draft').append(row);
    });
    syncPicks();
    preview();
  }

  for (const input of [get('list-title'), get('list-note')]) {
    input.oninput = () => { visiting = false; preview(); };
  }
  function visit() {
    visiting = true;
    preview();
    (get('follow').checked ? get('check') : get('follow')).focus();
  }
  get('post').onclick = () => {
    author.editions.push(draftEdition());
    if (author.editions.length === 1) {
      author.entries.push({ id: 'friday', address: latest().address, title: latest().title });
      friend.checked = latest();
      friend.seen.add('friday');
      friend.message = 'Shared directly. Follow the series to check for changes.';
    }
    visit();
  };
  get('owner').onclick = () => {
    if (!visiting) return visit();
    visiting = false;
    preview();
    get('list-note').focus();
  };
  get('follow').onchange = () => {
    friend.message = get('follow').checked ? 'Following you/home. Check when you like.' : 'Following paused.';
    preview();
  };
  get('move-list').onclick = () => {
    move(author);
    visit();
  };
  get('announce').onclick = () => {
    author.entries.push({ id: 'saturday', address: latest().address, title: 'Try this list over the closing credits.' });
    visit();
  };
  get('original').onchange = preview;
  get('check').onclick = () => {
    const alerts = author.entries.filter(entry => !friend.seen.has(entry.id));
    for (const entry of alerts) friend.seen.add(entry.id);
    const changes = [];
    if (friend.host !== author.host) changes.push('New host, same follow.');
    const previous = friend.checked;
    if (previous.title !== latest().title) changes.push('New title.');
    if (previous.note !== latest().note) changes.push('Note revised.');
    if (previous.items.map(item => item.id).join() !== latest().items.map(item => item.id).join()) {
      changes.push('The picks or their order changed.');
    }
    changes.push(alerts.length ? '1 new announcement · ' + alerts[0].title : '0 new announcements.');
    friend.message = 'Last check · ' + changes.join(' ');
    friend.checked = latest();
    friend.host = author.host;
    preview();
  };

  function save(filename, value) {
    const link = element('a');
    link.href = URL.createObjectURL(new Blob([json(value)], { type: 'application/json' }));
    link.download = filename + '.json';
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 30000);
  }
  get('save-public').onclick = () => save('playlist', displayedList());
  get('save-private').onclick = () => save('private-subscriptions', settings);
  get('open-file').onchange = async event => {
    const input = event.target;
    const file = input.files[0];
    if (!file) return;
    try {
      if (file.size > 32768) throw new Error('Oversize file');
      const value = parseExample(await file.text());
      if (value.kind === 'subscriptions') {
        settings = value;
        renderFeed();
        get('file-status').textContent = 'Restored subscriptions and filters. Your playlist is unchanged.';
      } else {
        draft = value.items.map(item => item.id);
        get('list-title').value = value.title;
        get('list-note').value = value.note;
        visiting = false;
        renderDraft();
        get('file-status').textContent = (value.revision ? 'Opened edition ' + value.revision : 'Opened the playlist') +
          ' as a draft. Your subscriptions are unchanged.';
      }
    } catch {
      get('file-status').textContent = 'Could not open this sample file. Your feed and playlist are unchanged.';
    }
    input.value = '';
  };
  get('reset').onclick = () => {
    settings = defaults();
    reader = 'morning';
    seen.clear();
    draft = [];
    ({ jo, author, friend } = start());
    get('original').checked = false;
    visiting = false;
    get('follow').checked = false;
    get('checkpoint').textContent = '';
    get('journal').textContent = '';
    get('friend-status').textContent = '';
    get('publication-status').textContent = '';
    get('list-title').value = 'For movie night';
    get('list-note').value = '';
    get('file-status').textContent = '';
    get('reader-demo').querySelectorAll('details').forEach(detail => { detail.open = false; });
    renderFeed();
    renderDraft();
  };
  renderFeed();
  renderDraft();
}

if (document.getElementById('reader-demo')) setupFeed();
