/**
 * Decode a byte buffer from real-world citation exports. Chinese databases often
 * produce GB18030/GBK while international tools emit UTF-8. Prefer strict UTF-8
 * and fall back to GB18030 only when the buffer is not valid UTF-8.
 */
export function decodeTextBytes(input: Uint8Array | ArrayBuffer): string {
  const bytes = input instanceof Uint8Array ? input : new Uint8Array(input)
  if (!bytes.byteLength) return ''
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(bytes).replace(/^\uFEFF/, '')
  } catch {
    try {
      return new TextDecoder('gb18030').decode(bytes).replace(/^\uFEFF/, '')
    } catch {
      return new TextDecoder('utf-8').decode(bytes).replace(/\uFFFD/g, '')
    }
  }
}
