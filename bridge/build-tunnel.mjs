import { build } from "esbuild"
await build({
 entryPoints:["tunnel.mjs"], bundle:true, platform:"node", format:"esm", target:"node24",
 minify:true, outfile:"opentunnel.mjs",
 banner:{js:'import {createRequire as fqRequire} from "node:module";const require=fqRequire(import.meta.url);'}
})
