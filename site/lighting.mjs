// An illustrative day at an east window. Sweep the three baked directions
// before noon, then fade the diffuse sky through the evening.
/** @param {number} minutes @param {Record<string, number>} levels */
export function lighting(minutes, levels) {
  const hour = minutes / 60;
  const t = Math.min(1, Math.max(-1, (hour - 9) / 3));
  const daylight = Math.max(0, Math.sin(Math.PI * (hour - 6) / 12));
  return {
    sky: daylight,
    sun: Math.max(0, Math.min(1, hour - 6, 12 - hour)),
    direction: [1, 1 - 0.45 * Math.abs(t), 0.35 * t],
    lamps: { reading: levels.reading / 100, east: levels.east / 100, west: levels.west / 100 },
  };
}
