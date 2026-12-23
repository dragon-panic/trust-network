// In-memory design study. The accounts, approvals and service replies are fictional.
'use strict';
const byId = id => document.getElementById(id);
const views = {
  publisher: ['Mira', 'Publisher', 'My feeds', 'note'],
  files: ['Mira', 'Files', 'My files', 'files'],
  reader: ['Jo', 'Reader', 'Read a feed', 'guide']
};
const pageButtons = document.querySelectorAll('[data-view]');
function visit(page) {
  for (const button of pageButtons) {
    const name = button.dataset.view;
    byId(name).hidden = name !== page;
    if (name === page) button.setAttribute('aria-current', 'page');
    else button.removeAttribute('aria-current');
  }
  const [actor, app, title] = views[page];
  byId('identity').textContent = actor + '  /  Home  /  ' + app;
  const heading = document.querySelector('h1');
  heading.textContent = page === 'publisher' && current ? current.name : title;
  byId('faults').hidden = page !== 'publisher' || !current;
  heading.focus({preventScroll:true});
  if (page === 'reader') {
    for (const [feed, record] of saved) {
      if (record.auto) record.posts = feed.posts.slice();
    }
    if (saved.get(reading)?.auto) {
      showFeed(reading, saved.get(reading).posts, {onOpen:true});
      byId('updateStatus').textContent = 'On. Checked this simulated feed when you opened Reader.';
    }
  }
  window.scrollTo(0, 0);
}
for (const button of pageButtons) {
  button.insertAdjacentHTML('afterbegin', icon(views[button.dataset.view][3]));
  button.onclick = () => visit(button.dataset.view);
}
const looks = document.querySelectorAll('[data-look]');
for (const button of looks) {
  button.onclick = () => {
    document.body.classList.toggle('compact', button.dataset.look === 'compact');
    for (const choice of looks) choice.setAttribute('aria-pressed', String(choice === button));
  };
}
byId('reset').onclick = () => location.reload();
document.querySelector('.audience').insertAdjacentHTML('afterbegin', icon('public', 16));
document.querySelector('.review').insertAdjacentHTML('afterbegin', icon('shield'));
byId('copy').insertAdjacentHTML('afterbegin', icon('copy'));
const feeds = [];
const saved = new Map();
let current, reading, listing;
visit('publisher');

// Keep the same review visible until an explicit choice. Escape and Cancel
// have the same effect. Every subsequent request starts with focus on Cancel.
const review = document.querySelector('dialog');
byId('stop').onclick = () => review.close('cancel');
byId('confirm').onclick = () => review.close('allow');
function ask(question, terms, refusal, action, text = '') {
  const [actor, app] = views[document.querySelector('[aria-current]').dataset.view];
  byId('caller').textContent = app + ' is asking · Acting as ' + actor + ' on Home';
  byId('question').textContent = question;
  byId('terms').textContent = terms;
  byId('refusal').textContent = refusal;
  byId('confirm').textContent = action;
  const quote = review.querySelector('blockquote');
  quote.textContent = text;
  quote.hidden = !text;
  review.returnValue = 'cancel';
  review.showModal();
  review.scrollTop = 0;
  return new Promise(resolve => {
    review.addEventListener('close', () => resolve(review.returnValue === 'allow'), {once:true});
  });
}

// Simulate a stable home address and distinct item keys for later feeds.
function feedAddress(index) {
  const key = index ? index.toString(16).padStart(64, '0')
    : '4ea140588150773ce3aace786aeef7f4049ce100fa649c94fbbddb960f1da942';
  return 'ids://74381cd1-6f0f-41f0-b137-596c31e40fd2/570ec364-a24c-45fe-bf3f-545914215f12/' +
    'cac19624-252d-e6bf-95a7-3663efb6323e/' + key + '?schema=tn/publication/1';
}
function choice(label, action) {
  const button = document.createElement('button');
  button.textContent = label;
  button.onclick = action;
  return button;
}

