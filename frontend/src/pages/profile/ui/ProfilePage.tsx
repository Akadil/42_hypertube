import { useTranslation } from 'react-i18next'
import { PictureUpload, ProfileForm } from '@/features/edit-profile'

/** The signed-in user's own profile. */
export function ProfilePage() {
  const { t } = useTranslation()
  return (
    <div className="mx-auto max-w-lg space-y-6">
      <h1 className="text-2xl font-semibold">{t('editProfile.title')}</h1>
      <PictureUpload />
      <ProfileForm />
    </div>
  )
}
