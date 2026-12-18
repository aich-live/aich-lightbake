// Browser runtime for content-addressed diffuse transport.
// Direction vectors point from the surface toward the sun.
import * as T from "three";
import { KTX2Loader } from "three/addons/loaders/KTX2Loader.js";
import { manifest, type Manifest, type Vector } from "./contract.js";
export { manifest, type Manifest, type Vector };
export interface Lighting {
  sky: number;
  sun: number;
  direction: Vector;
  lamps: Record<string, number>;
}

export function weights(bundle: Manifest, state: Lighting) {
  const axis = new T.Vector3(...state.direction);
  const result = bundle.groups.map((g) =>
    g.kind === "sky"
      ? state.sky
      : g.kind === "lamp" && Object.hasOwn(state.lamps, g.id)
        ? state.lamps[g.id]
        : 0,
  );
  const suns = bundle.groups
    .flatMap((g, i) => (g.kind === "sun" ? [{ i, d: axis.angleTo(new T.Vector3(...g.direction)) }] : []))
    .sort((a, b) => a.d - b.d);
  const [a, b] = suns;
  if (a && axis.y > 0) {
    const ratio = b && a.d > 1e-6 ? a.d / (a.d + b.d) : 0;
    result[a.i] = state.sun * (1 - ratio);
    if (b) result[b.i] = state.sun * ratio;
  }
  if (result.some((n) => !Number.isFinite(n) || n < 0)) throw Error("Invalid light intensity");
  return result;
}

export async function verified(url: URL, expected: Manifest["scene"]) {
  const response = await fetch(url);
  if (!response.ok) throw Error(response.statusText);
  const data = await response.arrayBuffer();
  const bytes = new Uint8Array(await crypto.subtle.digest("SHA-256", data));
  const hex = Array.from(bytes, (n) => n.toString(16).padStart(2, "0")).join("");
  if (data.byteLength !== expected.bytes || hex !== expected.sha256)
    throw Error("Bundle digest mismatch");
  return data;
}

function attach(root: T.Object3D, map: T.Texture) {
  const restore: Array<() => void> = [];
  function variant(source: T.Material) {
    if (!(source instanceof T.MeshStandardMaterial)) return source;
    const copy = source.clone();
    copy.lightMap = map;
    copy.lightMapIntensity = Math.PI;
    restore.push(() => copy.dispose());
    return copy;
  }
  root.traverse((node) => {
    if (!(node instanceof T.Mesh) || !node.geometry.hasAttribute("uv1")) return;
    const prev = node.material;
    node.material = Array.isArray(prev) ? prev.map(variant) : variant(prev);
    restore.push(() => {
      node.material = prev;
    });
  });
  return () => restore.splice(0).forEach((f) => f());
}

function mixer(renderer: T.WebGLRenderer, bundle: Manifest, maps: T.Texture[]) {
  const target = new T.WebGLRenderTarget(bundle.size, bundle.size, {
    type: T.HalfFloatType,
    depthBuffer: false,
  });
  target.texture.channel = 1;
  const { plane, pass, camera } = screen();
  let last = "";
  function update(state: Lighting) {
    const values = weights(bundle, state);
    if (last === values.join()) return;
    const old = renderer.getRenderTarget();
    const clear = renderer.getClearColor(new T.Color());
    const alpha = renderer.getClearAlpha();
    const auto = renderer.autoClear;
    try {
      renderer.autoClear = false;
      renderer.setRenderTarget(target);
      renderer.setClearColor(0, 0);
      renderer.clear();
      values.forEach((value, i) => {
        if (!value) return;
        pass.map = maps[i];
        pass.color.setScalar(value);
        renderer.render(plane, camera);
      });
      last = values.join();
    } finally {
      renderer.setRenderTarget(old);
      renderer.setClearColor(clear, alpha);
      renderer.autoClear = auto;
    }
  }
  function dispose() {
    plane.geometry.dispose();
    pass.dispose();
    target.dispose();
    maps.forEach((m) => m.dispose());
  }
  return { update, dispose, apply: (root: T.Object3D) => attach(root, target.texture) };
}

export async function load(renderer: T.WebGLRenderer, base: URL, transcoderPath: string) {
  const bundle = manifest.parse(await (await fetch(new URL("manifest.json", base))).json());
  const scene = await verified(new URL("scene.glb", base), bundle.scene);
  const loader = new KTX2Loader().setTranscoderPath(transcoderPath).detectSupport(renderer);
  const maps: T.Texture[] = [];
  try {
    for (const group of bundle.groups) {
      const data = await verified(new URL(group.sha256 + ".ktx2", base), group);
      const map = await new Promise<T.Texture>((ok, fail) => loader.parse(data, ok, fail));
      maps.push(map);
      if (map.image.width !== bundle.size || map.image.height !== bundle.size)
        throw Error("Wrong atlas size");
    }
    return { scene, bundle, ...mixer(renderer, bundle, maps) };
  } catch (error) {
    maps.forEach((m) => m.dispose());
    throw error;
  } finally {
    loader.dispose();
  }
}

export function adapt(renderer: T.WebGLRenderer, scene: T.Scene, camera: T.Camera, seconds: number) {
  const meter = new T.WebGLRenderTarget(32, 20, { type: T.HalfFloatType });
  const data = new Uint16Array(32 * 20 * 4);
  const previous = renderer.getRenderTarget();
  try {
    renderer.setRenderTarget(meter);
    renderer.render(scene, camera);
    renderer.readRenderTargetPixels(meter, 0, 0, 32, 20, data);
  } finally {
    renderer.setRenderTarget(previous);
    meter.dispose();
  }
  const pixels = Array.from(data, T.DataUtils.fromHalfFloat);
  let sum = 0;
  for (let i = 0; i < pixels.length; i += 4) {
    sum += Math.log(0.001 + 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2]);
  }
  const desired = T.MathUtils.clamp(0.18 / Math.exp(sum / 640), 0.1, 64);
  renderer.toneMappingExposure = T.MathUtils.damp(renderer.toneMappingExposure, desired, 2, seconds);
}

function screen() {
  const pass = new T.MeshBasicMaterial({
    transparent: true,
    blending: T.AdditiveBlending,
    toneMapped: false,
    depthTest: false,
    depthWrite: false,
  });
  const plane = new T.Mesh(new T.PlaneGeometry(2, 2), pass);
  const camera = new T.OrthographicCamera(-1, 1, 1, -1, 0, 2);
  camera.position.z = 1;
  return { plane, pass, camera };
}
