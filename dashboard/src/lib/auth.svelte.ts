import { clearKey, getKey, setKey } from './api'

// Reactive view of the stored API key so the UI can re-prompt after a 401.
class AuthState {
  key = $state<string | null>(getKey())

  /** True once a request was rejected and the user must enter a key. */
  needsKey = $state(false)

  save(k: string) {
    setKey(k)
    this.key = k
    this.needsKey = false
  }

  /** Call when a request threw UnauthorizedError (the client already cleared the key). */
  rejected() {
    clearKey()
    this.key = null
    this.needsKey = true
  }
}

export const auth = new AuthState()
