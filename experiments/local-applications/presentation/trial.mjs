import {rejectInvalid} from "./gates.mjs";
import {composer, native, study, turn, validate} from './view.mjs';
import {surface, check, render, activate} from './adapter.mjs';
import replay from '../../../tests/application-runtime/publisher-composer.json';

const synthetic = location.search === '?study';
const controls = location.search === '?es' ? replay.spanish : replay.controls;
const frame = synthetic ? study : composer(controls);
document.querySelector(synthetic ? '#study' : '#composer').hidden = false;
const id = 'publisher1';
const message = surface(frame, id);
function measure(value, validate) {
  const runs = 200;
  const start = performance.now();
  for (let i = 0; i < runs; ++i) validate(value);
  return {bytes:new TextEncoder().encode(JSON.stringify(value)).length,
    microseconds:(performance.now()-start)*1000/runs};
}

const data = window.trial = {synthetic, events:[], actions:[], refused:0};
const left = turn(), right = turn();
function record(events, update) {
  if (!events) { data.refused++; return; }
  data.events.push(events);
  if (synthetic) update('Ready for host review');
  else if (JSON.stringify(events) === JSON.stringify(replay.events)) update(replay.status);
  else update('This draft has no recorded reply.');
}
const localStatus = native(document.querySelector('#typed'), frame, (id, value) =>
  record(left(id,value), localStatus));
const litStatus = render(document.querySelector('#lit'), message, event => {
  data.actions.push(event);
  record(activate(event, id, right), litStatus);
});
data.typed = measure(frame, validate);
data.lit = measure(message, check);
data.controlsBytes = new TextEncoder().encode(JSON.stringify(controls.slice(0,4))).length;
rejectInvalid(message);
