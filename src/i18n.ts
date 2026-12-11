export type Lang = string;
export type TFn = (key: string, ...args: (string | number)[]) => string;
export const DEFAULT_LANG: Lang = "en";

const dictionaries: Record<string, Record<string, string>> = {};
for (const [path, strings] of Object.entries(
  import.meta.glob<Record<string, string>>("./locales/*.json", { eager: true, import: "default" }),
)) {
  const code = path.split("/").pop()!.replace(/\.json$/, "");
  dictionaries[code] = strings;
}

export function availableLangs(): Lang[] {
  return Object.keys(dictionaries);
}

export function translate(lang: Lang, key: string, ...args: (string | number)[]): string {
  let text = dictionaries[lang]?.[key] ?? dictionaries[DEFAULT_LANG]?.[key] ?? key;
  args.forEach((arg, i) => {
    text = text.replaceAll(`{${i}}`, String(arg));
  });
  return text;
}

export function makeT(lang: Lang): TFn {
  return (key, ...args) => translate(lang, key, ...args);
}
