// Local renderer nodes. The supplemental study exercises controls outside
// Publisher's first section, including a list and a synthetic address.
import { z } from 'zod';
export const feed = 'ids://74381cd1-6f0f-41f0-b137-596c31e40fd2/570ec364-a24c-45fe-bf3f-545914215f12/' +
  'cac19624-252d-e6bf-95a7-3663efb6323e/4ea140588150773ce3aace786aeef7f4049ce100fa649c94fbbddb960f1da942?schema=tn/publication/1';
export const study = [
  {id:0, kind:'group', children:[1,2,3,4,5,6,7]},
  {id:1, kind:'heading', text:'My feed'},
  {id:2, kind:'text', text:'Anyone can read and keep a published post.'},
  {id:116, kind:'multiline', label:'Post', value:''},
  {id:3, kind:'group', children:[116,20]},
  {id:20, kind:'action', label:'Post to my feed'},
  {id:4, kind:'status', text:'Draft'},
  {id:5, kind:'address', text:feed},
  {id:6, kind:'heading', text:'Earlier posts'},
  {id:7, kind:'list', children:[8]},
  {id:8, kind:'text', text:'The roses are blooming.'},
];
const id = z.uint32();
const bytes = value => new TextEncoder().encode(value).length;
export const text = z.string().max(4096).refine(s => bytes(s) <= 4096);
const edit = text.refine(s => bytes(s) <= 4000);

// Only export the composer's first section. Its exact order and bindings
// are part of this replay. A different required control must fail closed.
const section = z.tuple([
  z.strictObject({Group:z.strictObject({label:text, kind:z.literal('PublicFeed'), count:z.literal(3)})}),
  z.strictObject({Label:text}),
  z.strictObject({Multiline:z.strictObject({id:z.literal(116), label:text, value:edit})}),
  z.strictObject({Button:z.tuple([z.literal(20), text])})
]);
export function composer(controls) {
  const [{Group}, {Label}, {Multiline}, {Button}] = section.parse(controls.slice(0,4));
  if (bytes(Multiline.label) + 2 + bytes(Multiline.value) > 4096) throw Error('Oversized field');
  return [
    {id:0, kind:'group', children:[1,2,116,20,4]},
    {id:1, kind:'heading', text:Group.label},
    {id:2, kind:'text', text:Label},
    {kind:'multiline', ...Multiline},
    {id:Button[0], kind:'action', label:Button[1]},
    // Local placeholder for the status in the later, refused frame.
    {id:4, kind:'status', text:''},
  ];
}
const node = (kind, fields) => z.strictObject({id, kind:z.literal(kind), ...fields});
const schema = z.array(z.discriminatedUnion('kind', [
  ...['group','list'].map(kind => node(kind, {children:z.array(id).max(64)})),
  ...['heading','text','address','status'].map(kind => node(kind, {text})),
  node('multiline', {label:text, value:text}),
  node('action', {label:text})
])).min(1).max(64);

export function validate(nodes) {
  if (bytes(JSON.stringify(nodes)) > 16384) throw Error('Oversized frame');
  const map = new Map(schema.parse(nodes).map(n => [n.id,n]));
  if (map.size !== nodes.length) throw Error('Duplicate ID');
  const seen = new Set();
  function visit(id, depth) {
    if (depth > 8 || seen.has(id) || !map.has(id)) throw Error('Invalid child');
    seen.add(id);
    for (const child of map.get(id).children ?? []) visit(child, depth + 1);
  }
  visit(0, 1);
  if (seen.size !== map.size) throw Error('Unreachable controls');
  return map;
}

// Emit only the guest inputs. The signed component owns the proposal.
export function turn() {
  let live = true;
  return (id, value) => {
    if (!live || id !== 20 || !edit.safeParse(value).success || !value.trim()) return null;
    live = false;
    return [{Change:[116,value]}, {Activate:id}];
  };
}

export function native(container, nodes, submit) {
  const view = validate(nodes);
  const tags = {group:'div', heading:'h2', text:'p', address:'code', status:'output',
    list:'ul', multiline:'label', action:'button'};
  let draft;
  function render(id) {
    const n = view.get(id);
    const el = document.createElement(tags[n.kind]);
    el.textContent = n.text ?? n.label ?? '';
    if (n.kind === 'multiline') {
      draft = document.createElement('textarea');
      draft.value = n.value;
      el.append(draft);
    }
    if (n.kind === 'action') el.onclick = () => submit(n.id, draft.value);
    for (const child of n.children ?? []) {
      const target = n.kind === 'list' ? el.appendChild(document.createElement('li')) : el;
      target.append(render(child));
    }
    return el;
  }
  container.append(render(0));
  return status => { container.querySelector('output').textContent = status; };
}
