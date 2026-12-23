import {FluentBundle, FluentResource, FluentNumber} from '@fluent/bundle';

export const extension = 'ftl';

export function load(locale, source, inventory) {
  const bundle = new FluentBundle(locale);
  const errors = bundle.addResource(new FluentResource(source));
  if (errors.length) throw errors[0];
  const messages = new Map();
  for (const key of inventory.keys()) {
    const pattern = bundle.getMessage(key.replaceAll('.', '-'))?.value;
    if (!pattern) throw Error('Missing entry');
    messages.set(key, pattern);
  }
  return (key, args) => {
    if (args.amount !== undefined) {
      args = {...args, amount:new FluentNumber(args.amount, {
        style:'currency', currency:'USD', currencyDisplay:'code',
      })};
    }
    // No diagnostics array. Throw on the first error instead of displaying a fragment.
    return bundle.formatPattern(messages.get(key), args);
  };
}
