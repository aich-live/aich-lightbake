// Keep glTF parsing, texture uploads and shader compilation off the UI thread.
// Time CPU submission separately from asset loading and GPU execution.
import * as T from "three"
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js"
import { load, type Lighting } from "../dist/index.js"
import views from "../examples/views.json"

type Request = { canvas: OffscreenCanvas, base: string } | { state: Lighting }
const worker = self as unknown as DedicatedWorkerGlobalScope

async function openRoom(canvas: OffscreenCanvas, base: string) {
  const renderer = new T.WebGLRenderer({ canvas, antialias: true })
  renderer.toneMapping = T.ACESFilmicToneMapping
  renderer.toneMappingExposure = 1.7
  const rig = await load(renderer, new URL("living/", base), new URL("out/basis/", base).href)
  const room = (await new GLTFLoader().parseAsync(rig.scene, "")).scene
  const scene = new T.Scene().add(room)
  scene.background = new T.Color(1, 1, 1)
  const view = views[0]
  const camera = new T.PerspectiveCamera(view.fov, view.width / view.height, 0.05, 100)
  camera.position.fromArray(view.eye)
  camera.lookAt(new T.Vector3().fromArray(view.target))
  rig.apply(room)
  return (state: Lighting) => {
    const start = performance.now()
    rig.update(state)
    renderer.render(scene, camera)
    worker.postMessage({ ms: performance.now() - start })
  }
}

let draw: (state: Lighting) => void
worker.onmessage = async ({ data }: MessageEvent<Request>) => {
  try {
    if ("canvas" in data) {
      draw = await openRoom(data.canvas, data.base)
      worker.postMessage({ ready: true })
    } else {
      draw(data.state)
    }
  } catch {
    worker.postMessage({ failed: true })
  }
}
