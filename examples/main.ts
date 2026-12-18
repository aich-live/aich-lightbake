// Use the same renderer and asset pipeline for measurement and interaction.
// The baseline draws ordinary dynamic lights without a lightmap.
import * as T from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { load, type Lighting, type Vector } from "../src/index.js";
import { edgeBand } from "./edges.js";
import { compare } from "./score.js";
const renderer = new T.WebGLRenderer({ antialias: true, canvas: document.querySelector("canvas")! });
const data = await load(renderer, new URL("./out/", location.href), "./out/basis/");
const room = (await new GLTFLoader().parseAsync(data.scene, "")).scene;
const scene = new T.Scene().add(room);
scene.background = new T.Color(1, 1, 1);
const views = (await (await fetch("./views.json")).json()) as {
  eye: Vector;
  target: Vector;
  width: number;
  height: number;
  fov: number;
}[];
function camera(i: number) {
  const v = views[i];
  const cam = new T.PerspectiveCamera(v.fov, v.width / v.height, 0.05, 100);
  cam.position.fromArray(v.eye);
  cam.lookAt(...v.target);
  return cam;
}
const state: Lighting = {
  sky: 1,
  sun: 1,
  direction: [1, 0.55, -0.35],
  lamps: { reading: 1, pendants: 1 },
};
function baseline() {
  const lights = new T.Group();
  lights.add(new T.AmbientLight(0xffffff, Math.PI));
  const sun = new T.DirectionalLight();
  sun.position.fromArray(state.direction);
  lights.add(sun);
  for (const g of data.bundle.groups) {
    if (g.kind !== "lamp") continue;
    for (const point of g.points) {
      const lamp = new T.PointLight(
        new T.Color(...(g.color ?? ([1, 1, 1] as Vector))),
        g.power / (4 * Math.PI),
      );
      lamp.position.fromArray(point);
      lights.add(lamp);
    }
  }
  return lights;
}
const coverage = location.search === "?lab-single" ? 1 : 5;
function capture(i: number, scale = coverage) {
  const { width: w, height: h } = views[i];
  const target = new T.WebGLRenderTarget(w * scale, h * scale, { type: T.HalfFloatType });
  renderer.setRenderTarget(target);
  renderer.render(scene, camera(i));
  const raw = new Uint16Array(target.width * target.height * 4);
  renderer.readRenderTargetPixels(target, 0, 0, target.width, target.height, raw);
  renderer.setRenderTarget(null);
  target.dispose();
  // Integrate pixel coverage in linear light before grading either lighting path.
  const frame = new Float32Array(w * h * 4);
  for (let y = 0; y < h * scale; y++) {
    for (let x = 0; x < w * scale; x++) {
      const src = 4 * (y * w * scale + x);
      const dst = 4 * (Math.floor(y / scale) * w + Math.floor(x / scale));
      for (let c = 0; c < 4; c++)
        frame[dst + c] += T.DataUtils.fromHalfFloat(raw[src + c]) / (scale * scale);
    }
  }
  return frame;
}
async function lab() {
  const lights = baseline();
  scene.add(lights);
  const plain = views.map((_, i) => capture(i));
  scene.remove(lights);
  const normals = new T.MeshNormalMaterial();
  scene.overrideMaterial = normals;
  const masks = views.map(({ width, height }, i) => edgeBand(capture(i, 1), width, height));
  scene.overrideMaterial = null;
  normals.dispose();
  data.update(state);
  data.apply(room);
  return compare(
    views,
    plain,
    masks,
    views.map((_, i) => capture(i)),
  );
}
function demo() {
  renderer.setSize(1152, 720, false);
  renderer.toneMapping = T.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.7;
  data.apply(room);
  const draw = () => {
    data.update(state);
    renderer.render(scene, camera(0));
  };
  function slider(name: string, value: number, max: number, change: (v: number) => void) {
    const label = document.createElement("label");
    label.textContent = name;
    const input = document.createElement("input");
    input.type = "range";
    input.max = String(max);
    input.step = "0.01";
    input.value = String(value);
    input.oninput = () => {
      change(input.valueAsNumber);
      draw();
    };
    label.append(input);
    document.querySelector("section")!.append(label);
  }
  slider("Sun path", 0, 2, (t) => (state.direction = [1, 1 - 0.45 * Math.abs(t - 1), 0.35 * (t - 1)]));
  slider("Sun", 1, 4, (v) => (state.sun = v));
  slider("Sky", 1, 3, (v) => (state.sky = v));
  slider("Reading", 1, 1, (v) => (state.lamps.reading = v));
  slider("Pendants", 1, 1, (v) => (state.lamps.pendants = v));
  draw();
}
if (location.search === "?lab" || location.search === "?lab-single") Object.assign(window, { result: lab() });
else demo();
