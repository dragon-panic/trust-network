const menu = document.querySelector('.menu');
const nav = document.querySelector('#nav');

function setMenu(open) {
  nav.classList.toggle('open', open);
  menu.setAttribute('aria-expanded', open);
}

menu.addEventListener('click', () => {
  setMenu(!nav.classList.contains('open'));
  if (nav.classList.contains('open')) nav.querySelector('a').focus();
});
document.addEventListener('click', event => {
  if (!menu.contains(event.target)) setMenu(false);
});
document.addEventListener('keydown', event => {
  if (event.key === 'Escape' && nav.classList.contains('open')) {
    setMenu(false);
    menu.focus();
  }
});

function showChoice(container, value) {
  for (const panel of container.querySelectorAll('[data-panel]')) {
    panel.hidden = panel.dataset.panel !== value;
  }
}

function setupMap() {
  const valley = document.querySelector('.valley');
  const buttons = valley.querySelectorAll('[data-view]');
  function select(button) {
    for (const other of buttons) other.setAttribute('aria-pressed', other === button);
    for (const route of valley.querySelectorAll('[data-route]')) {
      route.style.display = route.dataset.route === button.dataset.view ? 'block' : 'none';
    }
    showChoice(valley, button.dataset.view);
  }
  for (const button of buttons) button.addEventListener('click', () => select(button));
  select(buttons[0]);
}

function setupStory() {
  for (const control of document.querySelectorAll('[data-switch]')) {
    const update = () => showChoice(control.closest('.sheet'), control.value);
    control.addEventListener('change', update);
    update();
  }

  const edit = document.querySelector('#edit');
  function updateAccess() {
    document.querySelector('#access').textContent = edit.checked
      ? 'Ticket request accepted' : 'Ticket request refused';
  }
  edit.addEventListener('change', updateAccess);
  updateAccess();

  const form = document.querySelector('#pledges');
  const names = ['River Trio', 'Jo', 'Reader developer'];
  const dollars = cents => '$' + (cents / 100).toFixed(2);
  function settle() {
    let remaining = 500;
    const paid = [];
    form.querySelectorAll('input').forEach((option, index) => {
      if (option.checked) {
        remaining -= Number(option.value);
        paid.push(names[index] + ' receives ' + dollars(Number(option.value) - 5) + '.');
      }
    });
    document.querySelector('#left').value = dollars(remaining);
    document.querySelector('#settled').textContent = paid.length
      ? paid.join(' ') : 'No pledges this month. You keep the whole budget.';
  }
  form.addEventListener('change', settle);
  settle();
}

function setupConcert() {
  const form = document.querySelector('#tickets');
  const { jazz, film, price, crowd } = form.elements;
  function update(event) {
    const groups = Number(jazz.checked) + Number(film.checked);
    if (event?.target.type === 'checkbox') crowd.value = groups * 15;
    crowd.disabled = price.disabled = groups === 0;
    for (const range of [price, crowd]) {
      range.labels[0].querySelector('output').value = (range === price ? '$' : '') + range.value;
    }
    const sales = price.valueAsNumber * crowd.valueAsNumber;
    const balance = groups ? sales - 240 : 0;
    const margin = document.querySelector('#margin');
    margin.firstChild.textContent = !groups ? 'No booking' :
      balance > 0 ? 'Surplus' : balance < 0 ? 'Shortfall' : 'Break-even';
    margin.querySelector('output').value = '$' + Math.abs(balance);
    const needed = Math.ceil(240 / price.valueAsNumber);
    const party = groups === 2 ? 'Each club' : jazz.checked ? 'The jazz club' : 'The film society';
    const share = balance ? party + (balance > 0 ? ' keeps $' : ' covers $') +
      (Math.abs(balance) / groups).toFixed(2) + '.' : 'Both bills are covered exactly.';
    const threshold = needed > 42 ? 'Even a full hall falls short.' : 'It takes ' + needed + ' tickets to cover both bills.';
    document.querySelector('#settlement').textContent = groups
      ? '$' + sales + ' in sales against $240 in costs. ' + share + ' ' + threshold
      : 'Neither group has committed. No room or band is booked.';
  }
  form.addEventListener('input', update);
  update();
}