const post = byId('post');
const result = byId('result');
const setupResult = byId('setupResult');
byId('setup').onsubmit = async event => {
  event.preventDefault();
  const name = byId('feedName').value.trim();
  if (!name || feeds.some(f => f.name.toLowerCase() === name.toLowerCase())) {
    setupResult.textContent = name ? 'That feed already exists. Open it above or choose another name.' : 'Name your feed first.';
    byId('feedName').focus();
    byId('feedName').select();
    return;
  }
  const locations = feeds.length ? 'The server locations are already public.'
    : 'The directory will list the servers for your feeds and works. Their locations stay public even if you never post.';
  if (!await ask('Create “' + name + '” as a public feed?',
    locations + ' Each time you choose Post publicly, your server will save the text, publish it by link and add it to this feed. Anyone can read and keep a copy.',
    'Cancel to leave everything as it is. No feed will be created.', 'Create feed')) {
    setupResult.textContent = 'Cancelled. No feed created or locations shared.';
    return;
  }
  const feed = {name, address:feedAddress(feeds.length), posts:[], draft:'', stage:'draft', message:''};
  feeds.push(feed);
  byId('feeds').append(choice(name + ' · Public', () => selectFeed(feed)));
  byId('feedName').value = '';
  selectFeed(feed);
};
byId('switch').onclick = () => selectFeed(null);
function selectFeed(feed) {
  current = feed;
  setupResult.textContent = '';
  byId('picker').hidden = !!feed;
  byId('writing').hidden = byId('sharing').hidden = !feed;
  byId('copied').textContent = byId('value').textContent = '';
  byId('reveal').hidden = false;
  byId('link').hidden = true;
  visit('publisher');
  if (feed) {
    byId('destination').textContent = 'Anyone can read and keep posts on “' + feed.name + '”.';
    renderPosts();
    post.focus({preventScroll:true});
  }
}
post.oninput = () => {
  current.draft = post.value;
  current.message = result.textContent = '';
};
function renderPosts() {
  const {stage, posts} = current;
  post.value = current.draft;
  post.readOnly = stage !== 'draft';
  result.textContent = current.message;
  byId('publish').hidden = stage === 'uncertain';
  byId('publish').textContent = stage === 'public' ? 'Review changed feed' : 'Post publicly';
  byId('check').hidden = stage !== 'uncertain';
  byId('check').disabled = !!current.checking;
  const visible = stage === 'uncertain' ? posts.slice(0,-1) : posts.slice();
  byId('posts').replaceChildren(...visible.reverse().map(text => {
    const entry = document.createElement('article');
    entry.textContent = text;
    return entry;
  }));
  if (!visible.length) byId('posts').textContent = 'Nothing here yet. Your newest post will appear first.';
}
function finish(feed, message) {
  Object.assign(feed, {stage:'draft', draft:'', message});
  if (current !== feed) return;
  renderPosts();
  if (!byId('publisher').hidden && !review.open) post.focus();
}
byId('composer').onsubmit = async event => {
  event.preventDefault();
  const feed = current;
  if (feed.stage === 'uncertain') return;
  if (!feed.draft.trim()) {
    post.focus();
    feed.message = result.textContent = 'Write something before publishing.';
    return;
  }
  if (feed.stage === 'draft' && byId('changed').checked) {
    byId('changed').checked = false;
    feed.posts.push('From Mira’s other desktop · The orchard gate is open.');
    feed.stage = 'public';
  }
  if (feed.stage === 'public') {
    if (!await ask('Add this post to “' + feed.name + '”?',
      'Your other desktop added a post while you were publishing. Keep the updated list and put this post at the top?',
      'Cancel to leave this post off the feed. Anyone with its link can already read and keep it.', 'Add to feed', feed.draft)) {
      feed.message = 'Public by link. This post is still missing from your feed.';
      renderPosts();
      return;
    }
  }
  feed.posts.push(feed.draft);
  if (byId('interrupt').checked) {
    byId('interrupt').checked = false;
    feed.stage = 'uncertain';
    feed.message = 'No reply. The post is public by link. Check whether the feed changed before trying again.';
    renderPosts();
    byId('check').focus();
  } else finish(feed, 'Posted to “' + feed.name + '”.');
};
byId('check').onclick = () => {
  const feed = current;
  feed.checking = byId('check').disabled = true;
  feed.message = result.textContent = 'Checking the saved feed revision…';
  setTimeout(() => {
    feed.checking = false;
    finish(feed, 'Confirmed. The post was already on your feed.');
  }, 650);
};

let transfer;
byId('reveal').onclick = async () => {
  if (!await ask('Show the permanent link for “' + current.name + '” in Publisher?',
    'Publisher will learn the address that identifies this persona. No one receives a message. This does not give anyone access to a private item.',
    'Cancel to keep the link out of Publisher.', 'Show link')) {
    byId('copied').textContent = 'Link withheld from Publisher.';
    return;
  }
  byId('reveal').hidden = true;
  byId('copied').textContent = '';
  byId('link').hidden = false;
  byId('value').textContent = current.address;
  byId('copy').focus();
};
byId('copy').onclick = async () => {
  const feed = current;
  transfer = feed.address;
  byId('paste').disabled = false;
  try {
    await navigator.clipboard.writeText(transfer);
    if (current === feed) byId('copied').textContent = 'Copied. Paste the link in Jo’s Reader.';
  } catch {
    if (current === feed) byId('copied').textContent = 'Copied within this demo. Use Paste demo link in Jo’s Reader.';
  }
};

