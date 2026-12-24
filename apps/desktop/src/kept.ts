// What the web view keeps on this computer until the next start.

export function load<T>(name: string, usual: T): T {
  try {
    return (JSON.parse(localStorage.getItem(name) ?? "null") as T | null) ?? usual;
  } catch {
    return usual;
  }
}

/** The app goes on when there is no room left. */
export function save(name: string, value: unknown) {
  try {
    localStorage.setItem(name, JSON.stringify(value));
  } catch (error) {
    console.warn(error);
  }
}
