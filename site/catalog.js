// Fictional works and lists packaged with the offline demonstration.
// An entry refers to one edition. Several lists can refer to the same entry.
const works = {
  bridge: {
    title: 'Under the Bridge', creator: 'River Trio', type: 'Jazz', date: 12,
    note: '“Wait for the piano to answer the bass. Imagine this under the chase scene.” — Jo',
    audio: 'assets/bridge.mp3',
    paths: ['Jo heard the trio rehearse and wrote the Friday note.',
      'The jazz club and the film society both quoted Jo. Two links, one review.',
      'A separate opinion from Ana at the hall — “I’d use the quieter passage over the closing credits.”']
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
  friday2: ['night', 'window'],
  screenings: ['hall'],
  hillsides: ['rain'],
  letters: ['council'],
  releases: ['record']
};

// A subscription follows a series of playlists. A pin chooses an exact list.
const series = {
  jazz: { name: 'Jo · Friday Jazz', editions: ['friday1', 'friday2'] },
  film: { name: 'Film society · Screenings', editions: ['screenings'] },
  garden: { name: 'María · Garden notes', editions: ['hillsides'] },
  city: { name: 'Jo · City politics', editions: ['letters'] },
  label: { name: 'Brass Press · Releases', editions: ['releases'] }
};
