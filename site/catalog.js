// Fictional works and lists packaged with the offline demonstration.
// An entry refers to one edition. Several lists can refer to the same entry.
const works = {
  bridge: {
    title: 'Under the Bridge', creator: 'River Trio', type: 'Jazz', date: 12,
    note: 'Original cut · Listen for the piano answering the bass.',
    audio: 'assets/bridge.mp3'
  },
  bridge2: {
    title: 'Under the Bridge · corrected cut', creator: 'River Trio', type: 'Jazz', date: 12,
    note: 'The trio fixed a clipped bass note. Only the original excerpt is available here.'
  },
  train: {
    title: 'The Last Train', creator: 'Lena Vale', type: 'Jazz', date: 11,
    note: 'A waltz for the ride home. The original host went offline. The reference survives but the recording is unavailable.'
  },
  night: {
    title: 'Night Ferry', creator: 'River Trio', type: 'Jazz', date: 19,
    note: 'A new Friday pick from the trio’s studio session. Full recording for members. A recommendation alone gives no access.'
  },
  window: {
    title: 'One Open Window', creator: 'Iris Lee', type: 'Jazz', date: 18,
    note: 'A piano solo recorded in an apartment. In the last bar you can hear the street.'
  },
  hall: {
    title: 'A silent film in search of a band', creator: 'Valley Film Society', type: 'Screening', date: 10,
    note: 'Forty-two seats, one projector and an empty orchestra pit. Who would you invite?'
  },
  rain: {
    title: 'Where the rain goes', creator: 'Hillside Farm', type: 'Garden', date: 9,
    note: '“Start at 2:14. Watch where she puts the first stone.” — María',
    link: 'whitepaper.html#publication'
  },
  council: {
    title: 'A late bus after the show', creator: 'Jo', type: 'City politics', date: 11,
    note: '“The last bus leaves ten minutes before the concert ends. I’d move it back half an hour.” — Jo'
  },
  record: {
    title: 'Copper Street', creator: 'The Laurel Quartet', type: 'Release', date: 8,
    note: 'A brass quartet recorded in the old station. The label publishes this release list.'
  },
  newVoice: {
    title: 'Along the ridge', creator: 'Alma Cruz', type: 'Discovery', date: 7,
    note: 'A first set for voice and guitar, drawn from the village’s open submissions.'
  }
};

const playlists = {
  friday1: ['bridge', 'train'],
  studio: ['bridge'],
  friday2: ['night', 'window'],
  screenings: ['hall'],
  hillsides: ['rain'],
  letters: ['council'],
  releases: ['record']
};

// A subscription follows a series of playlists. A pin chooses an exact list.
const series = {
  jazz: { name: 'Jo · Friday Jazz', address: 'jo/jazz' },
  trio: { name: 'River Trio · Studio', playlist: 'studio' },
  film: { name: 'Film society · Screenings', playlist: 'screenings' },
  garden: { name: 'María · Garden notes', playlist: 'hillsides' },
  city: { name: 'Jo · City politics', playlist: 'letters' },
  label: { name: 'Brass Press · Releases', playlist: 'releases' }
};

// The two clubs quote one review. Ana reviewed the same exact cut separately.
const reviews = {
  jo: { cut: 'bridge', text: '“Wait for the piano to answer the bass. Imagine this under the chase scene.” — Jo' },
  ana: { cut: 'bridge', text: '“I’d use the quieter passage over the closing credits.” — Ana' }
};

function fridayJazz(settings, story) {
  const entries = [{ id: 'june-12', address: 'jo/friday1' }];
  if (settings.week) entries.push({ id: 'june-19', address: 'jo/friday2' });
  const first = settings.pin || !settings.week;
  const { address } = first ? entries[0] : entries[1];
  const removed = first && story.withdrawn && !settings.pin;
  return {
    feed: { address: series.jazz.address, revision: entries.length, entries },
    playlist: { address, revision: removed ? 2 : 1,
      items: removed ? ['train'] : playlists[first ? 'friday1' : 'friday2'] }
  };
}
