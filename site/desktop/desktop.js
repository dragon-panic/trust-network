// This page owns all fixture state. No credentials, service calls or durable storage.
const $ = (selector, root=document) => root.querySelector(selector);
const bar = $('#bar'), stage = $('#stage'), sidebar = $('#sidebar');
const dialog = $('dialog'), audio = $('audio');
const escapeText = value => String(value).replaceAll('&','&amp;').replaceAll('<','&lt;')
  .replaceAll('>','&gt;').replaceAll('"','&quot;');
const desks = {
  personal: ['Personal','person','Home'],
  club: ['Jazz Club','music','River Valley Jazz Club'],
  shop: ['Workshop','work','Orchard Workshop']
};
const apps = {
  music:['Music','Play the River Trio excerpt'],
  note:['Notes','Edit the Friday setup sheet'],
  photo:['Viewer','Open the bridge illustration'],
  projector:['Equipment','Review the projector request'],
  program:['Club program','Check the Friday screening']
};
const sections = {
  home:['Home','home'], files:['Resources','files'], people:['People','people'],
  public:['Publications','public'], network:['Networks','network'], service:['Services','service'],
  shield:['Access','shield'], apps:['Applications','apps'], jo:['Jo Alvarez','people'],
  activity:['Activity','activity'], list:['Friday Jazz','music'], search:['Search','search']
};
const items = {
  note: ['Friday setup','note','Personal · Notes','Revision 1'],
  photo: ['Orchard bridge','photo','Personal · Pictures','Revision 1'],
  music: ['Under the Bridge','music','River Trio','0:18'],
  projector:['Friday projector loan','work','Orchard Workshop','Request'],
  list: ['Friday Jazz','public','Jo Alvarez','Weekly list']
};
const contexts = {
  personal:{Dragon:'Owner of the personal library', Nightingale:'Separate personal library'},
  club:{Dragon:'Member · Attend screenings', Nightingale:'Artist · Submit recordings'},
  shop:{Dragon:'Equipment delegate · Review loans', Nightingale:'Visitor · Public notices only'}
};
const job = {percent:0, status:'idle'};
const library = {
  text:'Friday, 6 pm · Village Hall\n\nBring the projector and a spare cable.\nMeet the trio at the orchard bridge.\n\nAsk Jo to check the piano before doors open.',
  revision:1, published:0, provider:'Valley Cooperative',
  shared:{note:{},photo:{}}
};
const follows = new Set(), favorites = new Set(), events = [];
let attached = false, offer = false, poster = false;

const narrow = matchMedia('(max-width:760px)');
let collapsed=false, drawer=false, player=null, bookmark=null, noticeTimer;
const personas={personal:'Dragon',club:'Dragon',shop:'Dragon'};
const sessions=new Map();
function session(desk,who) {
  const key=desk+'/'+who;
  if(!sessions.has(key))sessions.set(key,{desk,who,history:['home']});
  return sessions.get(key);
}
let current=session('personal','Dragon');
const page=w=>w.history.at(-1);
const owner = w => w.who==='Dragon' && w.desk==='personal';
const primary = (action,label) => btn(action,label,'primary');
function btn(action, label, cls='', title='', extra='') {
  return `<button type="button" data-do="${action}" class="${cls}" ${title?`title="${title}" aria-label="${title}"`:''} ${extra}>${label}</button>`;
}
const tool = (action,name,title,extra='')=>btn(action,icon(name),'tool',title,extra);
const badge = (text, cls='') => `<span class="badge ${cls}">${text}</span>`;
const avatar = name => `<span class="avatar ${name==='Nightingale'?'gold':name==='Jo'?'rose':''}">${name[0]}</span>`;
function notice(message) {
  const el=$('#notice');
  el.textContent=message;
  el.classList.add('visible');
  clearTimeout(noticeTimer);
  noticeTimer=setTimeout(()=>el.classList.remove('visible'),3200);
}

