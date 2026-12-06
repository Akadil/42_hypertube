import { useQuery } from '@tanstack/react-query'
import { userApi } from '../api/userApi'

export const userKeys = {
  detail: (id: number | null) => ['user', id] as const,
}

/** Public profile of any user. Pass `null` to skip the request (e.g. an invalid route param). */
export function useUser(id: number | null) {
  return useQuery({
    queryKey: userKeys.detail(id),
    queryFn: ({ signal }) => userApi.get(id!, signal),
    enabled: id !== null,
  })
}
