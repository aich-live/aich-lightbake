// Shared input and output contracts.
// Unique identifiers keep dimmer addressing deterministic.
import { z } from "zod";
const vector = z.tuple([z.number(), z.number(), z.number()]);
const id = z.string().min(1);
const sky = z.strictObject({ id, kind: z.literal("sky") });
const sun = z.strictObject({
  id,
  kind: z.literal("sun"),
  direction: vector.refine((v) => Math.hypot(...v) > 0),
});
const lamp = z.strictObject({
  id,
  kind: z.literal("lamp"),
  points: z.array(vector).min(1),
  power: z.number().positive(),
  color: vector.optional(),
});
const unique = (items: { id: string }[]) => new Set(items.map((x) => x.id)).size === items.length;
export const groups = z
  .array(z.discriminatedUnion("kind", [sky, sun, lamp]))
  .min(1)
  .refine(unique);
const digest = z.string().regex(/^[0-9a-f]{64}$/);
const asset = { sha256: digest, bytes: z.int().positive() };
export const manifest = z.strictObject({
  version: z.literal(1),
  encoding: z.literal("uastc-hdr-4x4-zstd"),
  scene: z.strictObject(asset),
  size: z.int().min(4).max(16384).multipleOf(4),
  samples: z.int().positive(),
  groups: z
    .array(z.discriminatedUnion("kind", [sky.extend(asset), sun.extend(asset), lamp.extend(asset)]))
    .min(1)
    .refine(unique),
});
export type Manifest = z.infer<typeof manifest>;
export type Vector = z.infer<typeof vector>;
