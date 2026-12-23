import {A2uiSurface} from '@a2ui/lit';
import {MessageProcessor, basicCatalog, STRICT_VALIDATION, PayloadValidator,
  AgentToRendererMessageSchema, RendererToAgentMessageSchema} from '@a2ui/web_core/v1_0';
import {validate} from './view.mjs';

const validator = new PayloadValidator(basicCatalog, STRICT_VALIDATION);
const ref = id => id === 0 ? 'root' : 'c' + id;
const binding = id => ({'@path':'/' + ref(id)});

// This trial exports one local frame. It accepts no incoming A2UI surfaces.
export function surface(nodes, surfaceId) {
  const components = [];
  const dataModel = {};
  for (const n of validate(nodes).values()) {
    const id = ref(n.id);
    switch (n.kind) {
      case 'group': case 'list':
        components.push({id, component:n.kind === 'group' ? 'Column' : 'List',
          children:n.children.map(ref)});
        break;
      case 'multiline':
        dataModel[id] = n.value;
        components.push({id, component:'TextField', label:n.label, variant:'longText', value:binding(n.id)});
        break;
      case 'action':
        if (n.id !== 20) throw Error('Unexpected action');
        components.push({id:id + 'label', component:'Text', text:n.label},
          {id, component:'Button', child:id + 'label', variant:'primary',
            action:{event:{name:'activate', context:{draft:binding(116)}}}});
        break;
      case 'status':
        dataModel[id] = n.text;
        components.push({id, component:'Text', text:binding(n.id), '@accessibility':{live:'polite'}});
        break;
      default:
        components.push({id, component:'Text', text:n.text});
    }
  }
  return {version:'1.0', createSurface:{surfaceId, catalogId:basicCatalog.id,
    sendDataModel:false, components, dataModel}};
}
export function check(message) {
  AgentToRendererMessageSchema.parse(message);
  for (const c of message.createSurface?.components ?? []) validator.validateComponent(c);
}
export function activate(message, surfaceId, submit) {
  RendererToAgentMessageSchema.parse(message);
  const a = message.action;
  if (a?.surfaceId !== surfaceId || a.sourceComponentId !== ref(20) ||
      a.name !== 'activate' || Object.keys(a.context).join() !== 'draft') return null;
  return submit(20, a.context.draft);
}
export function render(container, message, outboundListener) {
  check(message);
  const processor = new MessageProcessor([basicCatalog], undefined, {
    version:'1.0', validationConfig:STRICT_VALIDATION, unifiedOutbound:true, outboundListener
  });
  processor.onSurfaceCreated(model => {
    const el = new A2uiSurface();
    el.surface = model;
    container.append(el);
  });
  processor.processMessages([message]);
  return value => {
    const update = {version:'1.0', updateDataModel:{surfaceId:message.createSurface.surfaceId,
      path:'/c4',value}};
    check(update);
    processor.processMessages([update]);
  };
}