function setupComparison() {
  const choices = document.querySelectorAll('.comparison button');
  const result = document.querySelector('.result');
  const complete = result.querySelector('p').textContent;
  choices.forEach((choice, index) => {
    choice.addEventListener('click', () => {
      choices.forEach(button => button.setAttribute('aria-pressed', choice === button));
      result.querySelector('.track div').classList.toggle('cut', index === 0);
      result.querySelector('strong').textContent = (index ? '3,000' : '1,050') + ' of 3,000 frames played';
      result.querySelector('p').textContent = index ? complete :
        'Jo still has his membership and the opening scenes. His only delivery route is down, so his player has nowhere to get the next piece.';
    });
  });
}

function setupDemo() {
  const dialog = document.querySelector('dialog');
  const movie = dialog.querySelector('.movie');
  const scene = dialog.querySelector('.scene');
  const play = dialog.querySelector('.controls button');
  const time = dialog.querySelector('input');
  const frames = [
    ['One signed edition', 'Mira signs her film. The society and the library list the same edition.'],
    ['One membership', 'Jo pays 100 test credits to join. He sets a separate limit for buying encrypted pieces.'],
    ['A viewer earns 512 credits', 'Households deliver the film. Another viewer buys the opening pieces from Jo.'],
    ['Three suppliers become two', 'The studio, first catalog and one household disappear. Jo changes credentials. A payment reply goes missing.'],
    ['What did Jo buy again?', 'Only the missing pieces cost extra. The library has the edition, his membership stands and retrying the payment costs nothing.']
  ];
  const duration = Number(time.max);
  let elapsed = 0;
  let started;
  let timer;

  function render() {
    const index = Math.min(frames.length - 1, Math.floor(elapsed / duration * frames.length));
    if (Number(scene.dataset.frame) !== index) {
      scene.dataset.frame = index;
      dialog.querySelector('h2').textContent = frames[index][0];
      dialog.querySelector('#narration').textContent = frames[index][1];
    }
    time.value = elapsed;
    time.setAttribute('aria-valuetext', Math.floor(elapsed) + ' seconds');
    dialog.querySelector('.controls span').textContent = '0:' + String(Math.floor(elapsed)).padStart(2, '0') + ' / 0:30';
  }

  function setPlaying(playing) {
    clearInterval(timer);
    timer = null;
    if (playing) {
      if (elapsed >= duration) elapsed = 0;
      started = performance.now() - elapsed * 1000;
      timer = setInterval(() => {
        elapsed = Math.min((performance.now() - started) / 1000, duration);
        if (elapsed >= duration) setPlaying(false);
        render();
      }, 100);
    }
    movie.classList.toggle('paused', !playing);
    play.setAttribute('aria-label', playing ? 'Pause demo' : 'Play demo');
    play.querySelector('use').setAttribute('href', playing ? '#pause' : '#play');
    render();
  }

  document.querySelectorAll('.demo').forEach(button => {
    button.addEventListener('click', () => {
      elapsed = 0;
      dialog.showModal();
      setPlaying(true);
    });
  });
  play.addEventListener('click', () => setPlaying(!timer));
  time.addEventListener('input', () => {
    elapsed = Number(time.value);
    started = performance.now() - elapsed * 1000;
    render();
  });
  dialog.querySelector('.dismiss').addEventListener('click', () => dialog.close());
  dialog.addEventListener('click', event => { if (event.target === dialog) dialog.close(); });
  dialog.addEventListener('close', () => setPlaying(false));
}

setupMap();
setupStory();
setupConcert();
setupComparison();
setupDemo();
document.documentElement.classList.add('interactive');
