import { lazy, Suspense } from 'react'
import { useTranslation } from 'react-i18next'
import { BrowserRouter, Route, Routes } from 'react-router-dom'
import { Layout } from '../layout/Layout'
import { GuestOnly, RequireAuth } from './guards'

// One chunk per page: the browser only downloads the page being visited.
const ForgotPasswordPage = lazy(() => import('@/pages/forgot-password').then((m) => ({ default: m.ForgotPasswordPage })))
const LibraryPage = lazy(() => import('@/pages/library').then((m) => ({ default: m.LibraryPage })))
const LoginPage = lazy(() => import('@/pages/login').then((m) => ({ default: m.LoginPage })))
const MoviePage = lazy(() => import('@/pages/movie').then((m) => ({ default: m.MoviePage })))
const NotFoundPage = lazy(() => import('@/pages/not-found').then((m) => ({ default: m.NotFoundPage })))
const ProfilePage = lazy(() => import('@/pages/profile').then((m) => ({ default: m.ProfilePage })))
const RegisterPage = lazy(() => import('@/pages/register').then((m) => ({ default: m.RegisterPage })))
const ResetPasswordPage = lazy(() => import('@/pages/reset-password').then((m) => ({ default: m.ResetPasswordPage })))
const UserProfilePage = lazy(() => import('@/pages/user-profile').then((m) => ({ default: m.UserProfilePage })))

function PageFallback() {
  const { t } = useTranslation()
  return <p className="text-zinc-400">{t('common.loading')}</p>
}

export function AppRouter() {
  return (
    <BrowserRouter>
      <Suspense fallback={<PageFallback />}>
        <Routes>
          <Route element={<Layout />}>
            <Route element={<GuestOnly />}>
              <Route path="/login" element={<LoginPage />} />
              <Route path="/register" element={<RegisterPage />} />
              <Route path="/forgot-password" element={<ForgotPasswordPage />} />
            </Route>
            <Route path="/reset-password" element={<ResetPasswordPage />} />

            <Route element={<RequireAuth />}>
              <Route path="/" element={<LibraryPage />} />
              <Route path="/movies/:id" element={<MoviePage />} />
              <Route path="/profile" element={<ProfilePage />} />
              <Route path="/users/:id" element={<UserProfilePage />} />
            </Route>

            <Route path="*" element={<NotFoundPage />} />
          </Route>
        </Routes>
      </Suspense>
    </BrowserRouter>
  )
}
