import { locales as movieLocales } from '@/entities/movie'
import { locales as userLocales } from '@/entities/user'
import { locales as authLocales } from '@/features/auth'
import { locales as editProfileLocales } from '@/features/edit-profile'
import { locales as movieSearchLocales } from '@/features/movie-search'
import { initI18n, mergeLocales, sharedLocales } from '@/shared/i18n'
import { locales as layoutLocales } from './layout/locales'

// Every slice owns its translations; the app layer assembles them.
initI18n(
  mergeLocales(
    sharedLocales,
    layoutLocales,
    authLocales,
    editProfileLocales,
    movieSearchLocales,
    movieLocales,
    userLocales,
  ),
)
