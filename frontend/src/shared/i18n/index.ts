import i18n from 'i18next'
import { initReactI18next } from 'react-i18next'

export const LANGUAGES = { en: 'English', fr: 'Français' } as const
export type Lang = keyof typeof LANGUAGES
/** Translation tree of one slice for one language; top-level keys are the slice's namespaces. */
export type Locale = Record<string, unknown>
export type Locales = Record<Lang, Locale>

const LANG_KEY = 'hypertube.lang'
const LANGS = Object.keys(LANGUAGES) as Lang[]

/**
 * Each slice owns its translations and exports them as `locales`. The app layer merges them.
 * Top-level keys must be unique across slices (fail fast on collisions).
 */
export function mergeLocales(...bundles: Locales[]): Locales {
  const merged: Locales = { en: {}, fr: {} }
  for (const bundle of bundles) {
    for (const lang of LANGS) {
      for (const [namespace, tree] of Object.entries(bundle[lang])) {
        if (namespace in merged[lang]) throw new Error(`Duplicate i18n namespace "${namespace}" (${lang})`)
        merged[lang][namespace] = tree
      }
    }
  }
  return merged
}

function initialLang(): Lang {
  try {
    const saved = localStorage.getItem(LANG_KEY)
    if (saved && saved in LANGUAGES) return saved as Lang
  } catch {
    /* storage unavailable */
  }
  return 'en' // default language is English
}

export function setLanguage(lang: string) {
  if (!(lang in LANGUAGES)) return
  void i18n.changeLanguage(lang)
  document.documentElement.lang = lang
  try {
    localStorage.setItem(LANG_KEY, lang)
  } catch {
    /* storage unavailable */
  }
}

export function initI18n(locales: Locales) {
  void i18n.use(initReactI18next).init({
    resources: { en: { translation: locales.en }, fr: { translation: locales.fr } },
    lng: initialLang(),
    fallbackLng: 'en',
    interpolation: { escapeValue: false }, // React already escapes
  })
  document.documentElement.lang = i18n.language
}

export { locales as sharedLocales } from './locales'
