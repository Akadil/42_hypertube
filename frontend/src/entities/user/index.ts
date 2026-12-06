// Public API of the `user` entity — import from '@/entities/user', never from inner files.
export { sessionApi, userApi } from './api/userApi'
export { AuthProvider } from './model/AuthProvider'
export { useAuth } from './model/context'
export type { LoginRequest, RegisterRequest, User, UserUpdate } from './model/types'
export { useUser } from './model/useUser'
export { Avatar } from './ui/Avatar'
export { locales } from './locales'
