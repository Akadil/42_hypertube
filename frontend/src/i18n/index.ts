import i18n from 'i18next'
import { initReactI18next } from 'react-i18next'
import en from './en.json'
import fr from './fr.json'

export const LANGUAGES = { en: 'English', fr: 'Français' } as const
export type Lang = keyof typeof LANGUAGES

const LANG_KEY = 'hypertube.lang'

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

void i18n.use(initReactI18next).init({
  resources: { en: { translation: en }, fr: { translation: fr } },
  lng: initialLang(),
  fallbackLng: 'en',
  interpolation: { escapeValue: false }, // React already escapes
})
document.documentElement.lang = i18n.language

export default i18n
