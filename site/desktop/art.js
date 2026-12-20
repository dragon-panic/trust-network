// Local line art for the shell and application tiles.
const paths = {
  person:'M4 21v-2a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v2M16 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0',
  home: 'M3 10 12 3l9 7v10a1 1 0 0 1-1 1h-5v-7H9v7H4a1 1 0 0 1-1-1Z',
  browser: 'M2 7a2 2 0 0 1 2-2h6l2 2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2Z M3 11h18',
  files: 'M4 4h6l2 3h8a2 2 0 0 1 2 2l-2 10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2M2 10h20',
  people: 'M14 21v-2a5 5 0 0 0-5-5H7a5 5 0 0 0-5 5v2M12 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0M16 4a4 4 0 0 1 0 7m1 4q5 1 5 6',
  public: 'M5 19h.01M4 11a9 9 0 0 1 9 9M4 4a16 16 0 0 1 16 16M6 19a1 1 0 1 1-2 0 1 1 0 1 1 2 0',
  network:'M2 20 12 3l10 17H2Zm10-17v11l10 6M12 14 2 20',
  service:'M3 4h18v6H3ZM3 14h18v6H3ZM7 7h1m-1 10h1',
  shield:'M12 2q5 3 9 3v6q0 7-9 11-9-4-9-11V5q4 0 9-3Zm-4 10 3 3 5-6',
  search:'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6',
  left:'m15 6-6 6 6 6', right:'m9 6 6 6-6 6',down:'m6 9 6 6 6-6',
  close:'M6 6l12 12M18 6 6 18', sidebar:'M3 4h18v16H3ZM10 4v16',
  note:'M5 3h14v13l-5 5H5ZM14 21v-5h5M8 8h8m-8 4h6',
  music:'M9 17V6l11-3v12M9 17a3.5 3 0 1 1-7 0 3.5 3 0 1 1 7 0m11-2a3.5 3 0 1 1-7 0 3.5 3 0 1 1 7 0M9 10l11-3',
  photo:'M4 3h16a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1ZM3 18l6-6 3 3 4-5 5 6M10 8a1 1 0 1 1-2 0 1 1 0 1 1 2 0',
  apps:'M3 3h7v7H3Zm11 0h7v7h-7ZM3 14h7v7H3Zm11 0h7v7h-7Z',
  guide:'M2 5q5-3 10 0 5-3 10 0v15q-5-3-10 0-5-3-10 0ZM12 5v15',
  activity:'M2 12h5l3-9 4 18 3-9h5',
  work:'M5 7h14q2 0 2 2v10q0 2-2 2H5q-2 0-2-2V9q0-2 2-2M8 7V4h8v3M3 12q9 5 18 0M12 13v3',
  check:'m4 12 5 5L20 6', plus:'M4 12h16M12 4v16',
  share:'M4 13v6q0 2 2 2h12q2 0 2-2v-6M12 15V3M7 8l5-5 5 5',
  play:'M7 4 20 12 7 20Z', pause:'M6 5h4v14H6Zm8 0h4v14h-4Z',
  rewind:'M12 5 3 12l9 7zm9 0-9 7 9 7Z', forward:'M3 5l9 7-9 7Zm9 0 9 7-9 7Z',
  volume:'M3 9h4l6-5v16l-6-5H3Zm13-1q4 4 0 8m3-11q7 7 0 14', mute:'M3 9h4l6-5v16l-6-5H3Zm14 0 5 6m0-6-5 6',
  heart:'M12 21 4 13C-3 5 7 0 12 7c5-7 15-2 8 6Z',
  layout:'M3 4h18v16H3ZM13 4v16m0-8h8', more:'M4 12h.1m7.9 0h.1m7.9 0h.1',
  clock:'M21.5 12a9.5 9.5 0 1 1-19 0 9.5 9.5 0 1 1 19 0M12 6v6l4 2',
  settings:'M3 6h6m4 0h8M9 4h4v4H9ZM3 12h11m4 0h3m-7-2h4v4h-4ZM3 18h3m4 0h11M6 16h4v4H6Z',
  menu:'M3 6h18M3 12h18M3 18h18', copy:'M8 8h12v13H8ZM4 16V3h12',
  arrow:'M3 12h18m-7-7 7 7-7 7', back:'M21 12H3m7-7-7 7 7 7'
};
function icon(name, size=18) {
  const fill = ['play','pause','rewind','forward'].includes(name) ? 'currentColor' : 'none';
  return `<svg aria-hidden="true" width="${size}" height="${size}" viewBox="0 0 24 24" stroke="currentColor" stroke-width="${name==='more'?4:1.8}" stroke-linecap="round" stroke-linejoin="round" fill="${fill}"><path d="${paths[name]}"/></svg>`;
}
function tile(name) {
  return `<span aria-hidden="true" class="tile ${name}">${icon(name,28)}</span>`;
}
