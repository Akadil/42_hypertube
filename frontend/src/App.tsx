import { useTranslation } from 'react-i18next'
import { BrowserRouter, Route, Routes } from 'react-router-dom'
import { Layout } from './components/Layout'
import { GuestOnly, RequireAuth } from './components/RouteGuards'
import ForgotPassword from './pages/ForgotPassword'
import Library from './pages/Library'
import Login from './pages/Login'
import OAuthCallback from './pages/OAuthCallback'
import Placeholder from './pages/Placeholder'
import Profile from './pages/Profile'
import Register from './pages/Register'
import ResetPassword from './pages/ResetPassword'
import UserProfile from './pages/UserProfile'

function NotFound() {
  const { t } = useTranslation()
  return <p className="text-zinc-400">{t('errors.notFound')}</p>
}

export default function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route element={<Layout />}>
          <Route element={<GuestOnly />}>
            <Route path="/login" element={<Login />} />
            <Route path="/register" element={<Register />} />
            <Route path="/forgot-password" element={<ForgotPassword />} />
          </Route>
          <Route path="/reset-password" element={<ResetPassword />} />
          <Route path="/auth/callback" element={<OAuthCallback />} />

          <Route element={<RequireAuth />}>
            <Route path="/" element={<Library />} />
            <Route path="/movies/:id" element={<Placeholder title="Movie" />} />
            <Route path="/profile" element={<Profile />} />
            <Route path="/users/:id" element={<UserProfile />} />
          </Route>

          <Route path="*" element={<NotFound />} />
        </Route>
      </Routes>
    </BrowserRouter>
  )
}
