// Two forms are enough for the integer examples in these two locales.
export const extension = 'json';

export function load(locale, source, inventory) {
  const plural = new Intl.PluralRules(locale);
  const integer = new Intl.NumberFormat(locale);
  const usd = new Intl.NumberFormat(locale, {style:'currency', currency:'USD', currencyDisplay:'code'});
  const date = new Intl.DateTimeFormat(locale, {dateStyle:'long', timeStyle:'short'});
  const messages = new Map();
  for (const [key, ...forms] of JSON.parse(source)) {
    const spec = inventory.get(key);
    if (!spec || messages.has(key) || forms.length !== (spec.count ? 2 : 1)) {
      throw Error('Unexpected, duplicate or incomplete entry');
    }
    const patterns = forms.map(form => {
      // Only literal text and named slots. No nested expressions or references.
      const parts = form.split(/\{([a-z]+)\}/);
      const remaining = new Set(Object.keys(spec));
      for (const [i, text] of parts.entries()) {
        if (i % 2 ? !remaining.delete(text) : /[{}]/.test(text)) throw Error('Invalid slot');
      }
      if (remaining.size) throw Error('Missing slot');
      return parts;
    });
    messages.set(key, args => {
      const index = spec.count && plural.select(args.count) !== 'one' ? 1 : 0;
      let result = '';
      for (const [i, part] of patterns[index].entries()) {
        if (!(i % 2)) {
          result += part;
          continue;
        }
        const value = args[part];
        const text = {integer, usd, date}[spec[part]]?.format(value) ?? value;
        result += '\u2068' + text + '\u2069';
      }
      return result;
    });
  }
  if (messages.size !== inventory.size) throw Error('Missing entry');
  return (key, args) => messages.get(key)(args);
}
