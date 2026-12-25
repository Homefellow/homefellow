// Compare a short, isolated wake phrase in Moonshine's audio encoder space.
// No decoder, text, tools or household context are involved. Build and
// browser share the same frame projection. Only the synthetic templates
// are saved. A microphone sample is scored and immediately discarded.
const dimensions = 72
const inputWidth = 288
const windowSize = 3 * inputWidth

/** @param {Float32Array} features */
function project(features) {
  const frames = new Float32Array(Math.ceil(features.length / windowSize) * dimensions)
  for (let i = 0; i < features.length; i++)
    frames[Math.floor(i / windowSize) * dimensions + (i % dimensions)] += features[i]
  return frames
}

// Scale each frame separately so that quiet sounds retain their detail.
/** @param {Float32Array} features */
export function template(features) {
  const frames = project(features)
  const values = new Int8Array(frames.length)
  for (let i = 0; i < frames.length; i += dimensions) {
    let peak = 0
    for (let k = i; k < i + dimensions; k++) peak = Math.max(peak, Math.abs(frames[k]))
    for (let k = i; k < i + dimensions; k++) values[k] = Math.round((frames[k] * 127) / (peak || 1))
  }
  return values
}

/** @param {Float32Array} frames */
function normalize(frames) {
  for (let i = 0; i < frames.length; i += dimensions) {
    let energy = 0
    for (let k = i; k < i + dimensions; k++) energy += frames[k] * frames[k]
    const length = Math.sqrt(energy) || 1
    for (let k = i; k < i + dimensions; k++) frames[k] /= length
  }
  return frames
}

// Dynamic time warping with cosine distance. A diagonal step accounts for
// two frames, so every alignment has the same total weight.
/** @param {Float32Array} a @param {Float32Array} b */
function distance(a, b) {
  const n = a.length / dimensions,
    m = b.length / dimensions
  let previous = new Float32Array(m + 1).fill(Infinity)
  previous[0] = 0
  for (let i = 1; i <= n; i++) {
    const row = new Float32Array(m + 1)
    row[0] = Infinity
    for (let j = 1; j <= m; j++) {
      let dot = 0
      for (let k = 0; k < dimensions; k++)
        dot += a[(i - 1) * dimensions + k] * b[(j - 1) * dimensions + k]
      const cost = 1 - dot
      row[j] = cost + Math.min(previous[j], row[j - 1], previous[j - 1] + cost)
    }
    previous = row
  }
  return previous[m] / (n + m)
}

/** @param {Float32Array} features @param {string[][]} banks */
export function matchesActivation(features, banks) {
  const frames = normalize(project(features))
  function closest(/** @type {string[]} */ entries) {
    let best = Infinity
    for (const item of entries) {
      const bytes = Uint8Array.from(atob(item), (c) => c.charCodeAt(0))
      const sample = Float32Array.from(new Int8Array(bytes.buffer))
      best = Math.min(best, distance(frames, normalize(sample)))
    }
    return best
  }
  const wake = closest(banks[0])
  return wake < 0.076 && wake < closest(banks[1]) * 0.9
}