function log(message,w=current) {
  events.unshift({session:w,message});
  if(w===current)notice(message);
}
const navKeys=['home','files','apps','service','people','public','shield','activity'];
function navigation(w) {
  const active=page(w);
  const selected={note:'files',photo:'files',music:'apps',list:'public',jo:'people'}[active]||active;
  const link=(action,label,glyph,chosen,cls='')=>btn(action,
    icon(glyph,19)+'<span>'+label+'</span>',cls+(chosen?' active':''),label,chosen?'aria-current="page"':'');
  const place=key=>link('place:'+key,desks[key][0],desks[key][1],
    key===w.desk && active!=='network','place '+key);
  const section=key=>{
    const label=key==='shield'&&w.desk!=='personal'?'Membership':sections[key][0];
    return link('go:'+key,label,sections[key][1],selected===key);
  };
  return `<div class="brand"><img src="../assets/mark.svg" alt=""><strong>Trust Network</strong>
      ${tool('menu',narrow.matches?'close':'sidebar',narrow.matches?'Close navigation':collapsed?'Expand sidebar':'Collapse sidebar',
        'aria-controls="sidebar" aria-expanded="'+(narrow.matches?drawer:!collapsed)+'"')}</div>
    <nav aria-label="Places">
      ${place('personal')}
      ${link('go:network','Networks','network',active==='network','networks')}
      <div class="connections">${place('club')}${place('shop')}</div>
    </nav>
    <nav aria-label="${desks[w.desk][0]}">
      <div class="eyebrow">${desks[w.desk][0]}</div>
      ${navKeys.map(section).join('')}
    </nav>
    <div class="bottom">${link('guide','Prototype guide','guide',false)}</div>`;
}
function toolbar(w) {
  const view=page(w);
  const label=view==='shield'&&w.desk!=='personal'?'Membership':sections[view]?.[0]||apps[view][0];
  const name=desks[w.desk][0];
  return `${tool('menu','menu','Open navigation','aria-controls="sidebar" aria-expanded="'+drawer+'"')}
    ${w.history.length>1?tool('prev','back','Back'):''}
    <span class="crumb">${icon(desks[w.desk][1],17)} ${name} ${icon('right',14)} <b>${label}</b></span>
    ${tool('go:search','search','Search '+name+' (Ctrl + K)')}
    ${btn('persona',avatar(w.who)+w.who+icon('down',14),'persona','Acting as '+w.who+' · '+name)}`;
}
function syncSidebar() {
  document.body.classList.toggle('collapsed',collapsed&&!narrow.matches);
  document.body.classList.toggle('drawer',drawer);
  $('#shade').hidden=!drawer;
  $('#workspace').inert=drawer;
  sidebar.inert=narrow.matches&&!drawer;
  sidebar.innerHTML=navigation(current);
  bar.innerHTML=toolbar(current);
}
function toggleSidebar() {
  if(narrow.matches)drawer=!drawer;
  else collapsed=!collapsed;
  syncSidebar();
  $('[data-do=menu]',narrow.matches&&!drawer?bar:sidebar).focus();
}
function draw() {
  const w=current, view=page(w);
  const same=stage.dataset.screen===w.desk+'/'+w.who+'/'+view;
  const scroll=same?stage.scrollTop:0;
  const focus=document.activeElement;
  const selection=focus.matches('textarea,.query')?[focus.selectionStart,focus.selectionEnd]:null;
  const action=focus.dataset.do;
  syncSidebar();
  stage.innerHTML=`<div class="page ${view}">${content(w,view)}</div>`;
  stage.dataset.screen=w.desk+'/'+w.who+'/'+view;
  stage.scrollTop=scroll;
  $('#mini').innerHTML=player && view!=='music'?miniPlayer():'';
  updateMedia();
  if(dialog.open)return;
  if(!same) {
    (view==='search'?$('.query'):stage).focus({preventScroll:true});
  } else if(selection) {
    const input=$('textarea,.query');
    input.focus({preventScroll:true});
    input.setSelectionRange(...selection);
  } else if(action) {
    $('[data-do="'+action+'"]')?.focus({preventScroll:true});
  }
}
function navigate(view) {
  if(page(current)!==view)current.history.push(view);
  draw();
}
// A place remembers its persona. A visit starts at Home, never in another
// persona's history. Drafts belong to the author and survive navigation.
function visit(desk,view='home',who=personas[desk]) {
  dismiss();
  if(current.desk!==desk||current.who!==who)$('#notice').classList.remove('visible');
  personas[desk]=who;
  current=session(desk,who);
  current.history=view==='home'?['home']:['home',view];
  draw();
}
function showItem(key) {
  const [name,glyph,source,meta]=items[key];
  return btn('open:'+key,`<span class="file-icon ${glyph}">${icon(glyph,19)}</span>
    <span class="row-name">${name}<small>${source}</small></span>
    <small>${key==='note'?'Revision '+library.revision:meta}</small>${icon('right',16)}`,'row');
}
function heading(title,subtitle='') {
  return `<h1>${title}</h1>${subtitle?`<p>${subtitle}</p>`:''}`;
}
function block(title,text,buttons='',tag='') {
  return `<section class="block"><div class="line"><h3>${title}</h3>${tag}</div>
    <p>${text}</p>${buttons?`<div class="actions">${buttons}</div>`:''}</section>`;
}
function home(w) {
  if(w.desk==='club')return club(w);
  if(w.desk==='shop')return workshop(w);
  if(!owner(w))return heading('Nightingale','Your artist identity · Home')+
    block('No private items yet','Choose Dragon to return to the owner’s personal library.',btn('persona','Change persona'))+
    block('Friday Jazz','Jo’s public picks from the valley.',primary('go:list','Visit the list'));
  const h=new Date().getHours();
  return `<div class="greeting">
    <div class="eyebrow">${new Date().toLocaleDateString('en-US',{weekday:'long',month:'long',day:'numeric'})}</div>
    <h1>Good ${h<12?'morning':h<18?'afternoon':'evening'}, Dragon</h1></div>
    <h2>Pinned</h2>
    <div class="pins">
      ${[['music','Under the Bridge','River Trio'],['photo','Orchard bridge','Pictures'],['note','Friday setup','Notes']].map(([key,name,sub])=>
        btn('open:'+key,`<div class="cover ${key}">${key==='note'?`<span>Friday<br>setup</span>`:''}
          <i>${icon(key,15)}</i></div>
          <strong>${name}</strong><small>${sub}</small>`,'pin')).join('')}
    </div>
    <div class="line"><h2>Recent</h2>${btn('go:files','View all '+icon('right',14),'link')}</div>
    ${['list','note','photo'].map(showItem).join('')}`;
}
function club(w) {
  const artist=w.who==='Nightingale';
  return '<div class="banner club"></div>'+heading('River Valley Jazz Club',contexts.club[w.who])+
    block('Friday at the Village Hall','The River Trio plays live over a silent film. Doors at 6. Bring a friend.',
      primary('go:list','Listen to Friday Jazz')+btn('persona','Change persona'))+
    block(artist?'Your artist page':'Performing at the club',
      artist?(poster?'Your submission is with the club. A curator decides what goes on the program.':'Send the club a link to the River Trio’s public recording.'):
      'Your membership lets you attend. Switch to Nightingale to submit a recording.',
      artist&&!poster?btn('submit','Review submission'):'',badge(artist?'Artist':'Member'));
}
function workshop(w) {
  const delegate=w.who==='Dragon';
  return '<div class="banner shop"></div>'+heading('Orchard Workshop',contexts.shop[w.who])+
    block('A projector for Friday','The jazz club has asked to borrow our projector from 5 to 10 pm.',
      delegate?primary('loan','Review request'):btn('persona','Choose persona'))+
    block('Who decides?',delegate?'You may recommend a loan as Dragon. Mae, the steward, must release equipment. The workshop keeps its own signing key.':'You can read this public notice. Only equipment delegates can recommend a loan.');
}
let recommended=false;

