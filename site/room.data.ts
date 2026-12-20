// Only embed the viewer when the optional room build has produced its assets.
// VitePress evaluates this loader at build time and during local development.
import { existsSync } from "node:fs"

export default {
  load() {
    return existsSync("site/public/room/index.html")
  },
}