const address = byId('address');
const readResult = byId('readResult');
byId('paste').onclick = () => {
  address.value = transfer;
  address.focus();
};
byId('lookup').onsubmit = async event => {
  event.preventDefault();
  const feed = feeds.find(f => f.address === address.value);
  if (!feed) {
    readResult.textContent = 'This demo only knows Mira’s feeds. Copy the entire link in Publisher.';
    return;
  }
  if (await ask('Look up Mira’s public feed “' + feed.name + '”?',
    'The directory and Mira’s server can learn which feed you want. Reader will receive the list of posts.',
    'Cancel to skip this lookup.', 'Read feed')) showFeed(feed, feed.posts);
  else readResult.textContent = 'Lookup cancelled.';
};
function showFeed(feed, posts, {cached = false, onOpen = false} = {}) {
  reading = feed;
  listing = posts.slice();
  // Only choosing a saved feed should replace an address Jo is editing.
  if (cached) address.value = feed.address;
  byId('text').hidden = byId('edition').hidden = true;
  if (!posts.length) {
    readResult.textContent = 'Mira hasn’t posted on this feed yet.';
    byId('following').textContent = 'Open a feed with a post to save it for later.';
    byId('follow').hidden = byId('refresh').hidden = byId('future').hidden = true;
    return;
  }
  byId('reading').textContent = feed.name + ' · Mira';
  byId('edition').hidden = false;
  readResult.textContent = cached ? 'Showing a saved copy. Refresh to check for new posts.'
    : 'Checked the current public feed. Open a post to read it.';
  followControls();
  const entries = listing.map((text, i) => choice('Open post ' + (i + 1), () => read(text, i + 1)));
  byId('entries').replaceChildren(...entries.reverse());
  if (!onOpen) byId('entries').firstChild.focus();
}
async function read(text, number) {
  if (!await ask('Check access to post ' + number + '?',
    'Mira’s server will receive a request for this post. Your host checks her public decision before giving Reader the text.',
    'Cancel to stay on the list.', 'Check access')) {
    readResult.textContent = 'Request cancelled.';
    return;
  }
  if (!await ask('Show post ' + number + ' in Reader?',
    'Your host checked Mira’s public post. Reader will receive the text.',
    'Cancel to withhold the text from Reader. The server already received the request.', 'Show text')) {
    readResult.textContent = 'Text withheld. The server already received the request.';
    return;
  }
  readResult.textContent = 'Reading post ' + number + ' by Mira.';
  byId('text').hidden = false;
  byId('text').textContent = text;
  byId('text').scrollIntoView({block:'nearest'});
}
function followControls() {
  const record = saved.get(reading);
  byId('follow').hidden = !!record;
  byId('refresh').hidden = byId('future').hidden = !record;
  byId('following').textContent = reading.name + (record ? ' · Saved privately.' : ' · Save this address for manual refresh.');
  byId('updates').setAttribute('aria-checked', String(!!record?.auto));
  byId('updateStatus').textContent = record?.auto
    ? 'On for this simulation. Switch off to stop future checks.'
    : 'Off. Check for new posts yourself.';
}
byId('follow').onclick = async () => {
  const feed = reading;
  if (!await ask('Save “' + feed.name + '” privately?',
    'Store this address in Jo’s private reading collection. To see new posts, refresh it yourself.',
    'Cancel to leave the list unchanged.', 'Save follow')) return;
  const record = {posts:listing, auto:false};
  saved.set(feed, record);
  byId('saved').append(choice(feed.name, () => showFeed(feed, record.posts, {cached:true})));
  followControls();
  byId('refresh').focus();
};
byId('updates').onclick = async () => {
  const record = saved.get(reading);
  if (!record.auto && !await ask('Check “' + reading.name + '” whenever Reader opens?',
    'In this simulation each visit checks for new posts. A real check would reveal your interest to the server.',
    'Cancel to keep checking manually. You can switch this off at any time.', 'Check on open')) return;
  record.auto = !record.auto;
  followControls();
};
byId('refresh').onclick = async () => {
  if (!await ask('Open your saved follow?',
    'Your identity data server will receive a request for this reading record.',
    'Cancel to leave the record closed.', 'Open record')) return;
  if (!await ask('Refresh “' + reading.name + '”?',
    'Look up the address in your saved follow and update your private record. The directory and server can see the request.',
    'Cancel to stop after opening the record.', 'Refresh feed')) return;
  const record = saved.get(reading);
  record.posts = reading.posts.slice();
  showFeed(reading, record.posts);
};

const grants = new Set();
let selected;
const items = ['Bridge at dusk · Photograph · Revision 3', 'Friday invitation · Text · Revision 1'];
const fileResult = byId('fileResult');
function selectFile(item) {
  selected = item;
  byId('details').textContent = item;
  byId('actions').hidden = false;
  for (const row of byId('library').children)
    row.setAttribute('aria-pressed', String(row.textContent === item));
  byId('grant').disabled = grants.has(item);
  fileResult.textContent = grants.has(item) ? 'Jo can read this item.' : 'Only Mira has access.';
}
for (const item of items) byId('library').append(choice(item, () => selectFile(item)));
byId('return').onclick = async () => {
  const ok = await ask('Return this reference to Resources?',
    'Resources will learn which file you picked. Reading its contents requires another decision.',
    'Cancel to keep the selection in Files.', 'Return reference', selected);
  fileResult.textContent = ok ? 'Resources received the reference.' : 'Cancelled. No reference returned.';
};
byId('grant').onclick = async () => {
  const ok = await ask('Let Jo read this private item?',
    'Your server will allow Jo to read this item and later revisions until you withdraw access. He can keep copies. Your other files stay private.',
    'Cancel to leave Jo without a grant.', 'Grant read access', selected);
  if (ok) {
    grants.add(selected);
    selectFile(selected);
  } else fileResult.textContent = 'Cancelled. Jo received no grant.';
};
