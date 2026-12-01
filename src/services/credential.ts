export function validCredential(input: string): boolean {
  const value = input.trim()
  if (!/^[A-Za-z0-9+/]{43}=$/.test(value)) return false
  return btoa(atob(value)) === value
}