function workspaceIdentity(w){return w.who+' · '+desks[w.desk][0];}
function catalog(w) {
  if(w.desk==='shop')return ['projector'];
  return owner(w)?['music','photo','note','list']:['music','list'];
}
function canRead(key) {
  return library.shared[key].grant===library.provider;
}
function appChoices(w) {
  const available=owner(w)?['music','note','photo']:w.desk==='shop'?['projector']:w.desk==='club'?['music','program']:['music'];
  return available.map(key=>{
    const [title,info]=apps[key];
    const glyph={projector:'work',program:'public'}[key]||key;
    return btn('open:'+key,tile(glyph)+`<span>${title}<small>${info}</small></span>`+icon('right',16),'row');
  }).join('');
}
function content(w,view) {
  const shop=w.desk==='shop';
  switch(view) {
    case 'home':return home(w);
    case 'music':return music(w);
    case 'activity':return activity(w);
    case 'note':
    case 'photo':return resource(w,view);
    case 'files':return heading('Resources',owner(w)?'Notes and pictures at '+library.provider+'. Music comes from the trio.':desks[w.desk][2]+' · '+contexts[w.desk][w.who])+
      catalog(w).map(showItem).join('')+(owner(w)?btn('go:service','Manage storage','link'):'');
    case 'apps':return heading('Applications','Available to '+workspaceIdentity(w))+appChoices(w);
    case 'people':return heading('People')+
      (shop?block('Mae','Equipment steward · Makes the final loan decision.',btn('go:home','Visit Workshop')):
      btn('go:jo',avatar('Jo')+'<span>Jo Alvarez<small>Friday Jazz · Curator</small></span>'+icon('right'),'row'))+
      btn('persona',avatar(w.who)+`<span>${w.who}<small>${contexts[w.desk][w.who]}</small></span>`+icon('right'),'row');
    case 'jo':return heading('Jo Alvarez','Curator · River Valley Jazz Club')+
      block('Friday Jazz','“One record to carry you into the weekend.”',primary('go:list','Open publication'))+
      block('Our relationship',`${follows.has(workspaceIdentity(w))?'Following Friday Jazz':'You haven’t followed this list.'} ${owner(w)?'Items Jo can read in your library: '+(Object.keys(library.shared).filter(canRead).map(k=>items[k][0]).join(', ')||'none')+'.':''}`,owner(w)?btn('go:shield','Review access'):'',badge('Private'));
    case 'public':
      if(shop)return heading('Publications')+block('Workshop notices','Friday’s projector request is open for review.',btn('go:home','See request'));
      return heading('Publications')+showItem('list')+
      (owner(w)?block('Friday setup',library.published?`Announcement visible. The stable link points to revision ${library.revision}. The note still requires access.`:'Publish a title and a link so readers know what to ask for. Grants remain separate.',
        (library.published?btn('suspend','Suspend announcement'):primary('publish','Preview announcement'))+btn('joRead:note','Try as Jo')):'');
    case 'list':return heading('Friday Jazz','A weekly selection by Jo Alvarez')+
      block('This Friday','“Listen for the piano answering the bass. Imagine that under the chase scene.”',
        primary('open:music','Open Music')+btn('follow',follows.has(workspaceIdentity(w))?'Unfollow':'Follow Friday Jazz'))+
      block('Where this came from','The River Trio made the recording. Jo selected it. Saving a follow is private to '+workspaceIdentity(w)+'. Checking later can reveal interest to a provider.',btn('go:jo','Visit Jo'));

    case 'network':return heading('Networks','Connections on this device. Each network remembers the last identity you chose there.')+
      ['club','shop'].map(key=>block(desks[key][2],contexts[key][personas[key]],
        btn('place:'+key,'Visit as '+personas[key]),badge('Connected'))).join('')+
      block('Hillside Library',attached?'Attachment saved. No identity presented. You have no membership or service grants.':'An invitation from the librarian is waiting for review.',
        attached?btn('detach','Forget connection'):primary('invite','Inspect invitation'),badge(attached?'Attached':'Invitation'));
    case 'service':
      if(shop)return heading('Services')+block('Equipment desk','Orchard Workshop manages loans. '+contexts.shop[w.who]+'.',btn('go:home','View request'));
      if(w.desk==='club')return heading('Services')+block('Club directory','River Valley Jazz Club recognizes you as '+contexts.club[w.who]+'.',btn('go:shield','Membership'))+
        block('Screening room','The club hosts the Friday program.',btn('go:home','View program'));
      return heading('Services',owner(w)?'Personal network · Storage and backup':'Service choices for '+workspaceIdentity(w))+
      (owner(w)?block(library.provider,'Library · Friday setup and Orchard bridge. '+(job.status==='done'?'3':'4')+' credits per month. Your signing key stays with you.',
        primary('compare',job.status==='idle'?'Compare providers':'Inspect move'),badge('Storage'))+
        block('Home directory','Recognizes your signing credential and assigns storage for the library.',btn('go:network','View networks'))+
        block('Offer storage','Set aside 5 GB on this machine at 1 credit per month. A listing is an offer. No agreement has been accepted.',
        btn('offer',offer?'Withdraw offer':'Review offer'),badge(offer?'Listed':'Draft')):
        block('Personal storage','No library provider selected for Nightingale.',btn('persona','Change persona')));
    case 'shield':return heading(w.desk==='personal'?'Access':'Membership',contexts[w.desk][w.who])+(owner(w)?
      ['photo','note'].map(key=>block(items[key][0],accessDetails(key),accessActions(key),badge(canRead(key)?'Jo can read':'No grant'))).join(''):
      block(desks[w.desk][2],'Your current role belongs to this place. Choose another identity to compare its permissions.',btn('persona','View personas')));
    case 'search':return heading('Search')+`<input class="query" type="search" value="${escapeText(w.query||'')}" placeholder="Find a person, resource or place" aria-label="Search">
      <div class="results">${searchResults(w,w.query||'')}</div>`;
  }
}
function searchResults(w,text) {
  const match=str=>str.toLowerCase().includes(text.trim().toLowerCase());
  const found=catalog(w).filter(key=>match(items[key].slice(0,3).join(' '))).map(showItem);
  for(const [key,[name,glyph]] of Object.entries(sections)){
    const label=key==='shield'&&w.desk!=='personal'?'Membership':name;
    if(!['list','search'].includes(key)&&(key!=='jo'||w.desk!=='shop')&&match(label))found.push(btn('go:'+key,icon(glyph)+label,'row'));
  }
  return found.join('')||'<p>No matches here.</p>';
}
function accessDetails(key) {
  const s=library.shared[key];
  return (canRead(key)?'Read grant at '+library.provider+'. ':s.link?'Jo knows the address. No active grant. ':'No grant or direct link sent. ')+
    (s.copy?'Jo keeps a copy of revision '+s.copy+'. ':'')+(key==='note'&&library.published?'Public title and address.':'');
}
function accessActions(key) {
  return btn('share:'+key,'Share…')+(canRead(key)?btn('withdraw:'+key,'Withdraw read'):'')+btn('joRead:'+key,'Try as Jo');
}
function mediaTime(n) {
  return Math.floor(n/60)+':'+String(Math.floor(n%60)).padStart(2,'0');
}
function music(w) {
  return `<div class="player">
    <img class="album" src="bridge.svg" alt="River Trio cover with a sunset above the bridge">
    <div class="track"><div><h2>Under the Bridge</h2><p>River Trio</p></div>
      ${btn('favorite',icon('heart',22),favorites.has(workspaceIdentity(w))?'liked tool':'tool','Favorite recording',`aria-pressed="${favorites.has(workspaceIdentity(w))}"`)}</div>
    <input type="range" class="seek" min="0" max="18" step=".05" value="0" aria-label="Playback position">
    <div class="times"><span id="elapsed"></span><span id="duration"></span></div>
    <div class="transport">${tool('volume',audio.muted?'mute':'volume','Toggle sound')}
      ${tool('rewind','rewind','Back five seconds')}
      ${btn('play','','play','Play')}
      ${tool('forward','forward','Forward five seconds')}
      ${tool('source','public','Open Jo’s list')}</div></div>`;
}
function miniPlayer() {
  return btn('player',`<img src="bridge.svg" alt=""><span>Under the Bridge<small>${workspaceIdentity(player)}</small></span>`,'miniTrack')+
    btn('play','','play','Play')+tool('stop','close','Stop music');
}
function updateMedia() {
  const play=$('[data-do=play]');
  if(!play)return;
  const duration=audio.duration||18;
  const range=$('.seek');
  if(range) {
    range.max=duration;range.value=audio.currentTime;
    range.style.setProperty('--progress',audio.currentTime/duration*100+'%');
    $('#elapsed').textContent=mediaTime(audio.currentTime);
    $('#duration').textContent=mediaTime(duration);
  }
  const label=audio.paused?'Play':'Pause';
  if(play.title!==label||!play.innerHTML) {
    play.innerHTML=icon(audio.paused?'play':'pause',26);
    play.title=label;play.setAttribute('aria-label',label);
  }
}
function jobInfo() {
  const message={idle:'Ready for comparison.',running:'Copying. Valley Cooperative still accepts edits.',paused:'Copy paused. Your old provider still holds the library.',done:'Moved to Hill Storage. The original addresses and history survived. Check Jo’s access.'};
  return `<p>${message[job.status]}</p><progress value="${job.percent}" max="100"></progress>
    <div class="line"><small class="percent">${job.percent}% · ${job.status}</small>${job.status==='done'?btn('accessHome','Review access','link'):btn('pauseJob',job.status==='paused'?'Resume':'Pause')}</div>`;
}
function activity(w) {
  const recent=events.filter(e=>e.session===w);
  return heading('Activity',workspaceIdentity(w))+
    (owner(w)?(job.status!=='idle'?`<section class="block"><h3>Library transfer</h3><div class="job">${jobInfo()}</div></section>`:'')+
    block('Storage agreement',library.provider+' · '+(job.status==='done'?3:4)+' credits per month. '+(offer?'5 GB offered to neighbors.':'No capacity offered to others.'),btn('serviceHome','Manage services')):'')+
    '<h2>Recent decisions</h2>'+(recent.map(e=>`<p>${e.message}</p>`).join('')||'<p>No changes here yet.</p>');
}
function resource(w,key) {
  const header=`<div class="line"><h2>${items[key][0]}</h2>
    ${btn('share:'+key,icon('share',16)+'Share')}</div>
    <p>${library.provider} · Revision ${key==='note'?library.revision:1}</p>`;
  if(key==='photo')return header+`<img class="picture" src="../assets/screening.webp" alt="The orchard and the bridge before the village hall">
    <div class="actions">${btn('inspect:photo','Properties')+btn('accessHome','Manage access')}</div>`;
  return header+`<textarea aria-label="Friday setup note" maxlength="3000">${escapeText(w.draft??library.text)}</textarea>
    <div class="actions">${primary('save','Save revision')}${btn('publish','Publish link…')}${btn('inspect:note','Properties')+btn('discard','Discard draft','','',w.draft===undefined||w.draft===library.text?'hidden':'')}</div>`;
}
function ask(title,body,buttons='') {
  dialog.innerHTML=`<div class="line"><h2 id="question">${title}</h2>${tool('dismiss','close','Dismiss')}</div>
    ${body}${buttons?`<div class="actions">${buttons}${btn('dismiss','Cancel')}</div>`:''}`;
  if(!dialog.open)dialog.showModal();
  dialog.scrollTop=0;
  $('button',dialog).focus();
}
function dismiss() {dialog.close();}
function commit(message) {
  dismiss();log(message);draw();
}
function guide() {
  const paths=[
    ['personal','list','Keep the music playing','Open Music, press play and visit Jazz Club. Tap the track to return.'],
    ['club','home','Change personas','Choose Nightingale from the name at the top. Compare club roles, then visit Workshop.'],
    ['personal','network','Accept an invitation','Inspect Hillside Library. Which rights have you gained?'],
    ['personal','files','Publish a note','Edit Friday setup. Leave and return, then save and publish its link.'],
    ['personal','shield','Share one picture','Send Jo a link, grant a read, save a copy as Jo and withdraw access.'],
    ['personal','service','Change storage','Start a move. Visit another network, then check Personal → Activity.']
  ];
  ask('Explore the desktop',`<p>Offline prototype · Fictional people, permissions and costs. Reload to reset. Use Ctrl or ⌘ + K to search.</p>
    <p><a href="walkthrough.html" target="_blank" rel="noopener">Try Mira and Jo’s desktops</a> · Write a post, copy the feed link and try two themes in a new tab.</p>
    ${paths.map(([desk,view,name,hint])=>btn('tour:'+desk+':'+view,`<span>${name}<small>${hint}</small></span>`+icon('arrow',16),'row')).join('')}
    <p>Save your current place and section in this tab. Returning leaves grants, jobs and drafts as they are.</p>`,
    btn('bookmark','Save place')+(bookmark?btn('return','Return to '+desks[bookmark.desk][0]):'')+btn('reset','Start over'));
}
function inspect(key) {
  const revision=key==='note'?library.revision:1;
  ask(items[key][0],`<p>Dragon · Personal · Revision ${revision}</p>
    <code>personal/library/${key}</code>
    <p>${library.provider} stores this item. ${accessDetails(key)}</p>
    <p>The label above stands in for a stable address. It stays the same if you change hosts.</p>`,btn('share:'+key,'Share…'));
}
function share(key) {
  const title=items[key][0];
  ask('Share with Jo Alvarez',`<p>From <b>Dragon · Personal</b> to <b>Jo · Jazz Club</b>. Jo will learn which identity sent this.</p>
    ${block(title,accessDetails(key))}
    <p>Send a title and stable link alone, or also let Jo read this single item, including future revisions, until the grant ends. He can keep copies. The rest of the library stays private.</p>
    <p>Jo already has a route to the provider. This exercise uses an ordinary item and a simulated grant.</p>`,
    btn('send:'+key+':link','Send link only')+(canRead(key)?'':primary('send:'+key+':grant','Grant read & send')));
}
function readAsJo(key) {
  const s=library.shared[key],allowed=canRead(key);
  if(key==='note'&&library.published)s.link=true;
  const hasLink=s.link;
  const preview=key==='photo'?'<img class="picture" src="../assets/screening.webp" alt="Orchard bridge">':
    `<pre>${escapeText(library.text)}</pre>`;
  ask('Jo’s view · Simulated',`<p>${hasLink?items[key][0]+' · '+library.provider:'No link received'}</p>
    ${allowed?badge('Read allowed')+preview:badge('No live access','warn')+`<p>${hasLink?'The link identifies this item. The provider has no active read grant for Jo.':'Jo has no address for this resource.'}</p>`}
    ${s.copy?`<details><summary>Saved copy · Revision ${s.copy}</summary>${key==='photo'?preview:`<pre>${escapeText(s.text)}</pre>`}</details>`:''}`,
    allowed?primary('keep:'+key,'Save a copy as Jo'):btn('share:'+key,'Review sharing'));
}
function compare() {
  if(job.status!=='idle')return navigate('activity');
  ask('Move the personal library?',`<p>Dragon · Personal · Simulated offers</p>
    ${block('Valley Cooperative','4 credits per month · Current host')}
    ${block('Hill Storage','3 credits per month · 1 credit to move both items')}
    <p>Copy the note and picture, verify the last revision, then switch. Addresses and signed history stay intact. <b>Jo needs a fresh grant at Hill Storage.</b> Existing copies stay with him.</p>
    <p>This trial assumes a cooperative handoff. The copy continues if you leave Activity.</p>`,primary('move','Approve move'));
}
function choosePersona(w) {
  ask('Act in '+desks[w.desk][0],'<p>Choose an identity for this place. Each identity keeps its own drafts, follows and searches.</p>'+
    Object.entries(contexts[w.desk]).map(([name,role])=>btn('identity:'+name,avatar(name)+
      `<span>${name}<small>${role}</small></span>${name===w.who?badge('Current'):icon('right',16)}`,'row')).join('')+
    '<p>Your choices in other places stay the same.</p>');
}
function tickJob() {
  if(job.status!=='running')return;
  job.percent=Math.min(100,job.percent+2);
  if(job.percent===100) {
    library.provider='Hill Storage';
    job.status='done';
    // A decision preview about the previous host must be inspected again.
    if(dialog.open && $('[data-do^="send:"],[data-do^="revoke:"],[data-do^="keep:"],code',dialog))dismiss();
    log('Library moved · Review access at Hill Storage',session('personal','Dragon'));
    if(owner(current))draw();
  } else {
    for(const el of document.querySelectorAll('.job')) {
      $('progress',el).value=job.percent;
      $('.percent',el).textContent=job.percent+'% · '+job.status;
    }
  }
}
function stopMusic() {
  audio.pause();
  audio.currentTime=0;
  if(player)player.history=player.history.filter(view=>view!=='music');
  player=null;
}
function openItem(key) {
  if(key==='projector')return current.who==='Dragon'?act('loan'):navigate('home');
  if(key==='program')return navigate('home');
  if(key==='music') {
    if(player && player!==current) {
      return ask('Music is already open',`<p>Return to ${workspaceIdentity(player)}, or stop that player and start here as ${current.who}? Each identity keeps its own favorites.</p>`,
        btn('player','Return to player')+primary('replacePlayer','Start here'));
    }
    player=current;
  }
  navigate(key);
}
function act(action) {
  const w=current;
  const [cmd,arg,mode]=action.split(':');
  switch(cmd) {
    case 'menu':return toggleSidebar();
    case 'guide':return guide();
    case 'bookmark':
      bookmark={desk:w.desk,who:w.who,view:page(w)};
      return commit('Saved your place in '+desks[w.desk][0]);
    case 'return':
      return visit(bookmark.desk,bookmark.view==='music'&&player!==session(bookmark.desk,bookmark.who)?'apps':bookmark.view,bookmark.who);
    case 'reset':return ask('Start over?','<p>Discard your sample drafts, saved place and decisions?</p>',primary('reload','Reset prototype'));
    case 'reload':return location.replace(location.pathname);
    case 'tour':return visit(arg,mode,'Dragon');
    case 'place':return visit(arg);
    case 'persona':return choosePersona(w);
    case 'identity':
      if(arg===w.who)return dismiss();
      return visit(w.desk,'home',arg);
    case 'dismiss':return dismiss();
    case 'go':return navigate(arg);
    case 'prev':if(w.history.length>1)w.history.pop();break;
    case 'open':return openItem(arg);
    case 'player':return visit(player.desk,'music',player.who);
    case 'replacePlayer':dismiss();stopMusic();return openItem('music');
    case 'stop':stopMusic();break;
    case 'discard':return ask('Discard draft?','<p>Keep only the last saved revision of Friday setup.</p>',primary('confirmDiscard','Discard'));
    case 'confirmDiscard':delete w.draft;return commit('Draft discarded');
    case 'favorite':{
      const id=workspaceIdentity(w);
      if(favorites.has(id)){favorites.delete(id);notice('Removed from favorites');}
      else {favorites.add(id);notice('Saved as a favorite for '+w.who);}
      break;
    }
    case 'source':return navigate('list');
    case 'play':
      if(audio.paused)audio.play().catch(()=>notice('Audio unavailable · Check the local site assets'));
      else audio.pause();
      return;
    case 'rewind':audio.currentTime=Math.max(audio.currentTime-5,0);return;
    case 'forward':audio.currentTime=Math.min(audio.currentTime+5,audio.duration||18);return;
    case 'volume':audio.muted=!audio.muted;break;
    case 'accessHome':return visit('personal','shield');
    case 'serviceHome':return visit('personal','service');
    case 'save':
      if(w.draft===undefined||w.draft===library.text)return notice('No unsaved changes');
      library.text=w.draft;delete w.draft;library.revision++;return commit('Friday setup saved · Revision '+library.revision);
    case 'publish':
      if(w.draft!==undefined&&w.draft!==library.text)return notice('Save the new revision before publishing');
      if(library.published)return visit('personal','public');
      return ask('Publish a link?',`<p>Dragon · Personal</p>${block('Friday setup','personal/library/note · Stable link · Revision '+library.revision)}
        <p>Anyone can see this title and address. Opening the note requires separate permission. New revisions use the same link.</p>`,primary('release','Publish announcement'));
    case 'release':library.published=library.revision;return commit('Announcement published · Note permissions unchanged');
    case 'suspend':library.published=0;return commit('Announcement suspended · Earlier copies may remain');
    case 'follow':{
      const id=workspaceIdentity(w);
      if(follows.has(id)){follows.delete(id);return commit(id+' unfollowed Friday Jazz');}
      follows.add(id);return commit(id+' followed Friday Jazz privately');
    }
    case 'share':return share(arg);
    case 'send':
      library.shared[arg].link=true;
      if(mode==='grant')library.shared[arg].grant=library.provider;
      log(items[arg][0]+(mode==='grant'?' · Read granted to Jo':' · Sent link only'));
      draw();return readAsJo(arg);
    case 'inspect':return inspect(arg);
    case 'joRead':return readAsJo(arg);
    case 'keep':
      if(!canRead(arg))return;
      Object.assign(library.shared[arg],arg==='note'?{copy:library.revision,text:library.text}:{copy:1});
      return commit('Jo saved a copy of '+items[arg][0]);
    case 'withdraw':return ask('Withdraw Jo’s read access?',`<p>${library.provider} will refuse the next read of ${items[arg][0]}. Jo keeps any copy already received.</p>`,primary('revoke:'+arg,'Confirm withdrawal'));
    case 'revoke':delete library.shared[arg].grant;return commit('Withdrawal confirmed · '+items[arg][0]);
    case 'submit':return ask('Submit as Nightingale?','<p>Send the public River Trio link to the club curator. This submission carries your artist identity.</p>',primary('post','Send submission'));
    case 'post':poster=true;return commit('Nightingale submitted the recording link');
    case 'loan':return ask('Equipment loan',`<p>Dragon · Delegated by Orchard Workshop</p><p>Projector · Friday 5–10 pm. ${recommended?'Recommendation sent. Awaiting Mae’s decision.':'You can recommend this request. Mae retains final authority.'}</p>`,recommended?'':primary('recommend','Recommend to Mae'));
    case 'recommend':recommended=true;return commit('Loan recommended · No equipment released');
    case 'invite':return ask('Inspect invitation','<p>Hillside Library · Sample fingerprint <b>73FA 9D10</b></p><p>In a live client, compare the full fingerprint independently. Here you can simulate saving a verified attachment. The library receives no persona or membership request.</p>',primary('attach','Accept attachment'));
    case 'attach':attached=true;return commit('Library attached · No membership');
    case 'detach':attached=false;return commit('Forgot the library connection');
    case 'compare':return compare();
    case 'move':job.status='running';dismiss();log('Started library move · 1 test credit');return navigate('activity');
    case 'pauseJob':job.status=job.status==='running'?'paused':'running';break;
    case 'offer':
      if(offer){offer=false;return commit('Storage offer withdrawn');}
      return ask('Offer storage as Dragon?','<p>List 5 GB at 1 credit per month in the sample market. A new customer would still need your approval.</p>',primary('listOffer','List offer'));
    case 'listOffer':offer=true;return commit('Storage offered · No commitment yet');
  }
  draw();
}
document.addEventListener('click',event=>{
  const button=event.target.closest('[data-do]');
  if(!button)return;
  if(drawer && button.dataset.do!=='menu')toggleSidebar();
  act(button.dataset.do);
});
document.addEventListener('input',event=>{
  const el=event.target;
  if(el.matches('.seek'))audio.currentTime=Number(el.value);
  if(el.matches('textarea')) {
    current.draft=el.value;
    $('[data-do=discard]').hidden=el.value===library.text;
  }
  if(el.matches('.query')) {
    current.query=el.value;
    el.nextElementSibling.innerHTML=searchResults(current,current.query);
  }
});
document.addEventListener('keydown',e=>{
  if(dialog.open)return;
  if(e.key==='Escape'&&drawer)toggleSidebar();
  if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='k') {
    e.preventDefault();
    drawer=false;
    navigate('search');
    $('.query').focus();
  }
});
narrow.addEventListener('change',()=>{drawer=false;syncSidebar();});
for(const type of ['timeupdate','play','pause','loadedmetadata','ended'])audio.addEventListener(type,updateMedia);
setInterval(tickJob,600);
// Stable entry points for reviewing a specific decision from the companion.
const starts = new Map([
  ['identities', ['club','home']], ['membership', ['personal','network']],
  ['publication', ['personal','public']], ['sharing', ['personal','shield']],
  ['services', ['personal','service']], ['workshop', ['shop','home']]
]);
const start = starts.get(new URLSearchParams(location.search).get('try'));
if(start)visit(...start);
else draw();
