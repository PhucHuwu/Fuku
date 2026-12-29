// What the web view of macOS 13, that of Safari 16.4, does not have yet. The app and
// the worker that reads PDFs both start with it.

function groupInMap<Key, One>(all: Iterable<One>, keyOf: (one: One, index: number) => Key) {
  const groups = new Map<Key, One[]>();
  let index = 0;
  for (const one of all) {
    const key = keyOf(one, index++);
    const group = groups.get(key);
    if (group) group.push(one);
    else groups.set(key, [one]);
  }
  return groups;
}

/** Reads a stream to its end, for `for await`. pdf.js gets the text of a page this way. */
async function* piecesOf<One>(this: ReadableStream<One>) {
  const reader = this.getReader();
  try {
    for (let next = await reader.read(); !next.done; next = await reader.read()) yield next.value;
  } finally {
    // Whoever stops early does not want the rest.
    await reader.cancel();
    reader.releaseLock();
  }
}

/** The old buffer stays usable, which those who hand it over do not notice. */
function atLength(this: ArrayBuffer, length = this.byteLength) {
  const bytes = new Uint8Array(length);
  bytes.set(new Uint8Array(this, 0, Math.min(length, this.byteLength)));
  return bytes.buffer;
}

export const older = {
  atLength,
  piecesOf,
  groupInMap,
  groupInObject: <Key extends PropertyKey, One>(all: Iterable<One>, keyOf: (one: One, index: number) => Key) =>
    Object.fromEntries(groupInMap(all, keyOf)) as Partial<Record<Key, One[]>>,
  resolvers<One>() {
    let resolve!: (value: One | PromiseLike<One>) => void;
    let reject!: (reason?: unknown) => void;
    const promise = new Promise<One>((done, failed) => ([resolve, reject] = [done, failed]));
    return { promise, resolve, reject };
  },
  parse(url: string | URL, base?: string | URL) {
    try {
      return new URL(url, base);
    } catch {
      return null;
    }
  },
};

Map.groupBy ??= older.groupInMap;
Object.groupBy ??= older.groupInObject;
URL.parse ??= older.parse;
Promise.withResolvers ??= older.resolvers;
(ArrayBuffer.prototype as { transferToFixedLength?: unknown }).transferToFixedLength ??= older.atLength;
(ReadableStream.prototype as { [Symbol.asyncIterator]?: unknown })[Symbol.asyncIterator] ??= older.piecesOf;
