import {activate, check} from './adapter.mjs';
import {turn} from './view.mjs';

// Probe both sides of the narrow adapter separately from the UI exercise.
export function rejectInvalid(message) {
  let refused = 0;
  for (const change of [
    m => m.version = '0.9',
    m => m.createSurface.components[0].component = 'HostApproval',
    m => m.createSurface.components[0].children = 42,
    m => m.createSurface.components.find(c => c.component === 'TextField').variant = 'invalid'
  ]) {
    const copy = structuredClone(message);
    change(copy);
    try { check(copy); } catch { refused++; }
  }
  if (refused !== 4) throw Error('Invalid message or catalog entry admitted');
  const current = turn();
  const action = {name:'activate', sourceComponentId:'c20', surfaceId:message.createSurface.surfaceId,
    timestamp:new Date().toISOString(), context:{draft:'test'}};
  for (const change of [
    {surfaceId:'old'}, {sourceComponentId:'c116'}, {name:'approve'},
    {context:{draft:'test',other:true}}, {context:{draft:'x'.repeat(4001)}}
  ]) {
    if (activate({version:'1.0',action:{...action,...change}}, action.surfaceId, current))
      throw Error('Unexpected activation');
  }
  if (!activate({version:'1.0',action}, action.surfaceId, current)) throw Error('Lost valid activation');
}
