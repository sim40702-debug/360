import { describe, expect, it } from 'vitest';
import { dictionaries, translate } from './i18n';

describe('i18n', () => {
  it('italiano e inglese hanno le stesse chiavi', () => {
    expect(Object.keys(dictionaries.en).sort()).toEqual(Object.keys(dictionaries.it).sort());
  });
  it('nessuna traduzione vuota', () => {
    for (const lang of ['it', 'en'] as const)
      for (const [k, v] of Object.entries(dictionaries[lang])) expect(v.trim(), `${lang}:${k}`).not.toBe('');
  });
  it('i segnaposto coincidono tra le lingue', () => {
    const ph = (s: string) => (s.match(/\{\w+\}/g) ?? []).sort().join(',');
    for (const k of Object.keys(dictionaries.it) as (keyof typeof dictionaries.it)[])
      expect(ph(dictionaries.en[k]), k).toBe(ph(dictionaries.it[k]));
  });
  it('sostituisce i parametri', () => {
    expect(translate('it', 'common.images', { n: 26 })).toBe('26 immagini');
    expect(translate('en', 'settings.version', { v: '0.1.0' })).toBe('Version 0.1.0');
  });
});
