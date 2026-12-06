import { useTranslation } from 'react-i18next'
import { useParams } from 'react-router-dom'

/** Placeholder until the video page (details, player, subtitles, comments) is built. */
export function MoviePage() {
  const { t } = useTranslation()
  const { id } = useParams()
  return (
    <div>
      <h1 className="text-2xl font-semibold">{id}</h1>
      <p className="mt-2 text-zinc-400">{t('placeholder.soon')}</p>
    </div>
  )
}
